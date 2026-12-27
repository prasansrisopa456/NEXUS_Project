//! Ownership analysis on NIR.
//!
//! A forward dataflow analysis computes, at each program point, which
//! values that own memory are still held. State is kept per *slot*: a
//! local, or a field of a local reached through struct fields only, whose
//! type owns memory and is not itself a struct. A struct is the sum of its
//! slots, so a field can be moved out while the rest stays usable.
//!
//! With that information this pass:
//!
//! 1. rejects any use of a value that has been moved away;
//! 2. rejects calls whose arguments would alias a `&mut` borrow, or that
//!    move a value they also borrow;
//! 3. removes `drop` statements for values that are gone, and narrows the
//!    drop of a partly moved struct to the fields it still holds;
//! 4. where control-flow paths join and only some of them still hold a
//!    value, drops it on those paths, so that after the join it is
//!    uniformly gone.
//!
//! A borrow is a call argument, which ends when the call returns, or a
//! name that `let` or a pattern gives to a place, which lowering has
//! replaced by the place itself. Neither needs lifetime tracking. After this pass every value is destroyed
//! exactly once on every path, with no run-time flags.
//!
//! It also records, for every statement, which values are held, so that
//! a failure can drop them (`Cleanups` in `nir.rs`).

use crate::ast::Ty;
use crate::check::{Types, DISTINCT};
use std::collections::{HashMap, HashSet};
use crate::diag::{line_col, Diag, Span};
use crate::nir::*;

pub fn analyze(module: &mut Module, types: &Types, src: &str) -> Vec<Diag> {
    let mut diags = Vec::new();
    for function in &mut module.functions {
        let plan = Analysis::new(function, types, src).run();
        diags.extend(plan.diags);
        apply(function, plan.drop_rewrites, plan.edge_drops);
        // On the rewritten function, whose drops and joins are the ones
        // that run.
        let cleanups = Analysis::new(function, types, src).cleanups();
        function.cleanups = cleanups;
    }
    diags
}

#[derive(Clone, Copy)]
enum State {
    /// The value is held.
    Init,
    /// The value is not held. The span is where it was moved, if it was.
    Gone(Option<Span>),
}

#[derive(Default)]
struct Plan {
    diags: Vec<Diag>,
    /// (block, statement index, replacement) for drops that would destroy
    /// something that is gone: the places that are still held, if any.
    drop_rewrites: Vec<(BlockId, usize, Vec<Place>)>,
    /// (from, to, places to drop on that edge).
    edge_drops: Vec<(BlockId, BlockId, Vec<Place>)>,
}

/// One unit of ownership state.
struct Slot {
    place: Place,
    /// Source name, such as `user.name`; empty for a temporary.
    name: String,
    /// True for the slot that records whether the local as a whole was
    /// moved away. It guards the fields that own nothing.
    whole: bool,
}

/// Collects the sets of `Cleanups` while a block is walked.
#[derive(Default)]
struct Record {
    cleanups: Cleanups,
    /// The slots that are dropped, in the order they are dropped.
    order: Vec<usize>,
    /// The set that is a slot followed by a set.
    sets: HashMap<(usize, usize), usize>,
    /// The set asked for last, from its end: each slot, with the set
    /// that begins at it. One statement seldom changes more than the
    /// values at the front.
    last: Vec<(usize, usize)>,
}

impl Record {
    /// The set of these slots, which are in the order they are dropped.
    fn set(&mut self, slots: &[usize], all: &[Slot]) -> usize {
        let same = self.last.iter().zip(slots.iter().rev()).take_while(|((a, _), b)| a == *b).count();
        self.last.truncate(same);
        let mut set = self.last.last().map_or(0, |&(_, set)| set);
        for &slot in slots.iter().rev().skip(same) {
            let nodes = &mut self.cleanups.nodes;
            set = *self.sets.entry((slot, set)).or_insert_with(|| {
                nodes.push((all[slot].place.clone(), set));
                nodes.len()
            });
            self.last.push((slot, set));
        }
        set
    }
}

struct Analysis<'a> {
    f: &'a Function,
    src: &'a str,
    slots: Vec<Slot>,
    /// For each local, the range of its slots; empty if it is not tracked
    /// because it owns nothing or is a borrowed parameter. The first slot
    /// of a tracked local is its `whole` slot.
    ranges: Vec<std::ops::Range<usize>>,
    /// Pairs of index locals that a run-time check has shown to differ
    /// before the call that uses them.
    distinct: HashSet<(LocalId, LocalId)>,
}

/// Two places overlap if one is the other or a part of it. Two elements
/// of one list count as overlapping, because their indexes are only known
/// when the program runs.
fn overlap(a: &Place, b: &Place) -> bool {
    overlap_unless(a, b, &HashSet::new())
}

/// Like `overlap`, but two list elements whose indexes are in `distinct`
/// are known to be different elements.
fn overlap_unless(a: &Place, b: &Place, distinct: &HashSet<(LocalId, LocalId)>) -> bool {
    if a.local != b.local {
        return false;
    }
    for (x, y) in a.path.iter().zip(&b.path) {
        match (x, y) {
            (Proj::Index(i), Proj::Index(j)) if distinct.contains(&(*i, *j)) || distinct.contains(&(*j, *i)) => return false,
            // An element and a part of one list, or two parts, may be
            // the same memory.
            (Proj::Index(_) | Proj::Range(..), Proj::Index(_) | Proj::Range(..)) => {}
            _ if x != y => return false,
            _ => {}
        }
    }
    true
}


/// True if `inner` is `outer` or a part of it.
fn within(inner: &Place, outer: &Place) -> bool {
    inner.path.len() >= outer.path.len() && overlap(inner, outer)
}

/// True if the place is a local or reached through struct fields only.
fn fields_only(place: &Place) -> bool {
    place.path.iter().all(|proj| matches!(proj, Proj::Field(_)))
}

/// The place up to the first step that is not a field: the value that a
/// hole at `place` is in.
fn whole_part(place: &Place) -> Place {
    let path = place.path.iter().take_while(|proj| matches!(proj, Proj::Field(_))).cloned().collect();
    Place { local: place.local, path }
}

fn add_slots(types: &Types, ty: &Ty, place: Place, name: String, slots: &mut Vec<Slot>) {
    if !types.needs_drop(ty) {
        return;
    }
    let Ty::Struct(struct_name) = ty else {
        slots.push(Slot { place, name, whole: false });
        return;
    };
    // A struct with a `Drop` is one value: `drop` is given all of it,
    // so no field can be moved out on its own.
    if types.has_destructor(struct_name) {
        slots.push(Slot { place, name, whole: false });
        return;
    }
    for (index, (field, field_ty)) in types.structs[struct_name].fields.iter().enumerate() {
        let mut part = place.clone();
        part.path.push(Proj::Field(index));
        let part_name = if name.is_empty() { String::new() } else { format!("{name}.{field}") };
        add_slots(types, field_ty, part, part_name, slots);
    }
}

impl<'a> Analysis<'a> {
    fn new(f: &'a Function, types: &Types, src: &'a str) -> Analysis<'a> {
        let mut slots = Vec::new();
        let mut ranges = Vec::new();
        for (id, local) in f.locals.iter().enumerate() {
            let start = slots.len();
            if types.needs_drop(&local.ty) && !local.by_ref {
                slots.push(Slot { place: Place::local(id), name: local.name.clone(), whole: true });
                add_slots(types, &local.ty, Place::local(id), local.name.clone(), &mut slots);
            }
            ranges.push(start..slots.len());
        }
        let mut distinct = HashSet::new();
        for stmt in f.blocks.iter().flat_map(|block| &block.stmts) {
            if let StmtKind::Call(name, args) = &stmt.kind {
                if let (DISTINCT, [Operand::Copy(a), Operand::Copy(b)]) = (name.as_str(), args.as_slice()) {
                    distinct.insert((a.local, b.local));
                }
            }
        }
        Analysis { f, src, slots, ranges, distinct }
    }

    fn tracked(&self, local: LocalId) -> bool {
        !self.ranges[local].is_empty()
    }

    fn name(&self, local: LocalId) -> String {
        match self.f.locals[local].name.as_str() {
            "" => "a temporary value".to_string(),
            name => format!("`{name}`"),
        }
    }

    /// The slots that hold the parts of `place`, without the `whole` slot.
    fn parts(&self, place: &Place) -> impl Iterator<Item = usize> + '_ {
        let place = place.clone();
        self.ranges[place.local].clone().filter(move |&slot| !self.slots[slot].whole && within(&self.slots[slot].place, &place))
    }

    /// True if the place is a field of a value that is moved as one, a
    /// struct with a `Drop`: such a field is there as long as the value
    /// is, and cannot be filled on its own after the value was moved.
    fn inside_one_value(&self, place: &Place) -> bool {
        fields_only(place)
            && self.ranges[place.local].clone().any(|slot| {
                let slot = &self.slots[slot];
                !slot.whole && slot.place.path.len() < place.path.len() && overlap(&slot.place, place)
            })
    }

    /// The state on entry to each block that can be reached.
    fn entries(&self) -> Vec<Option<Vec<State>>> {
        let f = self.f;

        let entry: Vec<State> = self
            .slots
            .iter()
            .map(|slot| if slot.place.local < f.params { State::Init } else { State::Gone(None) })
            .collect();
        let mut entries: Vec<Option<Vec<State>>> = vec![None; f.blocks.len()];
        entries[0] = Some(entry);
        let mut work = vec![0];
        while let Some(block) = work.pop() {
            let mut state = entries[block].clone().unwrap();
            self.walk(block, &mut state, None, None);
            for target in f.blocks[block].term.successors() {
                let changed = match &mut entries[target] {
                    None => {
                        entries[target] = Some(state.clone());
                        true
                    }
                    Some(existing) => {
                        let mut changed = false;
                        for (old, new) in existing.iter_mut().zip(&state) {
                            if let (State::Init, State::Gone(_)) = (*old, *new) {
                                *old = *new;
                                changed = true;
                            }
                        }
                        changed
                    }
                };
                if changed {
                    work.push(target);
                }
            }
        }

        entries
    }

    fn run(&self) -> Plan {
        let f = self.f;
        let mut plan = Plan::default();
        let entries = self.entries();

        // Report problems and plan the changes.
        for block in 0..f.blocks.len() {
            let Some(mut state) = entries[block].clone() else { continue };
            self.walk(block, &mut state, Some(&mut plan), None);
            for target in f.blocks[block].term.successors() {
                let Some(target_entry) = &entries[target] else { continue };
                let places: Vec<Place> = (0..self.slots.len())
                    .filter(|&s| !self.slots[s].whole && matches!((state[s], target_entry[s]), (State::Init, State::Gone(_))))
                    .map(|s| self.slots[s].place.clone())
                    .collect();
                let planned = plan.edge_drops.iter().any(|(from, to, _)| (*from, *to) == (block, target));
                if !places.is_empty() && !planned {
                    plan.edge_drops.push((block, target, places));
                }
            }
        }
        plan.diags.sort_by_key(|diag| diag.span.start);
        plan.diags.dedup_by(|a, b| a.span == b.span && a.msg == b.msg);
        plan
    }

    fn cleanups(&self) -> Cleanups {
        let mut order: Vec<usize> = (0..self.slots.len()).filter(|&s| !self.slots[s].whole).collect();
        // The latest local first, as at the end of a scope. The fields
        // of one local keep their order.
        order.sort_by_key(|&s| std::cmp::Reverse(self.slots[s].place.local));
        let mut record = Record { order, ..Record::default() };
        for (block, entry) in self.entries().into_iter().enumerate() {
            record.cleanups.stmts.push(Vec::new());
            // A block that cannot be reached holds nothing.
            let Some(mut state) = entry else {
                let nothing = Held { before: 0, during: 0 };
                record.cleanups.stmts[block] = vec![nothing; self.f.blocks[block].stmts.len()];
                record.cleanups.terms.push(0);
                continue;
            };
            self.walk(block, &mut state, None, Some(&mut record));
        }
        record.cleanups
    }

    /// The slots that are held, without those of a value that has a hole
    /// in it: dropping such a value whole would drop the part that is
    /// gone a second time.
    fn held(&self, order: &[usize], state: &[State], holes: &[Place]) -> Vec<usize> {
        order
            .iter()
            .copied()
            .filter(|&s| matches!(state[s], State::Init) && !holes.iter().any(|hole| overlap(&self.slots[s].place, hole)))
            .collect()
    }

    /// Applies the effect of one block to `state`. With a plan, also
    /// records errors and the drops that have to change. With a record,
    /// also records what is held.
    fn walk(&self, block: BlockId, state: &mut [State], mut plan: Option<&mut Plan>, mut record: Option<&mut Record>) {
        let data = &self.f.blocks[block];
        // The values that a part was moved or dropped out of. A hole is
        // closed in the block that makes it: an enum that is taken apart
        // is marked as moved there, and a part that is dropped to be
        // replaced is assigned there.
        let mut holes: Vec<Place> = Vec::new();
        for (index, stmt) in data.stmts.iter().enumerate() {
            let span = stmt.span;
            let before = record.as_ref().map(|r| self.held(&r.order, state, &holes));
            // Set where the statement moves its operands before it is
            // done, or destroys what it names.
            let mut during = None;
            match &stmt.kind {
                StmtKind::Assign(place, rvalue) => {
                    if let Rvalue::Tag(source) = rvalue {
                        self.require(source, span, state, &mut plan);
                    }
                    let operands = rvalue.operands();
                    if let (Rvalue::Call(..), Some(plan)) = (rvalue, plan.as_deref_mut()) {
                        self.check_aliasing(&operands, span, plan);
                    }
                    self.operands(&operands, span, state, &mut plan);
                    self.open(&operands, &mut holes);
                    during = record.as_ref().map(|r| self.held(&r.order, state, &holes));
                    self.store(place, span, state, &mut plan);
                    holes.retain(|hole| *hole != whole_part(place));
                }
                StmtKind::Call(_, args) => {
                    if let Some(plan) = plan.as_deref_mut() {
                        self.check_aliasing(&args.iter().collect::<Vec<_>>(), span, plan);
                    }
                    let args: Vec<&Operand> = args.iter().collect();
                    self.operands(&args, span, state, &mut plan);
                    self.open(&args, &mut holes);
                    during = record.as_ref().map(|r| self.held(&r.order, state, &holes));
                }
                StmtKind::Print(operand) => self.operand(operand, span, state, &mut plan),
                StmtKind::Drop(place) => {
                    // What is being destroyed is destroyed by no one else.
                    during = record.as_ref().map(|r| {
                        let mut gone = holes.clone();
                        gone.push(whole_part(place));
                        self.held(&r.order, state, &gone)
                    });
                    if !self.tracked(place.local) {
                        // Nothing to keep count of.
                    } else if !fields_only(place) || self.inside_one_value(place) {
                        // A payload value, dropped while its enum is taken
                        // apart, or the old value of an element or a field
                        // that is assigned to.
                        self.require(place, span, state, &mut plan);
                        holes.push(whole_part(place));
                    } else {
                        let parts: Vec<usize> = self.parts(place).collect();
                        let held: Vec<usize> = parts.iter().copied().filter(|&slot| matches!(state[slot], State::Init)).collect();
                        if let (true, Some(plan)) = (held.len() < parts.len(), plan.as_deref_mut()) {
                            let places = held.iter().map(|&slot| self.slots[slot].place.clone()).collect();
                            plan.drop_rewrites.push((block, index, places));
                        }
                        self.set(place, State::Gone(None), state);
                        holes.retain(|hole| !within(hole, place));
                    }
                }
                StmtKind::MarkMoved(place) => {
                    self.set(place, State::Gone(Some(span)), state);
                    holes.retain(|hole| !within(hole, place));
                }
            }
            if let (Some(record), Some(before)) = (record.as_deref_mut(), before) {
                // A statement that moves and destroys nothing holds the
                // same while it runs.
                let during = during.unwrap_or_else(|| before.clone());
                let held = Held { before: record.set(&before, &self.slots), during: record.set(&during, &self.slots) };
                record.cleanups.stmts[block].push(held);
            }
        }
        debug_assert!(holes.is_empty(), "a value is left with a hole in `{}`", self.f.name);
        if let Some(record) = record {
            let set = record.set(&self.held(&record.order, state, &holes), &self.slots);
            record.cleanups.terms.push(set);
        }
        if let Some(operand) = data.term.operand() {
            self.operand(operand, data.term_span, state, &mut plan);
        }
    }

    /// Notes the values that the operands take a part out of.
    fn open(&self, operands: &[&Operand], holes: &mut Vec<Place>) {
        for operand in operands {
            if let Operand::Move(place) = operand {
                if !fields_only(place) && self.tracked(place.local) {
                    holes.push(whole_part(place));
                }
            }
        }
    }

    /// Sets the state of every part of a place.
    fn set(&self, place: &Place, to: State, state: &mut [State]) {
        for slot in self.ranges[place.local].clone() {
            let whole = self.slots[slot].whole && place.path.is_empty();
            if whole || (!self.slots[slot].whole && within(&self.slots[slot].place, place)) {
                state[slot] = to;
            }
        }
    }

    /// A value is written to a place.
    fn store(&self, place: &Place, span: Span, state: &mut [State], plan: &mut Option<&mut Plan>) {
        if !self.tracked(place.local) {
            return;
        }
        if place.path.is_empty() {
            self.set(place, State::Init, state);
        } else if self.inside_one_value(place) {
            self.require(place, span, state, plan);
        } else if fields_only(place) {
            // A field can be filled again after it was moved out, but not
            // when the whole value is gone.
            self.require_whole(place.local, span, state, plan);
            self.set(place, State::Init, state);
        } else {
            self.require(place, span, state, plan);
        }
    }

    /// The operands of one statement, in evaluation order.
    fn operands(&self, operands: &[&Operand], span: Span, state: &mut [State], plan: &mut Option<&mut Plan>) {
        let mut moved: Vec<&Place> = Vec::new();
        for operand in operands {
            if let Operand::Move(place) = operand {
                if fields_only(place) && self.tracked(place.local) {
                    if moved.iter().any(|earlier| overlap(earlier, place)) {
                        if let Some(plan) = plan.as_deref_mut() {
                            let part = self.slots.iter().find(|slot| !slot.whole && slot.place == *place && !slot.name.is_empty());
                            let name = part.map_or(self.name(place.local), |slot| format!("`{}`", slot.name));
                            let msg = format!("{name} is moved twice by this expression");
                            plan.diags.push(Diag { msg, span });
                        }
                        continue;
                    }
                    moved.push(place);
                }
            }
            self.operand(operand, span, state, plan);
        }
    }

    fn operand(&self, operand: &Operand, span: Span, state: &mut [State], plan: &mut Option<&mut Plan>) {
        match operand {
            Operand::Copy(place) | Operand::Borrow(place, _) => self.require(place, span, state, plan),
            Operand::Move(place) => {
                self.require(place, span, state, plan);
                // Reading a payload value does not change the state: the
                // match that takes the enum apart marks it as moved.
                if fields_only(place) && self.tracked(place.local) {
                    self.set(place, State::Gone(Some(span)), state);
                }
            }
            _ => {}
        }
    }

    fn require_whole(&self, local: LocalId, span: Span, state: &[State], plan: &mut Option<&mut Plan>) -> bool {
        let State::Gone(moved) = state[self.ranges[local].start] else { return true };
        if let Some(plan) = plan.as_deref_mut() {
            let name = self.name(local);
            let msg = match moved {
                Some(at) if at == span => format!("{name} is moved here in a loop, so it has no value on the next iteration"),
                Some(at) => format!("{name} was moved on line {} and cannot be used here", line_col(self.src, at.start).0),
                None => format!("{name} has no value here"),
            };
            plan.diags.push(Diag { msg, span });
        }
        false
    }

    /// Reports a use of a place of which any part is gone.
    fn require(&self, place: &Place, span: Span, state: &[State], plan: &mut Option<&mut Plan>) {
        if !self.tracked(place.local) || !self.require_whole(place.local, span, state, plan) {
            return;
        }
        let Some(plan) = plan.as_deref_mut() else { return };
        let gone = self.ranges[place.local].clone().find_map(|slot| match state[slot] {
            State::Gone(moved) if !self.slots[slot].whole && overlap(&self.slots[slot].place, place) => Some((slot, moved)),
            _ => None,
        });
        let Some((slot, moved)) = gone else { return };
        let slot = &self.slots[slot];
        let part = if slot.name.is_empty() { "a part of a temporary value".to_string() } else { format!("`{}`", slot.name) };
        // The use is of the moved part itself, or of something that contains it.
        let contains = slot.place.path.len() > place.path.len();
        let msg = match moved {
            Some(at) if at == span => format!("{part} is moved here in a loop, so it has no value on the next iteration"),
            Some(at) if contains => {
                let line = line_col(self.src, at.start).0;
                format!("{} cannot be used here because {part} was moved on line {line}", self.name(place.local))
            }
            Some(at) => format!("{part} was moved on line {} and cannot be used here", line_col(self.src, at.start).0),
            None => format!("{part} has no value here"),
        };
        plan.diags.push(Diag { msg, span });
    }

    /// A `&mut` argument must not overlap any other argument, and a moved
    /// argument must not overlap a borrowed one.
    fn check_aliasing(&self, args: &[&Operand], span: Span, plan: &mut Plan) {
        for (i, first) in args.iter().enumerate() {
            for second in &args[i + 1..] {
                let (a, b) = match (first, second) {
                    (Operand::Borrow(a, true), Operand::Borrow(b, _) | Operand::Copy(b) | Operand::Move(b))
                    | (Operand::Borrow(a, false) | Operand::Copy(a) | Operand::Move(a), Operand::Borrow(b, true))
                    | (Operand::Borrow(a, false), Operand::Move(b))
                    | (Operand::Move(a), Operand::Borrow(b, false)) => (a, b),
                    _ => continue,
                };
                if !overlap_unless(a, b, &self.distinct) {
                    continue;
                }
                let name = self.name(a.local);
                let moved = matches!(first, Operand::Move(_)) || matches!(second, Operand::Move(_));
                let msg = if moved {
                    format!("{name} is moved into this call and borrowed by it at the same time")
                } else {
                    format!("{name} is borrowed with `&mut` and used by another argument of the same call")
                };
                plan.diags.push(Diag { msg, span });
            }
        }
    }
}

/// Removes or narrows the drops of values that are gone, and adds the
/// drops needed where paths join.
fn apply(f: &mut Function, mut drop_rewrites: Vec<(BlockId, usize, Vec<Place>)>, edge_drops: Vec<(BlockId, BlockId, Vec<Place>)>) {
    drop_rewrites.sort_by_key(|(block, index, _)| (*block, *index));
    for (block, index, places) in drop_rewrites.into_iter().rev() {
        let stmts = &mut f.blocks[block].stmts;
        let (line, span) = (stmts[index].line, stmts[index].span);
        let drops = places.into_iter().map(|place| Stmt { kind: StmtKind::Drop(place), line, span });
        stmts.splice(index..=index, drops);
    }

    for (from, to, places) in edge_drops {
        let span = f.blocks[from].term_span;
        let line = f.blocks[from].stmts.last().map_or(0, |stmt| stmt.line);
        let drops = places.into_iter().map(|place| Stmt { kind: StmtKind::Drop(place), line, span });
        if matches!(f.blocks[from].term, Terminator::Goto(_)) {
            f.blocks[from].stmts.extend(drops);
        } else {
            // Several edges leave `from`: put the drops in a block of their own.
            let between = f.blocks.len();
            f.blocks.push(Block { stmts: drops.collect(), term: Terminator::Goto(to), term_span: span });
            f.blocks[from].term.retarget(|target| if target == to { between } else { target });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    /// The NIR of a program, after the ownership pass.
    fn lowered(file: &str, src: &str, tests: bool) -> Module {
        let crate::Sources { mut program, text, .. } = crate::load(file, src).unwrap_or_else(|e| panic!("{file}: {e}"));
        let checked = crate::check::check(&mut program, tests).unwrap_or_else(|e| panic!("{file}: {}", e[0].msg));
        let (mut module, diags) = crate::lower::lower(&program, &checked.types, &text);
        assert!(diags.is_empty(), "{file}: {}", diags[0].msg);
        let diags = analyze(&mut module, &checked.types, &text);
        assert!(diags.is_empty(), "{file}: {}", diags[0].msg);
        assert_eq!(crate::verify::verify(&module, &checked.types), Vec::<String>::new(), "{file}");
        module
    }

    /// The names of the values that the source names; the temporaries of
    /// the compiler are written `_`.
    fn names(function: &Function, set: usize) -> String {
        let name = |place: &Place| {
            let mut name = match function.locals[place.local].name.as_str() {
                "" => "_".to_string(),
                name => name.to_string(),
            };
            for proj in &place.path {
                if let Proj::Field(index) = proj {
                    name.push_str(&format!(".{index}"));
                }
            }
            name
        };
        function.cleanups.places(set).map(name).collect::<Vec<_>>().join(" ")
    }

    /// For each call of `callee` in `caller`, what is held before it and
    /// while it runs.
    fn at(module: &Module, caller: &str, callee: &str) -> Vec<(String, String)> {
        let function = module.functions.iter().find(|f| f.name == caller).unwrap();
        let mut found = Vec::new();
        for (block, held) in function.blocks.iter().zip(&function.cleanups.stmts) {
            for (stmt, held) in block.stmts.iter().zip(held) {
                let called = match &stmt.kind {
                    StmtKind::Call(name, _) | StmtKind::Assign(_, Rvalue::Call(name, _)) => name,
                    _ => continue,
                };
                if called == callee {
                    found.push((names(function, held.before), names(function, held.during)));
                }
            }
        }
        assert!(!found.is_empty(), "no call of `{callee}` in `{caller}`");
        found
    }

    fn pair(before: &str, during: &str) -> (String, String) {
        (before.to_string(), during.to_string())
    }

    fn program(src: &str) -> Module {
        lowered("test.nx", src, false)
    }

    const HELPERS: &str = "
fn text() -> String { to_string(&1) }
fn take(s: String) {}
fn look(s: &String) {}
fn stop() {}
";

    #[test]
    fn a_held_value_is_listed_and_a_moved_one_is_not() {
        let module = program(&format!("{HELPERS}
fn main() {{
    let first = text()
    let second = text()
    stop()
    take(first)
    stop()
}}"));
        assert_eq!(at(&module, "main", "stop"), [pair("second first", "second first"), pair("second", "second")]);
        // The value is the callee's once the call runs.
        assert_eq!(at(&module, "main", "take"), [pair("second first", "second")]);
    }

    #[test]
    fn a_function_holds_the_parameters_that_it_owns() {
        let module = program(&format!("{HELPERS}
fn owns(mine: String, theirs: &String) {{ stop() }}
fn main() {{ owns(text(), &text()) }}"));
        assert_eq!(at(&module, "owns", "stop"), [pair("mine", "mine")]);
    }

    #[test]
    fn a_value_moved_on_one_path_is_not_listed_where_the_paths_join() {
        let module = program(&format!("{HELPERS}
fn pick(yes: bool) {{
    let kept = text()
    let given = text()
    if yes {{ take(given) }} else {{ stop() }}
    look(&kept)
}}
fn main() {{ pick(true) }}"));
        assert_eq!(at(&module, "pick", "stop"), [pair("given kept", "given kept")]);
        assert_eq!(at(&module, "pick", "look"), [pair("kept", "kept")]);
    }

    #[test]
    fn a_struct_lists_the_fields_that_are_still_there() {
        let module = program(&format!("{HELPERS}
struct Pair {{ a: String, n: i32, b: String }}
struct Guard {{ name: String }}
impl Drop for Guard {{ fn drop(self: &mut Guard) {{}} }}
fn main() {{
    let pair = Pair {{ a: text(), n: 1, b: text() }}
    let guard = Guard {{ name: text() }}
    stop()
    take(pair.a)
    stop()
}}"));
        assert_eq!(
            at(&module, "main", "stop"),
            [pair("guard pair.0 pair.2", "guard pair.0 pair.2"), pair("guard pair.2", "guard pair.2")],
        );
    }

    #[test]
    fn an_enum_that_is_taken_apart_is_not_listed_beside_its_parts() {
        let module = program(&format!("{HELPERS}
struct Loud {{ n: i32 }}
impl Drop for Loud {{ fn drop(self: &mut Loud) {{ stop() }} }}
enum Two {{ Both(String, Loud), Neither }}
fn main() {{
    let two = Two.Both(text(), Loud {{ n: 1 }})
    match two {{
        Two.Both(kept, _) => look(&kept),
        Two.Neither => stop(),
    }}
    stop()
}}"));
        assert_eq!(at(&module, "main", "look"), [pair("kept", "kept")]);
        // The part that the pattern does not name is destroyed, which can
        // fail: the name it did give is held, and the enum is not.
        let main = module.functions.iter().find(|f| f.name == "main").unwrap();
        let mut seen = 0;
        for (block, held) in main.blocks.iter().zip(&main.cleanups.stmts) {
            for (stmt, held) in block.stmts.iter().zip(held) {
                if matches!(&stmt.kind, StmtKind::Drop(place) if !place.path.is_empty()) {
                    assert_eq!(names(main, held.during), "kept");
                    seen += 1;
                }
            }
        }
        assert_eq!(seen, 1);
    }

    #[test]
    fn a_list_is_not_dropped_while_an_element_of_it_is_replaced() {
        let module = program(&format!("{HELPERS}
fn main() {{
    let mut list: List<String> = list_new()
    list_push(&mut list, text())
    list[0] = text()
    stop()
}}"));
        let main = module.functions.iter().find(|f| f.name == "main").unwrap();
        let mut seen = 0;
        for (block, held) in main.blocks.iter().zip(&main.cleanups.stmts) {
            for (stmt, held) in block.stmts.iter().zip(held) {
                if matches!(&stmt.kind, StmtKind::Drop(place) if !place.path.is_empty()) {
                    // The index is checked with the list and the new
                    // value held, and the old value is destroyed with
                    // only the new one held.
                    assert_eq!(names(main, held.before), "_ list");
                    assert_eq!(names(main, held.during), "_");
                    seen += 1;
                }
            }
        }
        assert_eq!(seen, 1);
        assert_eq!(at(&module, "main", "stop"), [pair("list", "list")]);
    }

    #[test]
    fn a_value_of_a_loop_is_listed_only_inside_it() {
        let module = program(&format!("{HELPERS}
fn main() {{
    let mut i = 0
    while i < 2 {{
        let inside = text()
        look(&inside)
        i = i + 1
    }}
    stop()
}}"));
        assert_eq!(at(&module, "main", "look"), [pair("inside", "inside")]);
        assert_eq!(at(&module, "main", "stop"), [pair("", "")]);
    }

    fn sources(dir: &Path, found: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                sources(&path, found);
            } else if path.extension().is_some_and(|extension| extension == "nx") {
                found.push(path);
            }
        }
    }

    /// Where a function returns, the values that it has to drop are
    /// dropped. So a set that is not empty there, but for the value that
    /// is returned, is a value that is counted as held and is not. This
    /// is checked on every test file and example of the repository, which
    /// also runs the checks of `verify.rs` on their sets.
    #[test]
    fn nothing_is_held_where_a_function_returns() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let mut files = Vec::new();
        for dir in ["std", "examples", "packages"] {
            sources(&root.join(dir), &mut files);
        }
        let mut returns = 0;
        for path in files {
            let name = path.to_str().unwrap();
            let src = std::fs::read_to_string(&path).unwrap();
            let tests = src.lines().any(|line| line.starts_with("fn test_") || line.starts_with("pub fn test_"));
            // A module without `main` is compiled by the file that imports it.
            if !tests && !src.lines().any(|line| line.starts_with("fn main(") || line.starts_with("pub fn main(")) {
                continue;
            }
            let module = lowered(name, &src, tests);
            for f in &module.functions {
                for (block, &set) in f.blocks.iter().zip(&f.cleanups.terms) {
                    let Terminator::Return(value) = &block.term else { continue };
                    let given = match value {
                        Some(Operand::Move(place)) => Some(place),
                        _ => None,
                    };
                    let left: Vec<&Place> = f.cleanups.places(set).filter(|place| given.is_none_or(|g| !overlap(place, g))).collect();
                    assert!(left.is_empty(), "{name}: fn {} still holds {} where it returns", f.name, names(f, set));
                    returns += 1;
                }
            }
        }
        assert!(returns > 1000, "only {returns} returns were looked at");
    }
}

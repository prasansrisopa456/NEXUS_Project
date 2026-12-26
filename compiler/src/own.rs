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

use crate::ast::Ty;
use crate::check::{Types, DISTINCT};
use std::collections::HashSet;
use crate::diag::{line_col, Diag, Span};
use crate::nir::*;

pub fn analyze(module: &mut Module, types: &Types, src: &str) -> Vec<Diag> {
    let mut diags = Vec::new();
    for function in &mut module.functions {
        let plan = Analysis::new(function, types, src).run();
        diags.extend(plan.diags);
        apply(function, plan.drop_rewrites, plan.edge_drops);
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

    fn run(&self) -> Plan {
        let f = self.f;
        let mut plan = Plan::default();

        // Fixed point: the state on entry to each block.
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
            self.walk(block, &mut state, None);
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

        // Report problems and plan the changes.
        for block in 0..f.blocks.len() {
            let Some(mut state) = entries[block].clone() else { continue };
            self.walk(block, &mut state, Some(&mut plan));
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

    /// Applies the effect of one block to `state`. With a plan, also
    /// records errors and the drops that have to change.
    fn walk(&self, block: BlockId, state: &mut [State], mut plan: Option<&mut Plan>) {
        let data = &self.f.blocks[block];
        for (index, stmt) in data.stmts.iter().enumerate() {
            let span = stmt.span;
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
                    self.store(place, span, state, &mut plan);
                }
                StmtKind::Call(_, args) => {
                    if let Some(plan) = plan.as_deref_mut() {
                        self.check_aliasing(&args.iter().collect::<Vec<_>>(), span, plan);
                    }
                    self.operands(&args.iter().collect::<Vec<_>>(), span, state, &mut plan);
                }
                StmtKind::Print(operand) => self.operand(operand, span, state, &mut plan),
                StmtKind::Drop(place) => {
                    if !self.tracked(place.local) {
                        continue;
                    }
                    if !fields_only(place) {
                        // A payload value, dropped while its enum is taken apart,
                        // or a list element that is about to be replaced.
                        self.require(place, span, state, &mut plan);
                        continue;
                    }
                    if self.inside_one_value(place) {
                        // The old value of a field that is assigned to.
                        self.require(place, span, state, &mut plan);
                        continue;
                    }
                    let parts: Vec<usize> = self.parts(place).collect();
                    let held: Vec<usize> = parts.iter().copied().filter(|&slot| matches!(state[slot], State::Init)).collect();
                    if let (true, Some(plan)) = (held.len() < parts.len(), plan.as_deref_mut()) {
                        let places = held.iter().map(|&slot| self.slots[slot].place.clone()).collect();
                        plan.drop_rewrites.push((block, index, places));
                    }
                    self.set(place, State::Gone(None), state);
                }
                StmtKind::MarkMoved(place) => self.set(place, State::Gone(Some(span)), state),
            }
        }
        if let Some(operand) = data.term.operand() {
            self.operand(operand, data.term_span, state, &mut plan);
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

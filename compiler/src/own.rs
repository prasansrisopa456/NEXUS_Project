//! Ownership analysis on NIR.
//!
//! For every local whose type owns memory, a forward dataflow analysis
//! computes at each program point whether the local definitely holds a
//! value. With that information this pass:
//!
//! 1. rejects any use of a local that has been moved away;
//! 2. rejects calls whose arguments would alias a `&mut` borrow, or that
//!    move a value they also borrow;
//! 3. removes `drop` statements for locals that hold no value there;
//! 4. where control-flow paths join and only some of them still hold the
//!    value, drops it on those paths, so that after the join the local is
//!    uniformly empty.
//!
//! Borrows exist only as call arguments, so they end when the call returns
//! and need no lifetime tracking. After this pass every value is destroyed
//! exactly once on every path, with no run-time flags.

use crate::check::Types;
use crate::diag::{line_col, Diag, Span};
use crate::nir::*;

pub fn analyze(module: &mut Module, types: &Types, src: &str) -> Vec<Diag> {
    let mut diags = Vec::new();
    for function in &mut module.functions {
        let plan = Analysis::new(function, types, src).run();
        diags.extend(plan.diags);
        apply(function, plan.dead_drops, plan.edge_drops);
    }
    diags
}

#[derive(Clone, Copy)]
enum State {
    /// The local holds a value.
    Init,
    /// The local holds no value. The span is where it was moved, if it was.
    Gone(Option<Span>),
}

#[derive(Default)]
struct Plan {
    diags: Vec<Diag>,
    /// (block, statement index) of drops to delete.
    dead_drops: Vec<(BlockId, usize)>,
    /// (from, to, locals to drop on that edge).
    edge_drops: Vec<(BlockId, BlockId, Vec<LocalId>)>,
}

struct Analysis<'a> {
    f: &'a Function,
    src: &'a str,
    /// Locals whose state matters: they own memory and are not borrowed.
    tracked: Vec<bool>,
}

/// Two places overlap if one is the other or a part of it.
fn overlap(a: &Place, b: &Place) -> bool {
    a.local == b.local && a.path.iter().zip(&b.path).all(|(x, y)| x == y)
}

impl<'a> Analysis<'a> {
    fn new(f: &'a Function, types: &Types, src: &'a str) -> Analysis<'a> {
        let tracked = f.locals.iter().map(|local| types.needs_drop(&local.ty) && !local.by_ref).collect();
        Analysis { f, src, tracked }
    }

    fn name(&self, local: LocalId) -> String {
        match self.f.locals[local].name.as_str() {
            "" => "a temporary value".to_string(),
            name => format!("`{name}`"),
        }
    }

    fn run(&self) -> Plan {
        let f = self.f;
        let mut plan = Plan::default();

        // Fixed point: the state on entry to each block.
        let entry: Vec<State> = (0..f.locals.len()).map(|i| if i < f.params { State::Init } else { State::Gone(None) }).collect();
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
                let locals: Vec<LocalId> = (0..f.locals.len())
                    .filter(|&l| self.tracked[l] && matches!((state[l], target_entry[l]), (State::Init, State::Gone(_))))
                    .collect();
                let planned = plan.edge_drops.iter().any(|(from, to, _)| (*from, *to) == (block, target));
                if !locals.is_empty() && !planned {
                    plan.edge_drops.push((block, target, locals));
                }
            }
        }
        plan.diags.sort_by_key(|diag| diag.span.start);
        plan.diags.dedup_by(|a, b| a.span == b.span && a.msg == b.msg);
        plan
    }

    /// Applies the effect of one block to `state`. With a plan, also
    /// records errors and the drops that have nothing to destroy.
    fn walk(&self, block: BlockId, state: &mut [State], mut plan: Option<&mut Plan>) {
        let data = &self.f.blocks[block];
        for (index, stmt) in data.stmts.iter().enumerate() {
            let span = stmt.span;
            match &stmt.kind {
                StmtKind::Assign(place, rvalue) => {
                    if let Rvalue::Tag(source) = rvalue {
                        self.require(source.local, span, state, &mut plan);
                    }
                    let operands = rvalue.operands();
                    if let (Rvalue::Call(..), Some(plan)) = (rvalue, plan.as_deref_mut()) {
                        self.check_aliasing(&operands, span, plan);
                    }
                    self.operands(&operands, span, state, &mut plan);
                    if place.path.is_empty() {
                        state[place.local] = State::Init;
                    } else {
                        self.require(place.local, span, state, &mut plan);
                    }
                }
                StmtKind::Call(_, args) => {
                    if let Some(plan) = plan.as_deref_mut() {
                        self.check_aliasing(&args.iter().collect::<Vec<_>>(), span, plan);
                    }
                    self.operands(&args.iter().collect::<Vec<_>>(), span, state, &mut plan);
                }
                StmtKind::Print(operand) => self.operand(operand, span, state, &mut plan),
                StmtKind::Drop(place) => {
                    let local = place.local;
                    if !place.path.is_empty() {
                        self.require(local, span, state, &mut plan);
                    } else if self.tracked[local] {
                        if let (State::Gone(_), Some(plan)) = (state[local], plan.as_deref_mut()) {
                            plan.dead_drops.push((block, index));
                        }
                        state[local] = State::Gone(None);
                    }
                }
                StmtKind::MarkMoved(local) => state[*local] = State::Gone(Some(span)),
            }
        }
        if let Some(operand) = data.term.operand() {
            self.operand(operand, data.term_span, state, &mut plan);
        }
    }

    /// The operands of one statement, in evaluation order.
    fn operands(&self, operands: &[&Operand], span: Span, state: &mut [State], plan: &mut Option<&mut Plan>) {
        let mut moved: Vec<LocalId> = Vec::new();
        for operand in operands {
            if let Operand::Move(place) = operand {
                if place.path.is_empty() && self.tracked[place.local] {
                    if moved.contains(&place.local) {
                        if let Some(plan) = plan.as_deref_mut() {
                            let msg = format!("{} is moved twice by this expression", self.name(place.local));
                            plan.diags.push(Diag { msg, span });
                        }
                        continue;
                    }
                    moved.push(place.local);
                }
            }
            self.operand(operand, span, state, plan);
        }
    }

    fn operand(&self, operand: &Operand, span: Span, state: &mut [State], plan: &mut Option<&mut Plan>) {
        match operand {
            Operand::Copy(place) | Operand::Borrow(place, _) => self.require(place.local, span, state, plan),
            Operand::Move(place) => {
                self.require(place.local, span, state, plan);
                if place.path.is_empty() && self.tracked[place.local] {
                    state[place.local] = State::Gone(Some(span));
                }
            }
            _ => {}
        }
    }

    /// Reports a use of a local that holds no value.
    fn require(&self, local: LocalId, span: Span, state: &[State], plan: &mut Option<&mut Plan>) {
        let (State::Gone(moved), Some(plan)) = (state[local], plan.as_deref_mut()) else { return };
        if !self.tracked[local] {
            return;
        }
        let name = self.name(local);
        let msg = match moved {
            Some(at) if at == span => format!("{name} is moved here in a loop, so it has no value on the next iteration"),
            Some(at) => {
                format!("{name} was moved on line {} and cannot be used here", line_col(self.src, at.start).0)
            }
            None => format!("{name} has no value here"),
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
                if !overlap(a, b) {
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

/// Deletes the drops that have nothing to destroy and adds the drops
/// needed where paths join.
fn apply(f: &mut Function, mut dead_drops: Vec<(BlockId, usize)>, edge_drops: Vec<(BlockId, BlockId, Vec<LocalId>)>) {
    dead_drops.sort();
    for (block, index) in dead_drops.into_iter().rev() {
        f.blocks[block].stmts.remove(index);
    }

    for (from, to, locals) in edge_drops {
        let span = f.blocks[from].term_span;
        let line = f.blocks[from].stmts.last().map_or(0, |stmt| stmt.line);
        let drops = locals.into_iter().map(|local| Stmt { kind: StmtKind::Drop(Place::local(local)), line, span });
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

//! The check of borrows that a call returns.
//!
//! A local that holds such a borrow holds an address into a value of
//! this function or of its caller. This pass shows that the address is
//! good at every use: that between the call and the last use of the
//! local nothing writes to, moves, ends, or mutably borrows the memory
//! that the address may point into, and, for a `&mut` borrow, that
//! nothing reads it either.
//!
//! It is one analysis over the control-flow graph of a function, in
//! three steps.
//!
//! 1. *Loans.* For each such local, the places that it may have been
//!    made from, at each point of the function. A call that returns
//!    `&T` may return a borrow of any argument that it took by `&` or
//!    `&mut`; a call that returns `&mut T`, of any argument that it
//!    took by `&mut`. An argument that is itself reached through such
//!    a local stands for all the loans of that local. Where two paths
//!    of the program meet, the loans of both hold.
//! 2. *Liveness.* A loan matters at a point only if its local is used
//!    on some path after that point.
//! 3. *Conflicts.* Every statement is a list of accesses: reads,
//!    writes and moves of places. An access conflicts with a loan that
//!    matters there if the two places may be the same memory, or one
//!    may contain the other, and the access is not a read or the loan
//!    is of a `&mut` borrow.
//!
//! What it relies on from the rest of the compiler: a borrow cannot be
//! stored in a value, so the locals with `by_ref` are the only
//! addresses there are; two `&mut` or `&` and `&mut` arguments of one
//! call do not overlap (`own.rs`); and a name that a `let` or a pattern
//! gives to a place is that place written out again at each use, so an
//! access through such a name is seen here as an access to the place.
//! The second kind of name has its own, simpler rule in `lower.rs`:
//! what contains the place keeps its shape while the name can be used.

use crate::ast::{Mode, Ty};
use crate::check::Types;
use crate::diag::{Diag, Span};
use crate::nir::{Function, LocalId, Module, Operand, Place, Proj, Rvalue, Stmt, StmtKind, Terminator};

/// A place that a borrow may point into.
#[derive(Clone, PartialEq)]
struct Loan {
    place: Place,
    /// True if the borrow is `&mut`: it is the only way to the place.
    exclusive: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Read,
    Write,
    Move,
}

/// One thing that a statement does to a place.
struct Access {
    place: Place,
    kind: Kind,
    /// "assign to", "mutably borrow", "borrow", "move" or "end".
    verb: &'static str,
}

/// The loans of every local, on entry to a block or before a statement.
type State = Vec<Vec<Loan>>;

/// Checks that every borrow a function returns points into what its
/// caller owns. This runs before the ownership pass, which would call
/// a returned borrow of a local a use of a value that has ended.
pub fn returns(module: &Module, types: &Types) -> Vec<Diag> {
    let mut diags = Vec::new();
    for function in &module.functions {
        Analysis { f: function, types }.run(&mut diags, true);
    }
    diags
}

/// Checks that nothing breaks a borrow that a call returned while the
/// borrow is in use. This runs after the ownership pass, when the
/// places where values end are final.
pub fn analyze(module: &Module, types: &Types) -> Vec<Diag> {
    let mut diags = Vec::new();
    for function in &module.functions {
        Analysis { f: function, types }.run(&mut diags, false);
    }
    diags
}

struct Analysis<'a> {
    f: &'a Function,
    types: &'a Types,
}

/// True if two paths from the same local may name the same memory, or
/// one may name memory inside the other. Two fields of a struct, and
/// two values of the payload of one variant, are apart; everything
/// else may meet: elements and parts of a list, whose indexes are only
/// known when the program runs, and payloads of two variants, which
/// lie in the same bytes.
fn overlap(a: &[Proj], b: &[Proj]) -> bool {
    for (x, y) in a.iter().zip(b) {
        match (x, y) {
            (Proj::Field(i), Proj::Field(j)) if i != j => return false,
            (Proj::Payload { variant: v, index: i }, Proj::Payload { variant: w, index: j }) if v == w && i != j => {
                return false;
            }
            _ => {}
        }
    }
    true
}

impl<'a> Analysis<'a> {
    /// True for a local that holds a borrow a call returned.
    fn holds_borrow(&self, local: LocalId) -> bool {
        local >= self.f.params && self.f.locals[local].by_ref
    }

    /// The local that this statement gives a new borrow to: the result
    /// of a call of a function that returns a borrow. Any other
    /// assignment to such a local writes through the borrow.
    fn defined(&self, stmt: &Stmt) -> Option<LocalId> {
        match &stmt.kind {
            StmtKind::Assign(place, Rvalue::Call(name, _)) if place.path.is_empty() && self.holds_borrow(place.local) => {
                self.types.fns.get(name).is_some_and(|sig| sig.ret_mode != Mode::Own).then_some(place.local)
            }
            _ => None,
        }
    }

    fn operands<'s>(&self, stmt: &'s Stmt) -> Vec<&'s Operand> {
        match &stmt.kind {
            StmtKind::Assign(_, rvalue) => rvalue.operands(),
            StmtKind::Call(_, args) => args.iter().collect(),
            StmtKind::Print(operand) => vec![operand],
            StmtKind::Drop(_) | StmtKind::MarkMoved(_) => Vec::new(),
        }
    }

    /// The places that a statement touches, with the local at the root
    /// of each.
    fn places<'s>(&self, stmt: &'s Stmt) -> Vec<&'s Place> {
        let mut places: Vec<&Place> = self
            .operands(stmt)
            .into_iter()
            .filter_map(|operand| match operand {
                Operand::Copy(place) | Operand::Move(place) | Operand::Borrow(place, _) => Some(place),
                _ => None,
            })
            .collect();
        match &stmt.kind {
            StmtKind::Assign(place, rvalue) => {
                // Giving a local its borrow is not a use of the local.
                if self.defined(stmt).is_none() {
                    places.push(place);
                }
                if let Rvalue::Tag(subject) = rvalue {
                    places.push(subject);
                }
            }
            StmtKind::Drop(place) | StmtKind::MarkMoved(place) => places.push(place),
            StmtKind::Call(..) | StmtKind::Print(_) => {}
        }
        places
    }

    /// The locals with a borrow that a statement uses.
    fn used(&self, stmt: &Stmt) -> Vec<LocalId> {
        let mut used: Vec<LocalId> =
            self.places(stmt).into_iter().map(|place| place.local).filter(|local| self.holds_borrow(*local)).collect();
        if let StmtKind::Assign(_, Rvalue::Present(local)) = &stmt.kind {
            used.push(*local);
        }
        used
    }

    fn used_by_term(&self, term: &Terminator) -> Option<LocalId> {
        match term.operand()? {
            Operand::Copy(place) | Operand::Move(place) | Operand::Borrow(place, _) if self.holds_borrow(place.local) => {
                Some(place.local)
            }
            _ => None,
        }
    }

    /// What a borrow of `place` may point into: the place, or, if the
    /// place is reached through another borrow, all that that one may
    /// point into.
    fn sources(&self, state: &State, place: &Place, exclusive: bool, out: &mut Vec<Loan>) {
        let mut add = |loan: Loan| {
            if !out.contains(&loan) {
                out.push(loan);
            }
        };
        if self.holds_borrow(place.local) {
            for loan in &state[place.local] {
                add(Loan { place: loan.place.clone(), exclusive });
            }
        } else if !self.is_text(place) {
            add(Loan { place: place.clone(), exclusive });
        }
    }

    /// True for a part of a `str`: it is a part of the program's own
    /// text, which nothing can change and which never ends. The whole of
    /// a `str` local is not: a borrow of it is the address of the local.
    fn is_text(&self, place: &Place) -> bool {
        self.f.locals[place.local].ty == Ty::Str
            && !place.path.is_empty()
            && place.path.iter().all(|proj| matches!(proj, Proj::Range(..)))
    }

    /// The loans that a call gives to the local that takes its result.
    fn loans_of(&self, state: &State, stmt: &Stmt) -> Vec<Loan> {
        let mut loans = Vec::new();
        let StmtKind::Assign(_, Rvalue::Call(name, args)) = &stmt.kind else { return loans };
        let returns_mut = self.types.fns.get(name).is_some_and(|sig| sig.ret_mode == Mode::Mut);
        for operand in args {
            // A `&mut` borrow can only come from a `&mut` parameter.
            if let Operand::Borrow(place, mutable) = operand {
                if !returns_mut || *mutable {
                    self.sources(state, place, returns_mut, &mut loans);
                }
            }
        }
        loans
    }

    fn accesses(&self, stmt: &Stmt) -> Vec<Access> {
        let mut accesses: Vec<Access> = self.operands(stmt).into_iter().filter_map(access_of).collect();
        match &stmt.kind {
            StmtKind::Assign(place, rvalue) => {
                if let Rvalue::Tag(subject) = rvalue {
                    accesses.push(Access { place: subject.clone(), kind: Kind::Read, verb: "borrow" });
                }
                if self.defined(stmt).is_none() {
                    accesses.push(Access { place: place.clone(), kind: Kind::Write, verb: "assign to" });
                }
            }
            StmtKind::Drop(place) => accesses.push(Access { place: place.clone(), kind: Kind::Write, verb: "end" }),
            StmtKind::MarkMoved(place) => accesses.push(Access { place: place.clone(), kind: Kind::Move, verb: "move" }),
            StmtKind::Call(..) | StmtKind::Print(_) => {}
        }
        accesses
    }

    /// The first loan of a borrow in `active` that the access breaks,
    /// with the local that holds the borrow.
    fn conflict(&self, state: &State, active: &[LocalId], access: &Access) -> Option<LocalId> {
        // An access through a borrow is an access to all that the
        // borrow may point into.
        let through = self.holds_borrow(access.place.local).then_some(access.place.local);
        let reached: Vec<Place> = match through {
            Some(local) => state[local].iter().map(|loan| loan.place.clone()).collect(),
            None => vec![access.place.clone()],
        };
        for place in &reached {
            // A change inside a `Shared` value may first give its owner
            // a copy of the whole value, so it is a change of the owner.
            let shared = place.path.iter().position(|proj| *proj == Proj::Deref).filter(|_| access.kind != Kind::Read);
            let path = &place.path[..shared.unwrap_or(place.path.len())];
            for &holder in active {
                if Some(holder) == through {
                    continue;
                }
                for loan in &state[holder] {
                    let breaks = access.kind != Kind::Read || loan.exclusive;
                    if breaks && loan.place.local == place.local && overlap(path, &loan.place.path) {
                        return Some(holder);
                    }
                }
            }
        }
        None
    }

    fn report(&self, diags: &mut Vec<Diag>, span: Span, verb: &str, holder: LocalId, touched: LocalId) {
        // One line of source is several statements (an assignment first
        // ends the old value): one message for it, about the last of them.
        if diags.last().is_some_and(|last| last.span.start == span.start && last.span.end == span.end) {
            diags.pop();
        }
        let name = &self.f.locals[touched].name;
        let what = if name.is_empty() { "this value".to_string() } else { format!("`{name}`") };
        let why = match self.f.locals[holder].name.as_str() {
            "" => "a borrow that a call returned may refer to it and is still in use".to_string(),
            // The names that `for` gives cannot be written in a program.
            name if name.starts_with('$') => "a `for` loop is walking a list that may be inside it".to_string(),
            name => format!("`{name}` borrows from it and is used later"),
        };
        let msg = match verb {
            "end" => format!("{what} is replaced or ends here, but {why}"),
            verb => format!("cannot {verb} {what} here, because {why}"),
        };
        diags.push(Diag { msg, span });
    }

    fn run(&self, diags: &mut Vec<Diag>, returns: bool) {
        let f = self.f;
        let any = (f.params..f.locals.len()).any(|local| self.holds_borrow(local));
        if !any && !(returns && f.ret_mode != Mode::Own) {
            return;
        }
        let blocks = f.blocks.len();

        // Liveness, backwards: the locals with a borrow that are used
        // after the end of each block.
        let mut live_out: Vec<Vec<bool>> = vec![vec![false; f.locals.len()]; blocks];
        let mut changed = true;
        while changed {
            changed = false;
            for block in (0..blocks).rev() {
                let mut live = vec![false; f.locals.len()];
                for target in f.blocks[block].term.successors() {
                    let entry = self.live_before(target, &live_out[target]);
                    for (slot, on) in live.iter_mut().zip(entry) {
                        *slot |= on;
                    }
                }
                if live != live_out[block] {
                    live_out[block] = live;
                    changed = true;
                }
            }
        }

        // Loans, forwards: what each borrow may point into on entry to
        // each block. Loans are only added, so this ends.
        let mut entries: Vec<Option<State>> = vec![None; blocks];
        entries[0] = Some(vec![Vec::new(); f.locals.len()]);
        let mut work = vec![0];
        while let Some(block) = work.pop() {
            let mut state = entries[block].clone().unwrap();
            for stmt in &f.blocks[block].stmts {
                self.step(&mut state, stmt);
            }
            for target in f.blocks[block].term.successors() {
                let grew = match &mut entries[target] {
                    Some(entry) => {
                        let mut grew = false;
                        for (known, found) in entry.iter_mut().zip(&state) {
                            for loan in found {
                                if !known.contains(loan) {
                                    known.push(loan.clone());
                                    grew = true;
                                }
                            }
                        }
                        grew
                    }
                    entry => {
                        *entry = Some(state.clone());
                        true
                    }
                };
                if grew && !work.contains(&target) {
                    work.push(target);
                }
            }
        }

        // A borrow that the function returns must point into what its
        // caller owns.
        let before = diags.len();
        for block in 0..blocks {
            let Some(mut state) = entries[block].clone() else { continue };
            for stmt in &f.blocks[block].stmts {
                self.step(&mut state, stmt);
            }
            let data = &f.blocks[block];
            if let (true, Terminator::Return(Some(Operand::Borrow(place, _)))) = (f.ret_mode != Mode::Own, &data.term) {
                self.check_return(diags, &state, place, data.term_span);
            }
        }
        if returns || diags.len() > before {
            return;
        }
        diags.truncate(before);

        // Conflicts.
        for block in 0..blocks {
            let Some(mut state) = entries[block].clone() else { continue };
            let data = &f.blocks[block];
            // The locals in use after each statement.
            let mut live = live_out[block].clone();
            if let Some(local) = self.used_by_term(&data.term) {
                live[local] = true;
            }
            let mut after = Vec::with_capacity(data.stmts.len());
            for stmt in data.stmts.iter().rev() {
                after.push(live.clone());
                if let Some(local) = self.defined(stmt) {
                    live[local] = false;
                }
                for local in self.used(stmt) {
                    live[local] = true;
                }
            }
            after.reverse();
            for (stmt, live) in data.stmts.iter().zip(&after) {
                // A borrow counts for this statement if it is used
                // later, or if the statement passes it on as a borrow:
                // then the two are in use at the same time. A value
                // that is read through a borrow is read before the
                // statement changes anything.
                let defined = self.defined(stmt);
                let mut active: Vec<LocalId> = (f.params..f.locals.len()).filter(|&local| live[local]).collect();
                for operand in self.operands(stmt) {
                    if let Operand::Borrow(place, _) = operand {
                        if self.holds_borrow(place.local) && !active.contains(&place.local) {
                            active.push(place.local);
                        }
                    }
                }
                active.retain(|local| Some(*local) != defined);
                for access in self.accesses(stmt) {
                    if let Some(holder) = self.conflict(&state, &active, &access) {
                        self.report(diags, stmt.span, access.verb, holder, access.place.local);
                        break;
                    }
                }
                self.step(&mut state, stmt);
            }
            // What the block ends with reads or borrows a place too.
            if let Some(access) = data.term.operand().and_then(access_of) {
                let active: Vec<LocalId> = (f.params..f.locals.len()).filter(|&local| live_out[block][local]).collect();
                if let Some(holder) = self.conflict(&state, &active, &access) {
                    self.report(diags, data.term_span, access.verb, holder, access.place.local);
                }
            }
        }
    }

    /// The locals with a borrow that are in use on entry to a block,
    /// given those in use at its end.
    fn live_before(&self, block: usize, live_out: &[bool]) -> Vec<bool> {
        let data = &self.f.blocks[block];
        let mut live = live_out.to_vec();
        if let Some(local) = self.used_by_term(&data.term) {
            live[local] = true;
        }
        for stmt in data.stmts.iter().rev() {
            if let Some(local) = self.defined(stmt) {
                live[local] = false;
            }
            for local in self.used(stmt) {
                live[local] = true;
            }
        }
        live
    }

    /// The effect of a statement on the loans.
    fn step(&self, state: &mut State, stmt: &Stmt) {
        if let Some(local) = self.defined(stmt) {
            state[local] = self.loans_of(state, stmt);
        }
    }

    fn check_return(&self, diags: &mut Vec<Diag>, state: &State, place: &Place, span: Span) {
        let f = self.f;
        let of_caller = |local: LocalId| local < f.params && f.locals[local].by_ref;
        let root = &f.locals[place.local];
        let holds = self.holds_borrow(place.local);
        let stays = match holds {
            true => state[place.local].iter().all(|loan| of_caller(loan.place.local)),
            false => of_caller(place.local) || self.is_text(place),
        };
        if stays {
            return;
        }
        let what = if root.name.is_empty() { "this value".to_string() } else { format!("`{}`", root.name) };
        let why = match holds {
            true => "it may refer to a value that ends with this function",
            false => "it ends with this function",
        };
        let msg = format!("cannot return a borrow of {what}, because {why}; a returned borrow comes from a `&` or `&mut` parameter");
        diags.push(Diag { msg, span });
    }
}

fn access_of(operand: &Operand) -> Option<Access> {
    let (place, kind, verb) = match operand {
        Operand::Copy(place) => (place, Kind::Read, "borrow"),
        Operand::Move(place) => (place, Kind::Move, "move"),
        Operand::Borrow(place, false) => (place, Kind::Read, "borrow"),
        Operand::Borrow(place, true) => (place, Kind::Write, "mutably borrow"),
        _ => return None,
    };
    Some(Access { place: place.clone(), kind, verb })
}

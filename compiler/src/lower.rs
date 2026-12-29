//! Lowers the checked syntax tree to NIR.
//!
//! Ownership is made explicit here. A value whose type owns memory is read
//! with `move`, and every local of such a type gets a `drop` at each exit of
//! the scope that created it. The ownership pass later removes the drops of
//! locals that were moved away and rejects uses of moved values.

use crate::ast::*;
use crate::check::{value_call, Types, DISTINCT};
use crate::diag::{Diag, Lines, Span};
use crate::nir::{self, BlockId, LocalId, Operand, Place, Proj, Rvalue, StmtKind, Terminator};
use std::collections::{HashMap, HashSet};

pub fn lower(prog: &Program, types: &Types, src: &str) -> (nir::Module, Vec<Diag>) {
    let mut functions = Vec::new();
    let mut diags = Vec::new();
    let lines = Lines::new(src);
    for item in &prog.items {
        if let Item::Fn(decl) = item {
            let (function, mut found) = Builder::new(types, &lines, decl).build(decl);
            functions.push(function);
            diags.append(&mut found);
        }
    }
    (nir::Module { functions }, diags)
}

#[derive(Default)]
struct Scope {
    /// Variable name -> local; `None` for variables without storage.
    names: HashMap<String, Option<LocalId>>,
    /// Locals created in this scope whose type needs a drop.
    owned: Vec<LocalId>,
    /// Names bound by a pattern to a value that stays where it is: a
    /// payload of an enum that is borrowed or sits in a list.
    aliases: HashMap<String, Place>,
    /// The aliases that a `let` made by borrowing: `let name = &place`.
    /// A value cannot be moved out through such a name.
    borrows: HashSet<String>,
}

/// What a lock forbids, and for how much of the value.
#[derive(Clone, Copy, PartialEq)]
enum LockKind {
    /// What contains the place keeps its shape; the place itself may change.
    Inside,
    /// So does the place itself.
    Whole,
    /// Nothing is forbidden here: a borrow that a call returned may
    /// refer to the place. Whether the borrow stays good is checked on
    /// the IR, in `borrow.rs`; the lock only says that the value being
    /// worked out depends on a borrow, so that it is read in time
    /// (see `settle`).
    Mark,
}

/// Who holds a lock.
#[derive(Clone)]
enum Holder {
    /// A pattern of an enclosing `match` arm.
    Pattern,
    /// `let name = &place`.
    Let(String),
    /// A borrow that a call returned.
    Call,
    /// The list that a `for` loop walks.
    Loop,
}

#[derive(Clone)]
struct Lock {
    place: Place,
    kind: LockKind,
    holder: Holder,
}

struct Builder<'a> {
    types: &'a Types,
    lines: &'a Lines,
    ret: Ty,
    ret_mode: Mode,
    /// The locals that hold a borrow a call returned.
    bound: HashSet<LocalId>,
    locals: Vec<nir::Local>,
    blocks: Vec<(Vec<nir::Stmt>, Option<(Terminator, Span)>)>,
    current: BlockId,
    scopes: Vec<Scope>,
    /// (continue target, break target, scope depth at loop entry).
    loops: Vec<(BlockId, BlockId, usize)>,
    /// The places that cannot change now. A pattern of an enclosing
    /// `match` arm locks the enum whose payload it refers to, until the
    /// arm ends. A `let` that borrows locks what contains the value, up
    /// to the last statement of its block that uses the name. A borrow
    /// that a call returned leaves a mark until the value it is part of
    /// has been worked out; what it must not be broken by is checked
    /// in `borrow.rs`.
    locks: Vec<Lock>,
    diags: Vec<Diag>,
}

/// True if evaluating the expression cannot change any variable.
fn is_simple(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Bool(_) | ExprKind::Str(_) | ExprKind::Ident(_) => true,
        ExprKind::Field(base, _) | ExprKind::Borrow { expr: base, .. } => is_simple(base),
        _ => false,
    }
}

/// The closing brace of a block, where its scope ends.
/// True if the expression uses the name anywhere in it. A name that
/// is declared again inside still counts, which only makes a borrow
/// last longer than it has to.
fn mentions(expr: &Expr, name: &str) -> bool {
    let any = |exprs: &[&Expr]| exprs.iter().any(|expr| mentions(expr, name));
    let block = |block: &Block| {
        let stmts = block.stmts.iter().map(|stmt| match stmt {
            Stmt::Let { init, .. } => init,
            Stmt::Expr(expr) => expr,
        });
        stmts.chain(block.tail.as_deref()).any(|expr| mentions(expr, name))
    };
    match &expr.kind {
        ExprKind::Ident(found) => found == name,
        ExprKind::Int(_) | ExprKind::Bits(_) | ExprKind::Float(_) | ExprKind::Bool(_) | ExprKind::Str(_) | ExprKind::FnRef(_) => false,
        ExprKind::Break | ExprKind::Continue | ExprKind::Return(None) => false,
        ExprKind::Unary(_, a)
        | ExprKind::Deref(a)
        | ExprKind::Cast(a, _)
        | ExprKind::Borrow { expr: a, .. }
        | ExprKind::Field(a, _)
        | ExprKind::Try(a)
        | ExprKind::Print(a)
        | ExprKind::Return(Some(a)) => mentions(a, name),
        ExprKind::Binary(_, a, b) | ExprKind::Index(a, b) | ExprKind::Assign { target: a, value: b, .. } => any(&[a, b]),
        ExprKind::Slice { base, start, end } => {
            mentions(base, name) || [start, end].into_iter().flatten().any(|bound| mentions(bound, name))
        }
        ExprKind::Call { callee, args, .. } | ExprKind::CallValue { callee, args } => {
            mentions(callee, name) || args.iter().any(|arg| mentions(arg, name))
        }
        ExprKind::FnCall { args, .. } | ExprKind::EnumCtor { args, .. } => args.iter().any(|arg| mentions(arg, name)),
        ExprKind::StructLit { fields, .. } => fields.iter().any(|(_, value, _)| mentions(value, name)),
        ExprKind::If { cond, then, els } => mentions(cond, name) || block(then) || els.as_deref().is_some_and(|els| mentions(els, name)),
        ExprKind::While { cond, body } => mentions(cond, name) || block(body),
        ExprKind::Loop { body } | ExprKind::Block(body) | ExprKind::Unsafe(body) => block(body),
        ExprKind::Match { scrutinee, arms } => mentions(scrutinee, name) || arms.iter().any(|arm| mentions(&arm.body, name)),
    }
}

/// True if reading the operand checks an index.
fn operand_can_trap(operand: &Operand) -> bool {
    match operand {
        Operand::Copy(place) | Operand::Move(place) => place.path.iter().any(|proj| matches!(proj, Proj::Index(_) | Proj::Range(..))),
        _ => false,
    }
}

fn end_of(span: Span) -> Span {
    Span::new(span.end.saturating_sub(1), span.end)
}

impl<'a> Builder<'a> {
    fn new(types: &'a Types, lines: &'a Lines, decl: &FnDecl) -> Builder<'a> {
        Builder {
            types,
            lines,
            ret: types.fns[&decl.name].ret.clone(),
            ret_mode: types.fns[&decl.name].ret_mode,
            bound: HashSet::new(),
            locals: Vec::new(),
            blocks: vec![(Vec::new(), None)],
            current: 0,
            scopes: vec![Scope::default()],
            loops: Vec::new(),
            locks: Vec::new(),
            diags: Vec::new(),
        }
    }

    fn build(mut self, decl: &FnDecl) -> (nir::Function, Vec<Diag>) {
        let sig = &self.types.fns[&decl.name];
        for ((param, ty), mode) in decl.params.iter().zip(&sig.params).zip(&sig.modes) {
            let local = match mode {
                Mode::Own => self.new_local(&param.name, ty.clone()),
                Mode::Shared | Mode::Mut => self.raw_local(&param.name, ty.clone(), true),
            };
            self.declare(&param.name, Some(local));
        }

        let end = end_of(decl.body.span);
        match self.block(&decl.body) {
            Some(value) if self.ret.has_value() && self.ret_mode == Mode::Own => self.return_value(end, value),
            _ if !self.ret.has_value() => {
                self.drop_scopes(0, end);
                self.terminate(end, Terminator::Return(None));
            }
            _ => self.terminate(end, Terminator::Unreachable),
        }

        let blocks = self
            .blocks
            .into_iter()
            .map(|(stmts, term)| {
                let (term, term_span) = term.unwrap_or((Terminator::Unreachable, end));
                nir::Block { stmts, term, term_span }
            })
            .collect();
        let function = nir::Function {
            name: decl.name.clone(),
            params: decl.params.len(),
            ret: self.ret,
            ret_mode: self.ret_mode,
            locals: self.locals,
            blocks: prune(blocks),
            cleanups: nir::Cleanups::default(),
        };
        (function, self.diags)
    }

    // ---- locals and scopes ----

    /// Creates a local that no scope drops.
    fn raw_local(&mut self, name: &str, ty: Ty, by_ref: bool) -> LocalId {
        self.locals.push(nir::Local { name: name.to_string(), ty, by_ref });
        self.locals.len() - 1
    }

    /// Creates a local owned by the given scope.
    fn local_in(&mut self, scope: usize, name: &str, ty: Ty) -> LocalId {
        let needs_drop = self.types.needs_drop(&ty);
        let local = self.raw_local(name, ty, false);
        if needs_drop {
            self.scopes[scope].owned.push(local);
        }
        local
    }

    fn new_local(&mut self, name: &str, ty: Ty) -> LocalId {
        self.local_in(self.scopes.len() - 1, name, ty)
    }

    fn temp(&mut self, ty: &Ty) -> Place {
        Place::local(self.new_local("", ty.clone()))
    }

    fn declare(&mut self, name: &str, local: Option<LocalId>) {
        let scope = self.scopes.last_mut().unwrap();
        // The name may have been a borrow before, in the same block.
        scope.aliases.remove(name);
        scope.borrows.remove(name);
        scope.names.insert(name.to_string(), local);
    }

    /// True for a call of a function that returns a borrow.
    fn borrow_call(&self, expr: &Expr) -> bool {
        match &expr.kind {
            ExprKind::FnCall { name, .. } => self.types.fns[name].ret_mode != Mode::Own,
            _ => false,
        }
    }

    /// What a place expression starts from, if that is a borrow which a
    /// value cannot be moved out of: a name that a `let` made by
    /// borrowing, or a call that returns a borrow.
    fn through_borrow(&self, expr: &Expr) -> Option<String> {
        let mut root = expr;
        while let ExprKind::Field(base, _) | ExprKind::Index(base, _) | ExprKind::Deref(base) | ExprKind::Slice { base, .. } = &root.kind {
            root = base;
        }
        if let (true, ExprKind::FnCall { name, .. }) = (self.borrow_call(root), &root.kind) {
            return Some(format!("what `{name}` returns"));
        }
        let ExprKind::Ident(name) = &root.kind else { return None };
        for scope in self.scopes.iter().rev() {
            if scope.borrows.contains(name) {
                return Some(format!("`{name}`"));
            }
            if scope.aliases.contains_key(name) || scope.names.contains_key(name) {
                return None;
            }
        }
        None
    }

    /// The place a variable name stands for.
    fn lookup(&self, name: &str) -> Option<Place> {
        for scope in self.scopes.iter().rev() {
            if let Some(place) = scope.aliases.get(name) {
                return Some(place.clone());
            }
            if let Some(local) = scope.names.get(name) {
                return local.map(Place::local);
            }
        }
        None
    }

    /// Reports a write to, a borrow of, or a move of a place that is
    /// locked: an enum that a pattern of an enclosing `match` arm refers
    /// into, whose variant such a change could replace while its payload
    /// is still in use, or what contains a place that a `let` gave a
    /// name to. `verb` is "assign to", "mutably borrow", "borrow" or
    /// "move". A borrow that a call returned is not checked here but in
    /// `borrow.rs`.
    fn check_lock(&mut self, place: &Place, verb: &str, span: Span) -> bool {
        // Two elements or parts of one list may be the same memory.
        let part = |proj: &Proj| matches!(proj, Proj::Index(_) | Proj::Range(..));
        let same = |x: &Proj, y: &Proj| x == y || (part(x) && part(y));
        let reads = verb == "borrow";
        let lock = self.locks.iter().find(|lock| {
            if lock.kind == LockKind::Mark {
                return false;
            }
            let held = &lock.place;
            if held.local != place.local {
                return false;
            }
            // A change inside a `Shared` value may first give its owner
            // a copy of the whole value, so it reaches every address
            // into that value, whichever part it is of. A name that a
            // `let` made is a place that is worked out again at each
            // use, so it follows the owner.
            if !reads && matches!(lock.holder, Holder::Pattern) {
                let shared = place.path.iter().zip(&held.path).position(|(x, y)| *x == Proj::Deref && *y == Proj::Deref);
                if let Some(at) = shared {
                    if place.path[..at].iter().zip(&held.path).all(|(x, y)| same(x, y)) {
                        return true;
                    }
                }
            }
            let contains = || place.path.iter().zip(&held.path).all(|(x, y)| same(x, y));
            match lock.kind {
                LockKind::Inside => !reads && place.path.len() < held.path.len() && contains(),
                LockKind::Whole => !reads && place.path.len() <= held.path.len() && contains(),
                LockKind::Mark => false,
            }
        });
        let Some(lock) = lock else { return true };
        let why = match &lock.holder {
            Holder::Let(name) => format!("`{name}` borrows a value inside it and is used later"),
            Holder::Pattern => "a pattern of this `match` arm refers to a value inside it".to_string(),
            Holder::Call => unreachable!("a mark forbids nothing"),
            Holder::Loop => "a `for` loop is walking it, or a list inside it".to_string(),
        };
        let name = self.locals[place.local].name.clone();
        let what = if name.is_empty() { "this value".to_string() } else { format!("`{name}`") };
        self.error(span, format!("cannot {verb} {what} here, because {why}"));
        false
    }

    /// Ends the borrows that calls returned while a value was worked
    /// out, back to `mark`. The value is read first if it comes from a
    /// place, so that it no longer depends on them.
    fn settle(&mut self, mark: usize, operand: Operand, ty: &Ty, span: Span) -> Operand {
        if self.locks.len() <= mark {
            return operand;
        }
        let operand = match operand {
            Operand::Copy(_) => self.materialize(span, operand, ty),
            other => other,
        };
        self.locks.truncate(mark);
        operand
    }

    /// Emits drops for every scope from `from` outwards-in, without closing them.
    fn drop_scopes(&mut self, from: usize, span: Span) {
        let locals: Vec<LocalId> =
            self.scopes[from..].iter().rev().flat_map(|scope| scope.owned.iter().rev().copied()).collect();
        for local in locals {
            self.push(span, StmtKind::Drop(Place::local(local)));
        }
    }

    /// Closes the innermost scope. A value that refers to something the
    /// scope owns is first moved to a temporary of the enclosing scope.
    /// `value_span` is where the value is written, and `span` where the
    /// scope ends.
    fn close_scope(&mut self, value: Option<Operand>, ty: &Ty, value_span: Span, span: Span) -> Option<Operand> {
        // A value that the context discards stays with the scope, which drops it.
        let value = if ty.has_value() { value } else { None };
        // An element of a list is read here and not by what uses the value,
        // so that a wrong index is reported on the line it is written on.
        let value = match value {
            Some(operand @ Operand::Copy(_)) if operand_can_trap(&operand) => Some(self.materialize(value_span, operand, ty)),
            other => other,
        };
        let refers_inside = match &value {
            Some(Operand::Move(_)) => true,
            Some(Operand::Copy(place)) => {
                // A borrow that a call returned may refer to a value of this scope.
                let root = &self.locals[place.local];
                (self.types.needs_drop(&root.ty) && !root.by_ref) || self.bound.contains(&place.local)
            }
            _ => false,
        };
        let value = match value {
            Some(operand) if refers_inside => {
                let outer = self.local_in(self.scopes.len() - 2, "", ty.clone());
                self.assign(value_span, Place::local(outer), Rvalue::Use(operand));
                Some(self.read(Place::local(outer), ty))
            }
            other => other,
        };
        self.drop_scopes(self.scopes.len() - 1, span);
        self.scopes.pop();
        value
    }

    // ---- blocks and statements ----

    fn error(&mut self, span: Span, msg: impl Into<String>) {
        self.diags.push(Diag { msg: msg.into(), span });
    }

    fn new_block(&mut self) -> BlockId {
        self.blocks.push((Vec::new(), None));
        self.blocks.len() - 1
    }

    fn push(&mut self, span: Span, kind: StmtKind) {
        // A line in an imported module also carries the index of its file.
        let (file, line) = self.lines.file_and_line(span.start);
        let line = file * nir::LINES_PER_FILE + line;
        self.blocks[self.current].0.push(nir::Stmt { kind, line, span });
    }

    fn assign(&mut self, span: Span, place: Place, rvalue: Rvalue) {
        self.push(span, StmtKind::Assign(place, rvalue));
    }

    /// Ends the current block. Code lowered afterwards goes into a fresh
    /// block that nothing jumps to; it is removed by `prune`.
    fn terminate(&mut self, span: Span, term: Terminator) {
        self.blocks[self.current].1 = Some((term, span));
        self.current = self.new_block();
    }

    fn goto(&mut self, span: Span, target: BlockId) {
        self.terminate(span, Terminator::Goto(target));
    }

    fn return_value(&mut self, span: Span, value: Operand) {
        // Take the value out before the locals it may come from are dropped.
        let ret = self.ret.clone();
        let slot = Place::local(self.raw_local("", ret.clone(), false));
        self.assign(span, slot.clone(), Rvalue::Use(value));
        self.drop_scopes(0, span);
        let value = self.read(slot, &ret);
        self.terminate(span, Terminator::Return(Some(value)));
    }

    // ---- values ----

    /// Reads a compiler temporary: a move if the type owns memory.
    fn read(&self, place: Place, ty: &Ty) -> Operand {
        if self.types.needs_drop(ty) {
            Operand::Move(place)
        } else {
            Operand::Copy(place)
        }
    }

    /// The struct with a `Drop` that the place is a part of, if there
    /// is one: its `drop` is given the whole value when its owner ends,
    /// so no part of it can be moved out before.
    fn inside_destructor(&self, place: &Place) -> Option<String> {
        let mut ty = self.locals[place.local].ty.clone();
        for proj in &place.path {
            ty = match (proj, &ty) {
                (Proj::Field(index), Ty::Struct(name)) => {
                    if self.types.has_destructor(name) {
                        return Some(name.clone());
                    }
                    self.types.structs[name].fields[*index].1.clone()
                }
                (Proj::Payload { variant, index }, Ty::Enum(name)) => self.types.enums[name].variants[*variant].1[*index].clone(),
                (Proj::Index(_), Ty::List(element) | Ty::Arena(element)) | (Proj::Deref, Ty::Shared(element)) => (**element).clone(),
                _ => return None,
            };
        }
        None
    }

    /// Reads a place written by the user. A value that owns memory is
    /// moved out, which is only allowed if the function owns it.
    fn value_of(&mut self, place: Place, ty: &Ty, span: Span) -> Option<Operand> {
        if !self.types.needs_drop(ty) {
            return Some(Operand::Copy(place));
        }
        let root = &self.locals[place.local];
        if place.path.contains(&Proj::Deref) {
            self.error(span, "cannot move a value out of a `Shared` value, because it may have other owners; pass it with `&`, or `clone` it");
            return None;
        }
        if place.path.iter().any(|proj| matches!(proj, Proj::Index(_))) {
            self.error(span, "cannot move a value out of a list or an arena; take it out with `list_pop`, `list_remove` or `arena_remove`, or pass it with `&`");
            return None;
        }
        if root.by_ref {
            let what = if root.name.is_empty() { "this value".to_string() } else { format!("`{}`", root.name) };
            let message = format!("cannot move out of {what} because it is borrowed; pass it on with `&`, or copy the data you need");
            self.error(span, message);
            return None;
        }
        if let Some(name) = self.inside_destructor(&place) {
            let message = format!("cannot move a part out of a `{name}`: it has a `Drop`, which is given the whole value when its owner ends; pass the part with `&`, `clone` it, or take it with `exchange` and leave another value");
            self.error(span, message);
            return None;
        }
        if !self.check_lock(&place, "move", span) {
            return None;
        }
        Some(Operand::Move(place))
    }

    /// Stores a value in a temporary so that later code cannot change it.
    fn materialize(&mut self, span: Span, operand: Operand, ty: &Ty) -> Operand {
        let temp = self.temp(ty);
        self.assign(span, temp.clone(), Rvalue::Use(operand));
        self.read(temp, ty)
    }

    /// Lowers by-value operands left to right. A variable read is stored in
    /// a temporary first if a later operand could modify the variable.
    fn operands(&mut self, exprs: &[&Expr]) -> Option<Vec<Operand>> {
        let mut out = Vec::new();
        for (i, expr) in exprs.iter().enumerate() {
            out.push(self.operand_before(expr, &exprs[i + 1..])?);
        }
        Some(out)
    }

    fn operand_before(&mut self, expr: &Expr, later: &[&Expr]) -> Option<Operand> {
        let mark = self.locks.len();
        let operand = self.expr(expr)?;
        let operand = self.settle(mark, operand, &expr.ty, expr.span);
        let reads_place = matches!(operand, Operand::Copy(_) | Operand::Move(_));
        if reads_place && later.iter().any(|other| !is_simple(other)) {
            return Some(self.materialize(expr.span, operand, &expr.ty));
        }
        Some(operand)
    }

    /// Before a place inside a `Shared` value is written to, the owner is
    /// made the only one, so that no other owner sees the change.
    fn make_unique(&mut self, span: Span, place: &Place) {
        let mut ty = self.locals[place.local].ty.clone();
        for (index, proj) in place.path.iter().enumerate() {
            let next = match (proj, &ty) {
                (Proj::Field(field), Ty::Struct(name)) => self.types.structs[name].fields[*field].1.clone(),
                (Proj::Payload { variant, index }, Ty::Enum(name)) => self.types.enums[name].variants[*variant].1[*index].clone(),
                (Proj::Index(_), Ty::List(element) | Ty::Arena(element)) => (**element).clone(),
                (Proj::Deref, Ty::Shared(value)) => {
                    let owner = Place { local: place.local, path: place.path[..index].to_vec() };
                    self.push(span, StmtKind::Call(format!("shared_unique<{value}>"), vec![Operand::Borrow(owner, true)]));
                    (**value).clone()
                }
                _ => return,
            };
            ty = next;
        }
    }

    /// Lowers call arguments: values for by-value parameters, addresses for
    /// `&` and `&mut` parameters.
    fn call_args(&mut self, args: &[Expr]) -> Option<Vec<Operand>> {
        let all: Vec<&Expr> = args.iter().collect();
        let borrows_mutably = args.iter().any(|arg| matches!(arg.kind, ExprKind::Borrow { mutable: true, .. }));
        let mut out = Vec::new();
        for (i, arg) in args.iter().enumerate() {
            let operand = match &arg.kind {
                ExprKind::Borrow { mutable, expr } => {
                    let place = self.place(expr)?;
                    let verb = if *mutable { "mutably borrow" } else { "borrow" };
                    if !self.check_lock(&place, verb, arg.span) {
                        return None;
                    }
                    Operand::Borrow(place, *mutable)
                }
                _ => {
                    let operand = self.operand_before(arg, &all[i + 1..])?;
                    // A copied value is read before the call, so it may
                    // come from a place that another argument borrows.
                    match operand {
                        Operand::Copy(_) if borrows_mutably => self.materialize(arg.span, operand, &arg.ty),
                        other => other,
                    }
                }
            };
            out.push(operand);
        }
        // A later argument may be a borrow that a call returned, made
        // from what an earlier argument borrows or moves. The function
        // would then get the same value twice, so the earlier arguments
        // are checked again now that every borrow has been made.
        for (operand, arg) in out.iter().zip(args) {
            let allowed = match operand {
                Operand::Borrow(place, true) => self.check_lock(place, "mutably borrow", arg.span),
                Operand::Borrow(place, false) => self.check_lock(place, "borrow", arg.span),
                Operand::Move(place) => self.check_lock(place, "move", arg.span),
                _ => true,
            };
            if !allowed {
                return None;
            }
        }
        // What a `&mut` argument reaches inside a `Shared` value gets one
        // owner only now: a later argument may have made another owner,
        // which must not see what the function writes.
        for (operand, arg) in out.iter().zip(args) {
            if let Operand::Borrow(place, true) = operand {
                let place = place.clone();
                self.make_unique(arg.span, &place);
            }
        }
        // Two elements of one list may be borrowed together if one of them
        // is `&mut`, as long as they are different elements. Their indexes
        // are only known when the program runs, so they are compared then.
        let span = args.first().map_or(Span::default(), |arg| arg.span);
        for i in 0..out.len() {
            for j in i + 1..out.len() {
                let (Operand::Borrow(a, a_mut), Operand::Borrow(b, b_mut)) = (&out[i], &out[j]) else { continue };
                if !(*a_mut || *b_mut) || a.local != b.local {
                    continue;
                }
                // Parts that differ after the element, such as two of
                // its fields, are apart whatever the indexes are.
                let part = |proj: &Proj| matches!(proj, Proj::Index(_) | Proj::Range(..));
                if a.path.iter().zip(&b.path).any(|(x, y)| x != y && !(part(x) && part(y))) {
                    continue;
                }
                let differ = a.path.iter().zip(&b.path).find(|(x, y)| x != y);
                if let Some((Proj::Index(first), Proj::Index(second))) = differ {
                    let indexes = vec![Operand::Copy(Place::local(*first)), Operand::Copy(Place::local(*second))];
                    self.push(span, StmtKind::Call(DISTINCT.to_string(), indexes));
                }
            }
        }
        Some(out)
    }

    /// Storage location of an expression. A variable or field is used in
    /// place; any other value is first stored in a temporary.
    fn place(&mut self, expr: &Expr) -> Option<Place> {
        match &expr.kind {
            ExprKind::Ident(name) => self.lookup(name),
            ExprKind::Field(base, field) => {
                let mut place = self.place(base)?;
                let Ty::Struct(name) = &base.ty else { return None };
                let index = self.types.structs[name].fields.iter().position(|(declared, _)| declared == field)?;
                place.path.push(Proj::Field(index));
                Some(place)
            }
            ExprKind::Deref(base) => {
                let mut place = self.place(base)?;
                place.path.push(Proj::Deref);
                Some(place)
            }
            ExprKind::FnCall { name, args } if self.borrow_call(expr) => self.bind_call(name, args, &expr.ty, expr.span),
            ExprKind::Slice { base, start, end } => {
                let mut place = self.place(base)?;
                // The indexes are fixed here; they are checked when the place is used.
                let fixed = |builder: &mut Self, bound: &Expr| {
                    let mark = builder.locks.len();
                    let value = builder.expr(bound)?;
                    let value = builder.settle(mark, value, &Ty::I32, bound.span);
                    let slot = builder.raw_local("", Ty::I32, false);
                    builder.assign(bound.span, Place::local(slot), Rvalue::Use(value));
                    Some(slot)
                };
                let first = match start {
                    Some(start) => fixed(self, start)?,
                    None => {
                        let slot = self.raw_local("", Ty::I32, false);
                        self.assign(expr.span, Place::local(slot), Rvalue::Use(Operand::Int(0, Ty::I32)));
                        slot
                    }
                };
                let last = match end {
                    Some(end) => Some(fixed(self, end)?),
                    None => None,
                };
                place.path.push(Proj::Range(first, last));
                Some(place)
            }
            ExprKind::Index(base, index) => {
                let mut place = self.place(base)?;
                // The index is fixed here; the bounds check happens when the place is used.
                let mark = self.locks.len();
                let value = self.expr(index)?;
                let value = self.settle(mark, value, &index.ty, index.span);
                let slot = self.raw_local("", index.ty.clone(), false);
                self.assign(index.span, Place::local(slot), Rvalue::Use(value));
                place.path.push(Proj::Index(slot));
                Some(place)
            }
            _ => {
                let operand = self.expr(expr)?;
                match self.materialize(expr.span, operand, &expr.ty) {
                    Operand::Copy(place) | Operand::Move(place) => Some(place),
                    _ => unreachable!(),
                }
            }
        }
    }

    /// Calls a function that returns a borrow. The result is a local
    /// that holds the borrow: the places rooted at it are what the
    /// borrow refers to. Nothing may break the borrow while the local
    /// is in use, which `borrow.rs` checks on the IR.
    fn bind_call(&mut self, name: &str, args: &[Expr], ty: &Ty, span: Span) -> Option<Place> {
        let operands = self.call_args(args)?;
        let local = self.raw_local("", ty.clone(), true);
        self.assign(span, Place::local(local), Rvalue::Call(name.to_string(), operands));
        self.locks.push(Lock { place: Place::local(local), kind: LockKind::Mark, holder: Holder::Call });
        self.bound.insert(local);
        Some(Place::local(local))
    }

    /// Returns a borrow: `place` is what the function gives back.
    /// True for a call of a function that returns `Option<&T>`.
    fn optional_call(&self, expr: &Expr) -> bool {
        match &expr.kind {
            ExprKind::FnCall { name, .. } => self.types.fns[name].ret_optional,
            _ => false,
        }
    }

    /// Calls a function that returns `Option<&T>`. The result is the
    /// local that holds the borrow, if there is one, and the number of
    /// the variant of `Option` that the call returned.
    fn bind_optional(&mut self, call: &Expr) -> Option<(Place, Operand)> {
        let ExprKind::FnCall { name, args } = &call.kind else { unreachable!("an optional borrow comes from a call") };
        let ty = self.types.fns[name].ret.clone();
        let place = self.bind_call(name, args, &ty, call.span)?;
        let tag = self.temp(&Ty::I32);
        self.assign(call.span, tag.clone(), Rvalue::Present(place.local));
        Some((place, Operand::Copy(tag)))
    }

    fn return_borrow(&mut self, inner: &Expr, mutable: bool, span: Span) {
        let place = if self.optional_call(inner) {
            // What another function found, or did not find, is passed on.
            let Some((place, tag)) = self.bind_optional(inner) else { return };
            let (some, none) = (self.new_block(), self.new_block());
            self.terminate(span, Terminator::Switch { value: tag, cases: vec![(0, some)], default: none });
            self.current = none;
            self.drop_scopes(0, span);
            self.terminate(span, Terminator::Return(None));
            self.current = some;
            place
        } else {
            let Some(place) = self.place(inner) else { return };
            place
        };
        // That the place belongs to the caller is checked on the IR, in
        // `borrow.rs`.
        let verb = if mutable { "mutably borrow" } else { "borrow" };
        if !self.check_lock(&place, verb, span) {
            return;
        }
        if mutable {
            self.make_unique(span, &place);
        }
        self.drop_scopes(0, span);
        self.terminate(span, Terminator::Return(Some(Operand::Borrow(place, mutable))));
    }

    fn block(&mut self, block: &Block) -> Option<Operand> {
        self.scopes.push(Scope::default());
        let locks = self.locks.len();
        // The locks of the borrows of this block, each with the index
        // of the last statement that uses the name.
        let mut held: Vec<(Lock, usize)> = Vec::new();
        for (index, stmt) in block.stmts.iter().enumerate() {
            held.retain(|(_, last)| *last >= index);
            self.locks.truncate(locks);
            self.locks.extend(held.iter().map(|(lock, _)| lock.clone()));
            match stmt {
                Stmt::Let { name, init: Expr { kind: ExprKind::Borrow { mutable, expr: inner }, span, .. }, .. } => {
                    // The name is another name for the place. What
                    // contains the place keeps its shape while the name
                    // can be used, so the place stays where it is.
                    let Some(place) = self.place(inner) else {
                        self.declare(name, None);
                        continue;
                    };
                    if *mutable {
                        self.check_lock(&place, "mutably borrow", *span);
                    }
                    // The local that holds a borrow a call returned is
                    // known by the name it is given.
                    if place.path.is_empty() && self.bound.contains(&place.local) && self.locals[place.local].name.is_empty() {
                        self.locals[place.local].name = name.clone();
                    }
                    // The borrow is in use up to the last statement that
                    // names it, or up to a `let` that declares the name again.
                    let mut last = None;
                    let mut hidden = false;
                    for (later, stmt) in block.stmts.iter().enumerate().skip(index + 1) {
                        let (expr, again) = match stmt {
                            Stmt::Let { name: declared, init, .. } => (init, declared == name),
                            Stmt::Expr(expr) => (expr, false),
                        };
                        if mentions(expr, name) {
                            last = Some(later);
                        }
                        if again {
                            hidden = true;
                            break;
                        }
                    }
                    if !hidden && block.tail.as_deref().is_some_and(|tail| mentions(tail, name)) {
                        last = Some(block.stmts.len());
                    }
                    if let Some(last) = last {
                        // The list of a `for` loop keeps its own shape
                        // too, for as long as the loop runs.
                        let (kind, holder) = match name.starts_with("$list") {
                            true => (LockKind::Whole, Holder::Loop),
                            false => (LockKind::Inside, Holder::Let(name.clone())),
                        };
                        held.push((Lock { place: place.clone(), kind, holder }, last));
                    }
                    let scope = self.scopes.last_mut().unwrap();
                    scope.names.remove(name);
                    scope.aliases.insert(name.clone(), place);
                    scope.borrows.insert(name.clone());
                }
                Stmt::Let { name, init, var_ty, span, .. } => {
                    let value = self.expr(init);
                    let local = if var_ty.has_value() {
                        let local = self.new_local(name, var_ty.clone());
                        if let Some(value) = value {
                            self.assign(*span, Place::local(local), Rvalue::Use(value));
                        }
                        Some(local)
                    } else {
                        None
                    };
                    self.declare(name, local);
                }
                Stmt::Expr(expr) => {
                    self.expr(expr);
                }
            }
        }
        self.locks.truncate(locks);
        // The value that ends the block comes after every statement.
        let last = block.stmts.len();
        self.locks.extend(held.into_iter().filter(|(_, until)| *until >= last).map(|(lock, _)| lock));
        let end = end_of(block.span);
        let (value, ty, value_span) = match &block.tail {
            Some(tail) => (self.expr(tail), tail.ty.clone(), tail.span),
            None => (None, Ty::Unit, end),
        };
        self.locks.truncate(locks);
        self.close_scope(value, &ty, value_span, end)
    }

    /// Lowers an expression. Returns `None` when the expression has no
    /// value: its type is `()`, or control never continues past it.
    fn expr(&mut self, expr: &Expr) -> Option<Operand> {
        let ty = &expr.ty;
        let span = expr.span;
        let types = self.types;
        match &expr.kind {
            ExprKind::Int(value) | ExprKind::Bits(value) => Some(Operand::Int(*value, ty.clone())),
            ExprKind::Float(value) => Some(Operand::Float(*value)),
            ExprKind::Bool(value) => Some(Operand::Bool(*value)),
            ExprKind::Str(text) => Some(Operand::Str(text.clone())),
            ExprKind::Ident(_) | ExprKind::Field(..) | ExprKind::Index(..) | ExprKind::Deref(_) => {
                if !ty.has_value() {
                    return None;
                }
                if types.needs_drop(ty) {
                    if let Some(name) = self.through_borrow(expr) {
                        let message = format!("cannot move out of {name} because it is a borrow; pass it on with `&`, or `clone` the value");
                        self.error(span, message);
                        return None;
                    }
                }
                let place = self.place(expr)?;
                self.value_of(place, ty, span)
            }
            ExprKind::Slice { .. } => unreachable!("the checker lets a part of a string only be borrowed"),
            ExprKind::FnRef(name) => Some(Operand::Fn(name.clone())),
            ExprKind::CallValue { callee, args } => {
                // The value is read before the arguments are worked out.
                // A function with its state is borrowed for the call.
                let target = if matches!(callee.ty, Ty::Bound(_)) {
                    let place = self.place(callee)?;
                    if !self.check_lock(&place, "borrow", callee.span) {
                        return None;
                    }
                    Operand::Borrow(place, false)
                } else {
                    match self.expr(callee)? {
                        target @ Operand::Fn(_) => target,
                        other => self.materialize(callee.span, other, &callee.ty),
                    }
                };
                let mut operands = vec![target];
                operands.extend(self.call_args(args)?);
                let name = value_call(&callee.ty);
                if ty.has_value() {
                    let temp = self.temp(ty);
                    self.assign(span, temp.clone(), Rvalue::Call(name, operands));
                    Some(self.read(temp, ty))
                } else {
                    self.push(span, StmtKind::Call(name, operands));
                    None
                }
            }
            ExprKind::Unary(op, operand) => {
                let value = self.expr(operand)?;
                let temp = self.temp(ty);
                self.assign(span, temp.clone(), Rvalue::Unary(*op, value));
                Some(Operand::Copy(temp))
            }
            ExprKind::Binary(op, lhs, rhs) => {
                if matches!(op, BinOp::And | BinOp::Or) {
                    // Short circuit: evaluate the right side only when needed.
                    // Each side is read into the result, which ends the
                    // borrows that calls returned while it was worked out.
                    let result = self.temp(&Ty::Bool);
                    let mark = self.locks.len();
                    let left = self.expr(lhs)?;
                    self.assign(span, result.clone(), Rvalue::Use(left));
                    self.locks.truncate(mark);
                    let (more, end) = (self.new_block(), self.new_block());
                    let (then, els) = if *op == BinOp::And { (more, end) } else { (end, more) };
                    self.terminate(span, Terminator::Branch { cond: Operand::Copy(result.clone()), then, els });
                    self.current = more;
                    if let Some(right) = self.expr(rhs) {
                        self.assign(span, result.clone(), Rvalue::Use(right));
                    }
                    self.locks.truncate(mark);
                    self.goto(span, end);
                    self.current = end;
                    return Some(Operand::Copy(result));
                }
                let mut operands = self.operands(&[lhs, rhs])?;
                let right = operands.pop().unwrap();
                let left = operands.pop().unwrap();
                let temp = self.temp(ty);
                self.assign(span, temp.clone(), Rvalue::Binary(*op, left, right));
                Some(Operand::Copy(temp))
            }
            ExprKind::Cast(operand, _) => {
                let value = self.expr(operand)?;
                if operand.ty == *ty {
                    return Some(value);
                }
                let temp = self.temp(ty);
                self.assign(span, temp.clone(), Rvalue::Cast(value, ty.clone()));
                Some(Operand::Copy(temp))
            }
            ExprKind::FnCall { name, args } if name.starts_with("ok_or<") => {
                // Some(value) becomes Ok(value); None becomes Err(error).
                let sig = &types.fns[name];
                let (option_ty, error_ty) = (sig.params[0].clone(), sig.params[1].clone());
                let (Ty::Enum(option), Ty::Enum(result_name)) = (&option_ty, ty) else {
                    unreachable!("`ok_or` takes an Option and returns a Result")
                };
                let value_ty = types.enums[option].variants[0].1[0].clone();
                let mut operands = self.call_args(args)?;
                let error = operands.pop().unwrap();
                let option = operands.pop().unwrap();
                let subject = self.temp(&option_ty);
                self.assign(span, subject.clone(), Rvalue::Use(option));
                let held = self.temp(&error_ty);
                self.assign(span, held.clone(), Rvalue::Use(error));
                let tag = self.temp(&Ty::I32);
                self.assign(span, tag.clone(), Rvalue::Tag(subject.clone()));
                let result = self.temp(ty);
                let (some, none, end) = (self.new_block(), self.new_block(), self.new_block());
                self.terminate(span, Terminator::Switch { value: Operand::Copy(tag), cases: vec![(0, some)], default: none });

                self.current = some;
                let value = self.take_payload(&subject, 0, &value_ty, span);
                self.assign(span, result.clone(), Rvalue::Enum { name: result_name.clone(), variant: 0, args: vec![value] });
                self.goto(span, end);

                self.current = none;
                let error = self.read(held, &error_ty);
                self.assign(span, result.clone(), Rvalue::Enum { name: result_name.clone(), variant: 1, args: vec![error] });
                self.goto(span, end);

                self.current = end;
                Some(self.read(result, ty))
            }
            ExprKind::FnCall { name, args } if name.starts_with("list_try_pop<") => {
                // None for an empty list; otherwise Some(list_pop(list)).
                let Ty::Enum(option) = ty else { unreachable!("`list_try_pop` returns an Option") };
                let element_ty = types.enums[option].variants[0].1[0].clone();
                let Some(Operand::Borrow(list, _)) = self.call_args(args)?.pop() else {
                    unreachable!("the list is borrowed")
                };
                let length = self.temp(&Ty::I32);
                let borrowed = vec![Operand::Borrow(list.clone(), false)];
                self.assign(span, length.clone(), Rvalue::Call(format!("list_len<{element_ty}>"), borrowed));
                let empty = self.temp(&Ty::Bool);
                let is_zero = Rvalue::Binary(BinOp::Eq, Operand::Copy(length), Operand::Int(0, Ty::I32));
                self.assign(span, empty.clone(), is_zero);
                let result = self.temp(ty);
                let (none, some, end) = (self.new_block(), self.new_block(), self.new_block());
                self.terminate(span, Terminator::Branch { cond: Operand::Copy(empty), then: none, els: some });

                self.current = none;
                self.assign(span, result.clone(), Rvalue::Enum { name: option.clone(), variant: 1, args: Vec::new() });
                self.goto(span, end);

                self.current = some;
                let element = self.temp(&element_ty);
                let borrowed = vec![Operand::Borrow(list, true)];
                self.assign(span, element.clone(), Rvalue::Call(format!("list_pop<{element_ty}>"), borrowed));
                let element = self.read(element, &element_ty);
                self.assign(span, result.clone(), Rvalue::Enum { name: option.clone(), variant: 0, args: vec![element] });
                self.goto(span, end);

                self.current = end;
                Some(self.read(result, ty))
            }
            ExprKind::FnCall { .. } if self.borrow_call(expr) => {
                // The value that the returned borrow refers to is read.
                if let (true, Some(what)) = (types.needs_drop(ty), self.through_borrow(expr)) {
                    let message = format!("cannot move out of {what} because it is a borrow; pass it on with `&`, or `clone` the value");
                    self.error(span, message);
                    return None;
                }
                let place = self.place(expr)?;
                self.value_of(place, ty, span)
            }
            ExprKind::FnCall { name, args } => {
                let mut args = self.call_args(args)?;
                let stored = if name.starts_with("shared_new<") || name.starts_with("bind<") { 0 } else { 1 };
                let keeps = name.starts_with("list_push<") || name.starts_with("arena_add<") || name.starts_with("shared_new<") || name.starts_with("bind<");
                if keeps
                    && !matches!(args[stored], Operand::Copy(_) | Operand::Move(_))
                {
                    // The runtime copies the new element from memory.
                    let ty = types.fns[name].params[stored].clone();
                    args[stored] = self.materialize(span, args[stored].clone(), &ty);
                }
                if types.fns[name].ret.has_value() {
                    let temp = self.temp(ty);
                    self.assign(span, temp.clone(), Rvalue::Call(name.clone(), args));
                    Some(self.read(temp, ty))
                } else {
                    self.push(span, StmtKind::Call(name.clone(), args));
                    None
                }
            }
            ExprKind::Print(arg) => {
                let value = match &arg.kind {
                    ExprKind::Borrow { expr, .. } if arg.ty != Ty::String => {
                        // Any value but a String is turned into text first.
                        let borrowed = vec![Operand::Borrow(self.place(expr)?, false)];
                        let text = self.temp(&Ty::String);
                        self.assign(span, text.clone(), Rvalue::Call(format!("to_string<{}>", arg.ty), borrowed));
                        Operand::Borrow(text, false)
                    }
                    ExprKind::Borrow { expr, .. } => Operand::Borrow(self.place(expr)?, false),
                    _ => self.expr(arg)?,
                };
                self.push(span, StmtKind::Print(value));
                None
            }
            ExprKind::EnumCtor { enum_name, variant, args } => {
                let args = self.operands(&args.iter().collect::<Vec<_>>())?;
                let temp = self.temp(ty);
                self.assign(span, temp.clone(), Rvalue::Enum { name: enum_name.clone(), variant: *variant, args });
                Some(self.read(temp, ty))
            }
            ExprKind::StructLit { name, fields } => {
                // Evaluate in source order, then arrange in declaration order.
                let values = self.operands(&fields.iter().map(|(_, value, _)| value).collect::<Vec<_>>())?;
                let ordered = types.structs[name]
                    .fields
                    .iter()
                    .map(|(declared, _)| {
                        let index = fields.iter().position(|(field, _, _)| field == declared).unwrap();
                        values[index].clone()
                    })
                    .collect();
                let temp = self.temp(ty);
                self.assign(span, temp.clone(), Rvalue::Struct(name.clone(), ordered));
                Some(self.read(temp, ty))
            }
            ExprKind::If { cond, then, els } => {
                let mark = self.locks.len();
                let value = self.expr(cond)?;
                let cond = self.settle(mark, value, &Ty::Bool, cond.span);
                let result = if ty.has_value() { Some(self.temp(ty)) } else { None };
                let (then_block, end) = (self.new_block(), self.new_block());
                let else_block = if els.is_some() { self.new_block() } else { end };
                self.terminate(span, Terminator::Branch { cond, then: then_block, els: else_block });

                self.current = then_block;
                let value = self.block(then);
                self.finish_branch(span, &result, value, end);
                if let Some(els) = els {
                    self.current = else_block;
                    let value = self.expr(els);
                    self.finish_branch(span, &result, value, end);
                }
                self.current = end;
                result.map(|place| self.read(place, ty))
            }
            ExprKind::While { cond, body } => {
                let (head, body_block, end) = (self.new_block(), self.new_block(), self.new_block());
                self.goto(span, head);
                self.current = head;
                // Temporaries made by the condition are dropped every iteration.
                self.scopes.push(Scope::default());
                let mark = self.locks.len();
                let value = self.expr(cond).map(|value| self.materialize(cond.span, value, &Ty::Bool));
                self.locks.truncate(mark);
                self.close_scope(None, &Ty::Unit, cond.span, cond.span);
                if let Some(value) = value {
                    self.terminate(cond.span, Terminator::Branch { cond: value, then: body_block, els: end });
                }
                self.current = body_block;
                self.loops.push((head, end, self.scopes.len()));
                self.block(body);
                self.loops.pop();
                self.goto(span, head);
                self.current = end;
                None
            }
            ExprKind::Loop { body } => {
                let (head, end) = (self.new_block(), self.new_block());
                self.goto(span, head);
                self.current = head;
                self.loops.push((head, end, self.scopes.len()));
                self.block(body);
                self.loops.pop();
                self.goto(span, head);
                self.current = end;
                None
            }
            ExprKind::Break | ExprKind::Continue => {
                let (head, end, depth) = *self.loops.last().unwrap();
                self.drop_scopes(depth, span);
                self.goto(span, if matches!(expr.kind, ExprKind::Break) { end } else { head });
                None
            }
            ExprKind::Return(Some(value)) if matches!(value.kind, ExprKind::Borrow { .. }) => {
                let ExprKind::Borrow { mutable, expr: inner } = &value.kind else { unreachable!() };
                self.return_borrow(inner, *mutable, span);
                None
            }
            ExprKind::Return(None) if self.ret_mode != Mode::Own => {
                // `Option.None`: no borrow is returned.
                self.drop_scopes(0, span);
                self.terminate(span, Terminator::Return(None));
                None
            }
            ExprKind::Return(value) => {
                let value = match value {
                    Some(value) => self.expr(value),
                    None => None,
                };
                if self.ret.has_value() {
                    self.return_value(span, value?);
                } else {
                    self.drop_scopes(0, span);
                    self.terminate(span, Terminator::Return(None));
                }
                None
            }
            ExprKind::Block(block) | ExprKind::Unsafe(block) => self.block(block),
            ExprKind::Assign { op, target, value } => {
                let mark = self.locks.len();
                let operand = self.expr(value)?;
                let value = self.settle(mark, operand, &value.ty, value.span);
                let place = self.place(target)?;
                if !self.check_lock(&place, "assign to", span) {
                    return None;
                }
                // The place may be a borrow that a call made from the
                // value that is assigned.
                if let Operand::Move(source) = &value {
                    if !self.check_lock(&source.clone(), "move", span) {
                        return None;
                    }
                }
                self.make_unique(span, &place);
                if types.needs_drop(&target.ty) {
                    // Take the new value first, then destroy the old one.
                    let value = self.materialize(span, value, &target.ty);
                    self.push(span, StmtKind::Drop(place.clone()));
                    self.assign(span, place, Rvalue::Use(value));
                    return None;
                }
                let rvalue = match op {
                    None => Rvalue::Use(value),
                    Some(op) => Rvalue::Binary(*op, Operand::Copy(place.clone()), value),
                };
                self.assign(span, place, rvalue);
                None
            }
            ExprKind::Match { scrutinee, arms } => self.match_expr(scrutinee, arms, ty, span),
            ExprKind::Try(inner) => {
                // Variant 0 is `Some` or `Ok`; variant 1 is `None` or `Err`.
                let value = self.expr(inner)?;
                let subject = self.temp(&inner.ty);
                self.assign(span, subject.clone(), Rvalue::Use(value));
                let tag = self.temp(&Ty::I32);
                self.assign(span, tag.clone(), Rvalue::Tag(subject.clone()));
                let (good, bad) = (self.new_block(), self.new_block());
                self.terminate(span, Terminator::Switch { value: Operand::Copy(tag), cases: vec![(0, good)], default: bad });

                // Leave the function, passing an `Err` value on.
                self.current = bad;
                let (Ty::Enum(source), Ty::Enum(target)) = (&inner.ty, self.ret.clone()) else {
                    unreachable!("checked: `?` is used on an Option or Result in a function that returns one")
                };
                let mut args = Vec::new();
                if let Some(error_ty) = types.enums[source].variants[1].1.first() {
                    let mut error = self.take_payload(&subject, 1, error_ty, span);
                    // An error of another type is wrapped in the variant
                    // of the function's error type that holds it.
                    let wanted = &types.enums[&target].variants[1].1[0];
                    if wanted != error_ty {
                        let Ty::Enum(outer) = wanted else { unreachable!("checked: the error type is an enum") };
                        let variant = types.wrapping_variant(wanted, error_ty).expect("checked: one variant holds the error");
                        let wrapped = self.temp(wanted);
                        self.assign(span, wrapped.clone(), Rvalue::Enum { name: outer.clone(), variant, args: vec![error] });
                        error = self.read(wrapped, wanted);
                    }
                    args.push(error);
                }
                let result = self.temp(&self.ret.clone());
                self.assign(span, result.clone(), Rvalue::Enum { name: target, variant: 1, args });
                let result = self.read(result, &self.ret.clone());
                self.return_value(span, result);

                self.current = good;
                Some(self.take_payload(&subject, 0, ty, span))
            }
            ExprKind::Call { .. } | ExprKind::Borrow { .. } => unreachable!("resolved by the checker"),
        }
    }

    /// Moves the single payload value of a variant out of an enum that
    /// the function owns, into a new temporary.
    fn take_payload(&mut self, subject: &Place, variant: usize, ty: &Ty, span: Span) -> Operand {
        let mut source = subject.clone();
        source.path.push(Proj::Payload { variant, index: 0 });
        let part = self.read(source, ty);
        let out = self.temp(ty);
        self.assign(span, out.clone(), Rvalue::Use(part));
        if self.types.needs_drop(ty) {
            self.push(span, StmtKind::MarkMoved(subject.clone()));
        }
        self.read(out, ty)
    }

    fn finish_branch(&mut self, span: Span, result: &Option<Place>, value: Option<Operand>, end: BlockId) {
        if let (Some(result), Some(value)) = (result, value) {
            self.assign(span, result.clone(), Rvalue::Use(value));
        }
        self.goto(span, end);
    }

    /// A `match` on a call that returns `Option<&T>`: the name that
    /// `Option.Some(name)` gives is the borrow.
    fn match_optional(&mut self, scrutinee: &Expr, arms: &[Arm], ty: &Ty, span: Span) -> Option<Operand> {
        let (place, tag) = self.bind_optional(scrutinee)?;
        let result = if ty.has_value() { Some(self.temp(ty)) } else { None };
        let end = self.new_block();
        let arm_blocks: Vec<BlockId> = arms.iter().map(|_| self.new_block()).collect();
        let mut default = None;
        let mut cases = Vec::new();
        for (arm, block) in arms.iter().zip(&arm_blocks) {
            match &arm.pat {
                Pattern::Variant { index, .. } => cases.push((*index as i128, *block)),
                _ => default = Some(*block),
            }
        }
        let default = default.unwrap_or_else(|| {
            // The checker proved the arms cover both variants.
            let block = self.new_block();
            self.blocks[block].1 = Some((Terminator::Unreachable, span));
            block
        });
        self.terminate(span, Terminator::Switch { value: tag, cases, default });
        for (arm, block) in arms.iter().zip(&arm_blocks) {
            self.current = *block;
            self.scopes.push(Scope::default());
            let locks = self.locks.len();
            if let Pattern::Variant { index: 0, bindings, .. } = &arm.pat {
                if let Some(Some(name)) = bindings.first() {
                    let scope = self.scopes.last_mut().unwrap();
                    scope.aliases.insert(name.clone(), place.clone());
                    scope.borrows.insert(name.clone());
                }
            }
            let body = self.expr(&arm.body);
            self.locks.truncate(locks);
            let body = self.close_scope(body, &arm.body.ty, arm.body.span, arm.body.span);
            self.finish_branch(span, &result, body, end);
        }
        self.current = end;
        result.map(|place| self.read(place, ty))
    }

    fn match_expr(&mut self, scrutinee: &Expr, arms: &[Arm], ty: &Ty, span: Span) -> Option<Operand> {
        if self.optional_call(scrutinee) {
            return self.match_optional(scrutinee, arms, ty, span);
        }
        let types = self.types;
        let scrutinee_ty = &scrutinee.ty;

        // An enum is matched in place so that payload values can be read.
        // `value` is the scrutinee as an operand, for other types.
        // A value that owns memory and is borrowed, or sits in a list,
        // stays where it is: an arm that names it refers to it there.
        let is_place = matches!(scrutinee.kind, ExprKind::Ident(_) | ExprKind::Field(..) | ExprKind::Index(..) | ExprKind::Deref(_))
            || self.borrow_call(scrutinee);
        let mark = self.locks.len();
        let mut stays = None;
        if is_place && types.needs_drop(scrutinee_ty) {
            let place = self.place(scrutinee)?;
            let in_list = place.path.iter().any(|proj| matches!(proj, Proj::Index(_) | Proj::Deref));
            if in_list || self.locals[place.local].by_ref || self.through_borrow(scrutinee).is_some() || self.inside_destructor(&place).is_some() {
                // The arms refer into the value, which a `&mut` borrow
                // that a call returned may be the only way to.
                if !self.check_lock(&place, "borrow", scrutinee.span) {
                    return None;
                }
                stays = Some(place);
            }
        }
        let (enum_place, value, switch_on) = match scrutinee_ty {
            _ if stays.is_some() && !matches!(scrutinee_ty, Ty::Enum(_)) => (None, None, None),
            Ty::Enum(_) => {
                let place = match &stays {
                    Some(place) => place.clone(),
                    None => self.place(scrutinee)?,
                };
                let tag = self.temp(&Ty::I32);
                self.assign(span, tag.clone(), Rvalue::Tag(place.clone()));
                (Some(place), None, Some(Operand::Copy(tag)))
            }
            Ty::I32 | Ty::I64 | Ty::Bool => {
                let value = self.expr(scrutinee)?;
                let value = self.settle(mark, value, scrutinee_ty, scrutinee.span);
                (None, Some(value.clone()), Some(value))
            }
            _ => (None, self.expr(scrutinee), None),
        };

        // A name that a pattern gives to a value reached through a
        // borrow made by `let` is a borrow of the same kind.
        let borrowed = self.through_borrow(scrutinee).is_some();
        let result = if ty.has_value() { Some(self.temp(ty)) } else { None };
        let end = self.new_block();
        let arm_blocks: Vec<BlockId> = arms.iter().map(|_| self.new_block()).collect();

        let mut default = None;
        let mut cases = Vec::new();
        for (arm, block) in arms.iter().zip(&arm_blocks) {
            match &arm.pat {
                Pattern::Wildcard | Pattern::Binding(_) => default = Some(*block),
                Pattern::Int(value) => cases.push((*value, *block)),
                Pattern::Bool(value) => cases.push((*value as i128, *block)),
                Pattern::Variant { index, .. } => cases.push((*index as i128, *block)),
            }
        }
        let default = match default {
            Some(block) => block,
            None => {
                // The checker proved the arms cover every value.
                let block = self.new_block();
                self.blocks[block].1 = Some((Terminator::Unreachable, span));
                block
            }
        };
        match switch_on {
            Some(value) => self.terminate(span, Terminator::Switch { value, cases, default }),
            None => self.goto(span, default),
        }

        for (arm, block) in arms.iter().zip(&arm_blocks) {
            self.current = *block;
            self.scopes.push(Scope::default());
            let locks = self.locks.len();
            match &arm.pat {
                Pattern::Binding(name) if stays.is_some() => {
                    let place = stays.clone().unwrap();
                    self.locks.push(Lock { place: place.clone(), kind: LockKind::Inside, holder: Holder::Pattern });
                    let scope = self.scopes.last_mut().unwrap();
                    scope.aliases.insert(name.clone(), place);
                    if borrowed {
                        scope.borrows.insert(name.clone());
                    }
                }
                Pattern::Binding(name) => {
                    let subject = match &enum_place {
                        Some(place) => self.value_of(place.clone(), scrutinee_ty, arm.span),
                        None => value.clone(),
                    };
                    let local = match subject {
                        Some(subject) if scrutinee_ty.has_value() => {
                            let local = self.new_local(name, scrutinee_ty.clone());
                            self.assign(arm.span, Place::local(local), Rvalue::Use(subject));
                            Some(local)
                        }
                        _ => None,
                    };
                    self.declare(name, local);
                }
                Pattern::Variant { enum_name, index, bindings, .. } => {
                    let payload = &types.enums[enum_name].variants[*index].1;
                    let base = enum_place.clone().expect("enum scrutinee has a place");
                    // Binding a value that owns memory takes the enum apart,
                    // if the function owns the enum. In a borrowed enum or a
                    // list element the value stays, and the name refers to it.
                    let owning = bindings.iter().zip(payload).any(|(name, ty)| name.is_some() && types.needs_drop(ty));
                    let in_place = owning && stays.is_some();
                    let moves = owning && !in_place;
                    // Taking the enum apart moves its values away, which
                    // a borrow that a call returned may still refer to.
                    if moves {
                        self.check_lock(&base, "move", arm.span);
                    }
                    if in_place {
                        self.locks.push(Lock { place: base.clone(), kind: LockKind::Whole, holder: Holder::Pattern });
                    }
                    for (i, (binding, field_ty)) in bindings.iter().zip(payload).enumerate() {
                        let mut source = base.clone();
                        source.path.push(Proj::Payload { variant: *index, index: i });
                        match binding {
                            Some(name) if in_place && types.needs_drop(field_ty) => {
                                let scope = self.scopes.last_mut().unwrap();
                                scope.aliases.insert(name.clone(), source);
                                if borrowed {
                                    scope.borrows.insert(name.clone());
                                }
                            }
                            Some(name) => {
                                let local = self.new_local(name, field_ty.clone());
                                let part = self.read(source, field_ty);
                                self.assign(arm.span, Place::local(local), Rvalue::Use(part));
                                self.declare(name, Some(local));
                            }
                            None if moves && types.needs_drop(field_ty) => self.push(arm.span, StmtKind::Drop(source)),
                            None => {}
                        }
                    }
                    if moves {
                        self.push(arm.span, StmtKind::MarkMoved(base.clone()));
                    }
                }
                _ => {}
            }
            let body = self.expr(&arm.body);
            self.locks.truncate(locks);
            let body = self.close_scope(body, &arm.body.ty, arm.body.span, arm.body.span);
            self.finish_branch(span, &result, body, end);
        }

        self.current = end;
        result.map(|place| self.read(place, ty))
    }
}

/// Removes blocks that cannot be reached from the entry block.
fn prune(blocks: Vec<nir::Block>) -> Vec<nir::Block> {
    let mut reachable = vec![false; blocks.len()];
    let mut stack = vec![0];
    while let Some(block) = stack.pop() {
        if !std::mem::replace(&mut reachable[block], true) {
            stack.extend(blocks[block].term.successors());
        }
    }

    let mut new_index = vec![0; blocks.len()];
    let mut next = 0;
    for (old, keep) in reachable.iter().enumerate() {
        if *keep {
            new_index[old] = next;
            next += 1;
        }
    }

    let mut kept: Vec<nir::Block> =
        blocks.into_iter().zip(&reachable).filter(|(_, keep)| **keep).map(|(block, _)| block).collect();
    for block in &mut kept {
        block.term.retarget(|target| new_index[target]);
    }
    kept
}

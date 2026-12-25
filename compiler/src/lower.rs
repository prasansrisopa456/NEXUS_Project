//! Lowers the checked syntax tree to NIR.

use crate::ast::*;
use crate::check::Types;
use crate::diag::{line_col, Span};
use crate::nir::{self, BlockId, LocalId, Operand, Place, Proj, Rvalue, StmtKind, Terminator};
use std::collections::HashMap;

pub fn lower(prog: &Program, types: &Types, src: &str) -> nir::Module {
    let mut functions = Vec::new();
    for item in &prog.items {
        if let Item::Fn(decl) = item {
            functions.push(Builder::new(types, src, decl).build(decl));
        }
    }
    nir::Module { functions }
}

struct Builder<'a> {
    types: &'a Types,
    src: &'a str,
    ret: Ty,
    locals: Vec<nir::Local>,
    blocks: Vec<(Vec<nir::Stmt>, Option<Terminator>)>,
    current: BlockId,
    /// Variable name -> local; `None` for variables without storage.
    scopes: Vec<HashMap<String, Option<LocalId>>>,
    /// (continue target, break target) for each enclosing loop.
    loops: Vec<(BlockId, BlockId)>,
}

/// True if evaluating the expression cannot change any variable.
fn is_simple(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Bool(_) | ExprKind::Str(_) | ExprKind::Ident(_) => true,
        ExprKind::Field(base, _) => is_simple(base),
        _ => false,
    }
}

impl<'a> Builder<'a> {
    fn new(types: &'a Types, src: &'a str, decl: &FnDecl) -> Builder<'a> {
        Builder {
            types,
            src,
            ret: types.fns[&decl.name].ret.clone(),
            locals: Vec::new(),
            blocks: vec![(Vec::new(), None)],
            current: 0,
            scopes: vec![HashMap::new()],
            loops: Vec::new(),
        }
    }

    fn build(mut self, decl: &FnDecl) -> nir::Function {
        let types = self.types;
        for (param, ty) in decl.params.iter().zip(&types.fns[&decl.name].params) {
            let local = self.new_local(&param.name, ty.clone());
            self.declare(&param.name, Some(local));
        }

        let value = self.block(&decl.body);
        let term = match value {
            _ if !self.ret.has_value() => Terminator::Return(None),
            Some(value) => Terminator::Return(Some(value)),
            None => Terminator::Unreachable,
        };
        self.terminate(term);

        let blocks = self
            .blocks
            .into_iter()
            .map(|(stmts, term)| nir::Block { stmts, term: term.unwrap_or(Terminator::Unreachable) })
            .collect();
        nir::Function {
            name: decl.name.clone(),
            params: decl.params.len(),
            ret: self.ret,
            locals: self.locals,
            blocks: prune(blocks),
        }
    }

    // ---- helpers ----

    fn line(&self, span: Span) -> usize {
        line_col(self.src, span.start).0
    }

    fn new_local(&mut self, name: &str, ty: Ty) -> LocalId {
        self.locals.push(nir::Local { name: name.to_string(), ty });
        self.locals.len() - 1
    }

    fn temp(&mut self, ty: &Ty) -> Place {
        Place::local(self.new_local("", ty.clone()))
    }

    fn declare(&mut self, name: &str, local: Option<LocalId>) {
        self.scopes.last_mut().unwrap().insert(name.to_string(), local);
    }

    fn lookup(&self, name: &str) -> Option<LocalId> {
        self.scopes.iter().rev().find_map(|scope| scope.get(name)).copied().flatten()
    }

    fn new_block(&mut self) -> BlockId {
        self.blocks.push((Vec::new(), None));
        self.blocks.len() - 1
    }

    fn push(&mut self, line: usize, kind: StmtKind) {
        self.blocks[self.current].0.push(nir::Stmt { kind, line });
    }

    fn assign(&mut self, line: usize, place: Place, rvalue: Rvalue) {
        self.push(line, StmtKind::Assign(place, rvalue));
    }

    /// Ends the current block. Code lowered afterwards goes into a fresh
    /// block that nothing jumps to; it is removed by `prune`.
    fn terminate(&mut self, term: Terminator) {
        self.blocks[self.current].1 = Some(term);
        self.current = self.new_block();
    }

    fn goto(&mut self, target: BlockId) {
        self.terminate(Terminator::Goto(target));
    }

    /// Copies a value into a temporary so that later code cannot change it.
    fn materialize(&mut self, line: usize, operand: Operand, ty: &Ty) -> Operand {
        let temp = self.temp(ty);
        self.assign(line, temp.clone(), Rvalue::Use(operand));
        Operand::Copy(temp)
    }

    /// Lowers operands left to right. A variable read is copied first if a
    /// later operand could modify the variable.
    fn operands(&mut self, exprs: &[&Expr]) -> Option<Vec<Operand>> {
        let mut out = Vec::new();
        for (i, expr) in exprs.iter().enumerate() {
            let mut operand = self.expr(expr)?;
            if matches!(operand, Operand::Copy(_)) && exprs[i + 1..].iter().any(|later| !is_simple(later)) {
                operand = self.materialize(self.line(expr.span), operand, &expr.ty);
            }
            out.push(operand);
        }
        Some(out)
    }

    /// Storage location of an expression. A variable or field is used in
    /// place; any other value is first stored in a temporary.
    fn place(&mut self, expr: &Expr) -> Option<Place> {
        match &expr.kind {
            ExprKind::Ident(name) => self.lookup(name).map(Place::local),
            ExprKind::Field(base, field) => {
                let mut place = self.place(base)?;
                let Ty::Struct(name) = &base.ty else { return None };
                let index = self.types.structs[name].fields.iter().position(|(declared, _)| declared == field)?;
                place.path.push(Proj::Field(index));
                Some(place)
            }
            _ => {
                let operand = self.expr(expr)?;
                match self.materialize(self.line(expr.span), operand, &expr.ty) {
                    Operand::Copy(place) => Some(place),
                    _ => unreachable!(),
                }
            }
        }
    }

    // ---- statements and expressions ----

    fn block(&mut self, block: &Block) -> Option<Operand> {
        self.scopes.push(HashMap::new());
        for stmt in &block.stmts {
            match stmt {
                Stmt::Let { name, init, var_ty, span, .. } => {
                    let value = self.expr(init);
                    let local = if var_ty.has_value() {
                        let local = self.new_local(name, var_ty.clone());
                        if let Some(value) = value {
                            self.assign(self.line(*span), Place::local(local), Rvalue::Use(value));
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
        let value = block.tail.as_ref().and_then(|tail| self.expr(tail));
        self.scopes.pop();
        value
    }

    /// Lowers an expression. Returns `None` when the expression has no
    /// value: its type is `()`, or control never continues past it.
    fn expr(&mut self, expr: &Expr) -> Option<Operand> {
        let ty = &expr.ty;
        let line = self.line(expr.span);
        let types = self.types;
        match &expr.kind {
            ExprKind::Int(value) => Some(Operand::Int(*value, ty.clone())),
            ExprKind::Float(value) => Some(Operand::Float(*value)),
            ExprKind::Bool(value) => Some(Operand::Bool(*value)),
            ExprKind::Str(text) => Some(Operand::Str(text.clone())),
            ExprKind::Ident(_) | ExprKind::Field(..) => {
                if ty.has_value() {
                    self.place(expr).map(Operand::Copy)
                } else {
                    None
                }
            }
            ExprKind::Unary(op, operand) => {
                let value = self.expr(operand)?;
                let temp = self.temp(ty);
                self.assign(line, temp.clone(), Rvalue::Unary(*op, value));
                Some(Operand::Copy(temp))
            }
            ExprKind::Binary(op, lhs, rhs) => {
                if matches!(op, BinOp::And | BinOp::Or) {
                    // Short circuit: evaluate the right side only when needed.
                    let result = self.temp(&Ty::Bool);
                    let left = self.expr(lhs)?;
                    self.assign(line, result.clone(), Rvalue::Use(left));
                    let (more, end) = (self.new_block(), self.new_block());
                    let (then, els) = if *op == BinOp::And { (more, end) } else { (end, more) };
                    self.terminate(Terminator::Branch { cond: Operand::Copy(result.clone()), then, els });
                    self.current = more;
                    if let Some(right) = self.expr(rhs) {
                        self.assign(line, result.clone(), Rvalue::Use(right));
                    }
                    self.goto(end);
                    self.current = end;
                    return Some(Operand::Copy(result));
                }
                let mut operands = self.operands(&[lhs, rhs])?;
                let right = operands.pop().unwrap();
                let left = operands.pop().unwrap();
                let temp = self.temp(ty);
                self.assign(line, temp.clone(), Rvalue::Binary(*op, left, right));
                Some(Operand::Copy(temp))
            }
            ExprKind::Cast(operand, _) => {
                let value = self.expr(operand)?;
                if operand.ty == *ty {
                    return Some(value);
                }
                let temp = self.temp(ty);
                self.assign(line, temp.clone(), Rvalue::Cast(value, ty.clone()));
                Some(Operand::Copy(temp))
            }
            ExprKind::FnCall { name, args } => {
                let args = self.operands(&args.iter().collect::<Vec<_>>())?;
                if types.fns[name].ret.has_value() {
                    let temp = self.temp(ty);
                    self.assign(line, temp.clone(), Rvalue::Call(name.clone(), args));
                    Some(Operand::Copy(temp))
                } else {
                    self.push(line, StmtKind::Call(name.clone(), args));
                    None
                }
            }
            ExprKind::Print(arg) => {
                let value = self.expr(arg)?;
                self.push(line, StmtKind::Print(value));
                None
            }
            ExprKind::EnumCtor { enum_name, variant, args } => {
                let args = self.operands(&args.iter().collect::<Vec<_>>())?;
                let temp = self.temp(ty);
                self.assign(line, temp.clone(), Rvalue::Enum { name: enum_name.clone(), variant: *variant, args });
                Some(Operand::Copy(temp))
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
                self.assign(line, temp.clone(), Rvalue::Struct(name.clone(), ordered));
                Some(Operand::Copy(temp))
            }
            ExprKind::If { cond, then, els } => {
                let cond = self.expr(cond)?;
                let result = if ty.has_value() { Some(self.temp(ty)) } else { None };
                let (then_block, end) = (self.new_block(), self.new_block());
                let else_block = if els.is_some() { self.new_block() } else { end };
                self.terminate(Terminator::Branch { cond, then: then_block, els: else_block });

                self.current = then_block;
                let value = self.block(then);
                self.finish_branch(line, &result, value, end);
                if let Some(els) = els {
                    self.current = else_block;
                    let value = self.expr(els);
                    self.finish_branch(line, &result, value, end);
                }
                self.current = end;
                result.map(Operand::Copy)
            }
            ExprKind::While { cond, body } => {
                let (head, body_block, end) = (self.new_block(), self.new_block(), self.new_block());
                self.goto(head);
                self.current = head;
                if let Some(cond) = self.expr(cond) {
                    self.terminate(Terminator::Branch { cond, then: body_block, els: end });
                }
                self.current = body_block;
                self.loops.push((head, end));
                self.block(body);
                self.loops.pop();
                self.goto(head);
                self.current = end;
                None
            }
            ExprKind::Loop { body } => {
                let (head, end) = (self.new_block(), self.new_block());
                self.goto(head);
                self.current = head;
                self.loops.push((head, end));
                self.block(body);
                self.loops.pop();
                self.goto(head);
                self.current = end;
                None
            }
            ExprKind::Break => {
                let target = self.loops.last().unwrap().1;
                self.goto(target);
                None
            }
            ExprKind::Continue => {
                let target = self.loops.last().unwrap().0;
                self.goto(target);
                None
            }
            ExprKind::Return(value) => {
                let value = match value {
                    Some(value) => {
                        let operand = self.expr(value);
                        if self.ret.has_value() {
                            Some(operand?)
                        } else {
                            None
                        }
                    }
                    None => None,
                };
                self.terminate(Terminator::Return(value));
                None
            }
            ExprKind::Block(block) => self.block(block),
            ExprKind::Assign { op, target, value } => {
                let value = self.expr(value)?;
                let place = self.place(target)?;
                let rvalue = match op {
                    None => Rvalue::Use(value),
                    Some(op) => Rvalue::Binary(*op, Operand::Copy(place.clone()), value),
                };
                self.assign(line, place, rvalue);
                None
            }
            ExprKind::Match { scrutinee, arms } => self.match_expr(scrutinee, arms, ty, line),
            ExprKind::Call { .. } => unreachable!("calls are resolved by the checker"),
        }
    }

    fn finish_branch(&mut self, line: usize, result: &Option<Place>, value: Option<Operand>, end: BlockId) {
        if let (Some(result), Some(value)) = (result, value) {
            self.assign(line, result.clone(), Rvalue::Use(value));
        }
        self.goto(end);
    }

    fn match_expr(&mut self, scrutinee: &Expr, arms: &[Arm], ty: &Ty, line: usize) -> Option<Operand> {
        let types = self.types;
        let scrutinee_ty = &scrutinee.ty;

        // An enum is matched in place so that payload values can be read.
        let (subject, switch_on) = match scrutinee_ty {
            Ty::Enum(_) => {
                let place = self.place(scrutinee)?;
                let tag = self.temp(&Ty::I32);
                self.assign(line, tag.clone(), Rvalue::Tag(place.clone()));
                (Some(Operand::Copy(place)), Some(Operand::Copy(tag)))
            }
            Ty::I32 | Ty::I64 | Ty::Bool => {
                let value = self.expr(scrutinee)?;
                (Some(value.clone()), Some(value))
            }
            _ => (self.expr(scrutinee), None),
        };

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
                self.blocks[block].1 = Some(Terminator::Unreachable);
                block
            }
        };
        match switch_on {
            Some(value) => self.terminate(Terminator::Switch { value, cases, default }),
            None => self.goto(default),
        }

        for (arm, block) in arms.iter().zip(&arm_blocks) {
            self.current = *block;
            self.scopes.push(HashMap::new());
            match &arm.pat {
                Pattern::Binding(name) => {
                    let local = match &subject {
                        Some(subject) if scrutinee_ty.has_value() => {
                            let local = self.new_local(name, scrutinee_ty.clone());
                            self.assign(line, Place::local(local), Rvalue::Use(subject.clone()));
                            Some(local)
                        }
                        _ => None,
                    };
                    self.declare(name, local);
                }
                Pattern::Variant { enum_name, index, bindings, .. } => {
                    let payload = &types.enums[enum_name].variants[*index].1;
                    let Some(Operand::Copy(base)) = &subject else { unreachable!("enum scrutinee has a place") };
                    for (i, (binding, field_ty)) in bindings.iter().zip(payload).enumerate() {
                        let Some(name) = binding else { continue };
                        let mut source = base.clone();
                        source.path.push(Proj::Payload { variant: *index, index: i });
                        let local = self.new_local(name, field_ty.clone());
                        self.assign(line, Place::local(local), Rvalue::Use(Operand::Copy(source)));
                        self.declare(name, Some(local));
                    }
                }
                _ => {}
            }
            let value = self.expr(&arm.body);
            self.scopes.pop();
            self.finish_branch(line, &result, value, end);
        }

        self.current = end;
        result.map(Operand::Copy)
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
        match &mut block.term {
            Terminator::Goto(target) => *target = new_index[*target],
            Terminator::Branch { then, els, .. } => {
                *then = new_index[*then];
                *els = new_index[*els];
            }
            Terminator::Switch { cases, default, .. } => {
                for (_, target) in cases.iter_mut() {
                    *target = new_index[*target];
                }
                *default = new_index[*default];
            }
            Terminator::Return(_) | Terminator::Unreachable => {}
        }
    }
    kept
}

//! NIR verifier.
//!
//! Checks the invariants that every later stage relies on: blocks and locals
//! exist, every statement is well typed, and terminators agree with the
//! function signature. A failure here is a compiler bug, not a user error.

use crate::ast::{BinOp, Ty, UnOp};
use crate::check::Types;
use crate::nir::*;

pub fn verify(module: &Module, types: &Types) -> Vec<String> {
    let mut errors = Vec::new();
    for function in &module.functions {
        let checker = Verifier { types, function };
        for problem in checker.function() {
            errors.push(format!("fn {}: {problem}", function.name));
        }
    }
    errors
}

struct Verifier<'a> {
    types: &'a Types,
    function: &'a Function,
}

type Check<T> = Result<T, String>;

fn expect(what: &str, expected: &Ty, found: &Ty) -> Check<()> {
    if expected == found {
        Ok(())
    } else {
        Err(format!("{what} has type `{found}`, expected `{expected}`"))
    }
}

impl<'a> Verifier<'a> {
    fn function(&self) -> Vec<String> {
        let f = self.function;
        let mut errors = Vec::new();

        if f.blocks.is_empty() {
            errors.push("has no blocks".to_string());
        }
        if f.params > f.locals.len() {
            errors.push(format!("declares {} parameters but only {} locals", f.params, f.locals.len()));
        }
        for (i, local) in f.locals.iter().enumerate() {
            if !local.ty.has_value() {
                errors.push(format!("local _{i} has type `{}`, which has no storage", local.ty));
            }
        }
        match self.types.fns.get(&f.name) {
            None => errors.push("is not a declared function".to_string()),
            Some(sig) => {
                let params: Vec<&Ty> = f.locals.iter().take(f.params).map(|local| &local.ty).collect();
                if sig.ret != f.ret || params != sig.params.iter().collect::<Vec<_>>() {
                    errors.push("does not match its declared signature".to_string());
                }
            }
        }

        for (b, block) in f.blocks.iter().enumerate() {
            for (s, stmt) in block.stmts.iter().enumerate() {
                if let Err(problem) = self.stmt(stmt) {
                    errors.push(format!("bb{b}, statement {s}: {problem}"));
                }
            }
            if let Err(problem) = self.terminator(&block.term) {
                errors.push(format!("bb{b}, terminator: {problem}"));
            }
        }
        errors
    }

    fn operand(&self, operand: &Operand) -> Check<Ty> {
        if let Operand::Int(value, ty) = operand {
            let (min, max) = match ty {
                Ty::I32 => (i32::MIN as i128, i32::MAX as i128),
                Ty::I64 => (i64::MIN as i128, i64::MAX as i128),
                other => return Err(format!("integer constant has non-integer type `{other}`")),
            };
            if *value < min || *value > max {
                return Err(format!("integer constant {value} does not fit in `{ty}`"));
            }
        }
        self.function.operand_ty(self.types, operand)
    }

    fn args(&self, what: &str, params: &[Ty], args: &[Operand]) -> Check<()> {
        if params.len() != args.len() {
            return Err(format!("{what} takes {} operands, found {}", params.len(), args.len()));
        }
        for (i, (param, arg)) in params.iter().zip(args).enumerate() {
            expect(&format!("operand {i} of {what}"), param, &self.operand(arg)?)?;
        }
        Ok(())
    }

    fn rvalue(&self, rvalue: &Rvalue) -> Check<Ty> {
        match rvalue {
            Rvalue::Use(operand) => self.operand(operand),
            Rvalue::Unary(op, operand) => {
                let ty = self.operand(operand)?;
                let valid = match op {
                    UnOp::Neg => ty.is_numeric(),
                    UnOp::Not => ty == Ty::Bool,
                };
                if valid {
                    Ok(ty)
                } else {
                    Err(format!("unary operator cannot be applied to `{ty}`"))
                }
            }
            Rvalue::Binary(op, a, b) => {
                let (left, right) = (self.operand(a)?, self.operand(b)?);
                if left != right {
                    return Err(format!("binary operands have different types `{left}` and `{right}`"));
                }
                let valid = match op {
                    BinOp::And | BinOp::Or => return Err("logical operators must be lowered to branches".into()),
                    BinOp::Eq | BinOp::Ne => left.is_numeric() || left == Ty::Bool,
                    _ => left.is_numeric(),
                };
                if !valid {
                    return Err(format!("binary operator cannot be applied to `{left}`"));
                }
                Ok(if op.is_arith() { left } else { Ty::Bool })
            }
            Rvalue::Cast(operand, to) => {
                let from = self.operand(operand)?;
                if from.is_numeric() && to.is_numeric() {
                    Ok(to.clone())
                } else {
                    Err(format!("cannot cast `{from}` to `{to}`"))
                }
            }
            Rvalue::Struct(name, fields) => {
                let info = self.types.structs.get(name).ok_or_else(|| format!("unknown struct `{name}`"))?;
                let field_tys: Vec<Ty> = info.fields.iter().map(|(_, ty)| ty.clone()).collect();
                self.args(&format!("struct `{name}`"), &field_tys, fields)?;
                Ok(Ty::Struct(name.clone()))
            }
            Rvalue::Enum { name, variant, args } => {
                let info = self.types.enums.get(name).ok_or_else(|| format!("unknown enum `{name}`"))?;
                let (_, payload) =
                    info.variants.get(*variant).ok_or_else(|| format!("enum `{name}` has no variant {variant}"))?;
                self.args(&format!("variant {variant} of `{name}`"), payload, args)?;
                Ok(Ty::Enum(name.clone()))
            }
            Rvalue::Tag(place) => match self.function.place_ty(self.types, place)? {
                Ty::Enum(_) => Ok(Ty::I32),
                other => Err(format!("`tag` needs an enum, found `{other}`")),
            },
            Rvalue::Call(name, args) => {
                let sig = self.types.fns.get(name).ok_or_else(|| format!("unknown function `{name}`"))?;
                self.args(&format!("function `{name}`"), &sig.params, args)?;
                if !sig.ret.has_value() {
                    return Err(format!("function `{name}` returns no value"));
                }
                Ok(sig.ret.clone())
            }
        }
    }

    fn stmt(&self, stmt: &Stmt) -> Check<()> {
        match &stmt.kind {
            StmtKind::Assign(place, rvalue) => {
                let target = self.function.place_ty(self.types, place)?;
                expect("assigned value", &target, &self.rvalue(rvalue)?)
            }
            StmtKind::Call(name, args) => {
                let sig = self.types.fns.get(name).ok_or_else(|| format!("unknown function `{name}`"))?;
                self.args(&format!("function `{name}`"), &sig.params, args)?;
                if sig.ret.has_value() {
                    return Err(format!("result of function `{name}` is not stored"));
                }
                Ok(())
            }
            StmtKind::Print(operand) => match self.operand(operand)? {
                Ty::I32 | Ty::I64 | Ty::F64 | Ty::Bool | Ty::Str => Ok(()),
                other => Err(format!("cannot print `{other}`")),
            },
        }
    }

    fn target(&self, block: BlockId) -> Check<()> {
        if block < self.function.blocks.len() {
            Ok(())
        } else {
            Err(format!("jump to missing block bb{block}"))
        }
    }

    fn terminator(&self, term: &Terminator) -> Check<()> {
        match term {
            Terminator::Goto(target) => self.target(*target),
            Terminator::Branch { cond, then, els } => {
                expect("branch condition", &Ty::Bool, &self.operand(cond)?)?;
                self.target(*then)?;
                self.target(*els)
            }
            Terminator::Switch { value, cases, default } => {
                let ty = self.operand(value)?;
                let (min, max) = match ty {
                    Ty::Bool => (0, 1),
                    Ty::I32 => (i32::MIN as i128, i32::MAX as i128),
                    Ty::I64 => (i64::MIN as i128, i64::MAX as i128),
                    other => return Err(format!("cannot switch on `{other}`")),
                };
                let mut seen = std::collections::HashSet::new();
                for (case, target) in cases {
                    if *case < min || *case > max {
                        return Err(format!("switch case {case} does not fit in `{ty}`"));
                    }
                    if !seen.insert(*case) {
                        return Err(format!("switch case {case} appears twice"));
                    }
                    self.target(*target)?;
                }
                self.target(*default)
            }
            Terminator::Return(value) => {
                let ret = &self.function.ret;
                match value {
                    Some(value) => expect("returned value", ret, &self.operand(value)?),
                    None if ret.has_value() => Err(format!("returns nothing, expected `{ret}`")),
                    None => Ok(()),
                }
            }
            Terminator::Unreachable => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::FnSig;

    fn types() -> Types {
        let mut types = Types::default();
        types.fns.insert("f".into(), FnSig { params: vec![Ty::I32], ret: Ty::I32 });
        types
    }

    /// `fn f(_0: i32) -> i32` with one extra `bool` local and the given blocks.
    fn function(blocks: Vec<Block>) -> Module {
        let locals = vec![Local { name: "n".into(), ty: Ty::I32 }, Local { name: String::new(), ty: Ty::Bool }];
        Module { functions: vec![Function { name: "f".into(), params: 1, ret: Ty::I32, locals, blocks }] }
    }

    fn block(stmts: Vec<StmtKind>, term: Terminator) -> Block {
        Block { stmts: stmts.into_iter().map(|kind| Stmt { kind, line: 1 }).collect(), term }
    }

    fn param() -> Operand {
        Operand::Copy(Place::local(0))
    }

    fn errors(blocks: Vec<Block>) -> String {
        verify(&function(blocks), &types()).join("\n")
    }

    #[test]
    fn accepts_valid_function() {
        let add = Rvalue::Binary(BinOp::Add, param(), Operand::Int(1, Ty::I32));
        let body = block(vec![StmtKind::Assign(Place::local(0), add)], Terminator::Return(Some(param())));
        assert_eq!(errors(vec![body]), "");
    }

    #[test]
    fn rejects_assignment_of_wrong_type() {
        let assign = StmtKind::Assign(Place::local(1), Rvalue::Use(param()));
        let found = errors(vec![block(vec![assign], Terminator::Return(Some(param())))]);
        assert!(found.contains("assigned value has type `i32`, expected `bool`"), "{found}");
    }

    #[test]
    fn rejects_jump_to_missing_block() {
        assert!(errors(vec![block(vec![], Terminator::Goto(7))]).contains("jump to missing block bb7"));
    }

    #[test]
    fn rejects_branch_on_integer() {
        let found = errors(vec![block(vec![], Terminator::Branch { cond: param(), then: 0, els: 0 })]);
        assert!(found.contains("branch condition has type `i32`, expected `bool`"), "{found}");
    }

    #[test]
    fn rejects_wrong_return_type() {
        let found = errors(vec![block(vec![], Terminator::Return(Some(Operand::Bool(true))))]);
        assert!(found.contains("returned value has type `bool`, expected `i32`"), "{found}");
        assert!(errors(vec![block(vec![], Terminator::Return(None))]).contains("returns nothing"));
    }

    #[test]
    fn rejects_mixed_binary_operands() {
        let mixed = Rvalue::Binary(BinOp::Add, param(), Operand::Float(1.0));
        let found = errors(vec![block(vec![StmtKind::Assign(Place::local(0), mixed)], Terminator::Unreachable)]);
        assert!(found.contains("binary operands have different types"), "{found}");
    }

    #[test]
    fn rejects_unlowered_logical_operator() {
        let and = Rvalue::Binary(BinOp::And, Operand::Bool(true), Operand::Bool(false));
        let found = errors(vec![block(vec![StmtKind::Assign(Place::local(1), and)], Terminator::Unreachable)]);
        assert!(found.contains("must be lowered to branches"), "{found}");
    }

    #[test]
    fn rejects_bad_place_and_unknown_local() {
        let field = Place { local: 0, path: vec![Proj::Field(0)] };
        let found = errors(vec![block(vec![], Terminator::Return(Some(Operand::Copy(field))))]);
        assert!(found.contains("does not apply to `i32`"), "{found}");
        let missing = Operand::Copy(Place::local(9));
        assert!(errors(vec![block(vec![], Terminator::Return(Some(missing)))]).contains("unknown local _9"));
    }

    #[test]
    fn rejects_bad_call_and_constant() {
        let call = Rvalue::Call("f".into(), vec![Operand::Bool(true)]);
        let found = errors(vec![block(vec![StmtKind::Assign(Place::local(0), call)], Terminator::Unreachable)]);
        assert!(found.contains("operand 0 of function `f` has type `bool`, expected `i32`"), "{found}");
        let big = Operand::Int(1 << 40, Ty::I32);
        assert!(errors(vec![block(vec![], Terminator::Return(Some(big)))]).contains("does not fit in `i32`"));
    }

    #[test]
    fn rejects_duplicate_switch_case() {
        let switch = Terminator::Switch { value: param(), cases: vec![(1, 0), (1, 0)], default: 0 };
        assert!(errors(vec![block(vec![], switch)]).contains("switch case 1 appears twice"));
    }
}

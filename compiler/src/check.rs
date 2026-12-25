//! Name resolution and type checking.
//!
//! The checker annotates every expression with its type and rewrites
//! unresolved `Call` and `Field` nodes into `FnCall`, `Print` and `EnumCtor`.

use crate::ast::*;
use crate::diag::{err, Diag, Result, Span};
use std::collections::{BTreeMap, HashMap, HashSet};

pub struct StructInfo {
    pub fields: Vec<(String, Ty)>,
}

pub struct EnumInfo {
    pub variants: Vec<(String, Vec<Ty>)>,
}

pub struct FnSig {
    pub params: Vec<Ty>,
    /// How each parameter is passed; same length as `params`.
    pub modes: Vec<Mode>,
    pub ret: Ty,
}

impl FnSig {
    fn builtin(params: &[(Ty, Mode)], ret: Ty) -> FnSig {
        FnSig {
            params: params.iter().map(|(ty, _)| ty.clone()).collect(),
            modes: params.iter().map(|(_, mode)| *mode).collect(),
            ret,
        }
    }
}

#[derive(Default)]
pub struct Types {
    pub structs: BTreeMap<String, StructInfo>,
    pub enums: BTreeMap<String, EnumInfo>,
    pub fns: BTreeMap<String, FnSig>,
}

fn round_up(value: u64, align: u64) -> u64 {
    value.div_ceil(align) * align
}

impl Types {
    /// Size and alignment in bytes, matching the layout LLVM gives the
    /// types emitted by the code generator.
    pub fn size_align(&self, ty: &Ty) -> (u64, u64) {
        match ty {
            Ty::I32 => (4, 4),
            Ty::I64 | Ty::F64 | Ty::Str => (8, 8),
            Ty::String => (24, 8),
            Ty::Bool => (1, 1),
            Ty::Struct(name) => {
                let fields: Vec<&Ty> = self.structs[name].fields.iter().map(|(_, ty)| ty).collect();
                self.layout(&fields)
            }
            Ty::Enum(name) => (8 + 8 * self.payload_words(&self.enums[name]), 8),
            Ty::Unit | Ty::Never | Ty::Unknown => (0, 1),
        }
    }

    fn layout(&self, fields: &[&Ty]) -> (u64, u64) {
        let (mut offset, mut align) = (0, 1);
        for field in fields {
            let (size, field_align) = self.size_align(field);
            offset = round_up(offset, field_align) + size;
            align = align.max(field_align);
        }
        (round_up(offset, align), align)
    }

    /// True if a value of this type owns heap memory. Such values are
    /// moved, not copied, and are destroyed when their owner goes away.
    pub fn needs_drop(&self, ty: &Ty) -> bool {
        match ty {
            Ty::String => true,
            Ty::Struct(name) => self.structs[name].fields.iter().any(|(_, ty)| self.needs_drop(ty)),
            Ty::Enum(name) => self.enums[name].variants.iter().any(|(_, payload)| payload.iter().any(|ty| self.needs_drop(ty))),
            _ => false,
        }
    }

    /// Number of 8-byte words reserved for the largest variant payload.
    pub fn payload_words(&self, info: &EnumInfo) -> u64 {
        info.variants
            .iter()
            .map(|(_, payload)| self.layout(&payload.iter().collect::<Vec<_>>()).0.div_ceil(8))
            .max()
            .unwrap_or(0)
    }
}

const BUILTIN_TYPES: [&str; 6] = ["i32", "i64", "f64", "bool", "str", "String"];

/// Built-in functions other than `print`, with their signatures.
fn builtins() -> Vec<(&'static str, FnSig)> {
    use Mode::{Mut, Own, Shared};
    let string = || Ty::String;
    vec![
        ("assert", FnSig::builtin(&[(Ty::Bool, Own)], Ty::Unit)),
        ("str_len", FnSig::builtin(&[(Ty::Str, Own)], Ty::I32)),
        ("str_byte", FnSig::builtin(&[(Ty::Str, Own), (Ty::I32, Own)], Ty::I32)),
        ("string_new", FnSig::builtin(&[], string())),
        ("string_from", FnSig::builtin(&[(Ty::Str, Own)], string())),
        ("string_clone", FnSig::builtin(&[(string(), Shared)], string())),
        ("string_len", FnSig::builtin(&[(string(), Shared)], Ty::I32)),
        ("string_byte", FnSig::builtin(&[(string(), Shared), (Ty::I32, Own)], Ty::I32)),
        ("string_eq", FnSig::builtin(&[(string(), Shared), (string(), Shared)], Ty::Bool)),
        ("string_push", FnSig::builtin(&[(string(), Mut), (Ty::I32, Own)], Ty::Unit)),
        ("string_push_str", FnSig::builtin(&[(string(), Mut), (Ty::Str, Own)], Ty::Unit)),
        ("string_append", FnSig::builtin(&[(string(), Mut), (string(), Shared)], Ty::Unit)),
    ]
}

/// Checks a program. With `tests` set, the program is checked as a test
/// file: `main` is optional and every `test_` function must be callable
/// without arguments.
pub fn check(prog: &mut Program, tests: bool) -> std::result::Result<Types, Vec<Diag>> {
    let mut diags = Vec::new();
    let types = match collect(prog, tests) {
        Ok(types) => types,
        Err(diag) => return Err(vec![diag]),
    };

    for item in &mut prog.items {
        if let Item::Fn(decl) = item {
            let sig = &types.fns[&decl.name];
            let mut checker = Checker { types: &types, scopes: vec![HashMap::new()], ret: sig.ret.clone(), loops: Vec::new() };
            if let Err(diag) = checker.check_fn(decl, sig) {
                diags.push(diag);
            }
        }
    }

    if diags.is_empty() {
        Ok(types)
    } else {
        Err(diags)
    }
}

/// Builds the tables of structs, enums and function signatures.
fn collect(prog: &Program, tests: bool) -> Result<Types> {
    let mut types = Types::default();
    let mut kinds: HashMap<&str, bool> = HashMap::new(); // name -> is_struct

    for item in &prog.items {
        let (name, span, is_struct) = match item {
            Item::Struct(decl) => (&decl.name, decl.name_span, true),
            Item::Enum(decl) => (&decl.name, decl.name_span, false),
            Item::Fn(_) => continue,
        };
        if BUILTIN_TYPES.contains(&name.as_str()) {
            return err(span, format!("`{name}` is a built-in type and cannot be redefined"));
        }
        if kinds.insert(name, is_struct).is_some() {
            return err(span, format!("type `{name}` is defined more than once"));
        }
    }

    let resolve = |ty: &TypeExpr| -> Result<Ty> {
        match ty {
            TypeExpr::Unit(span) => err(*span, "`()` cannot be used as the type of a field or parameter"),
            TypeExpr::Named(name, span) => match name.as_str() {
                "i32" => Ok(Ty::I32),
                "i64" => Ok(Ty::I64),
                "f64" => Ok(Ty::F64),
                "bool" => Ok(Ty::Bool),
                "str" => Ok(Ty::Str),
                "String" => Ok(Ty::String),
                other => match kinds.get(other) {
                    Some(true) => Ok(Ty::Struct(name.clone())),
                    Some(false) => Ok(Ty::Enum(name.clone())),
                    None => err(*span, format!("unknown type `{name}`")),
                },
            },
        }
    };

    let mut type_spans: Vec<(&str, Span)> = Vec::new();
    for item in &prog.items {
        match item {
            Item::Struct(decl) => {
                let mut fields: Vec<(String, Ty)> = Vec::new();
                for field in &decl.fields {
                    if fields.iter().any(|(name, _)| name == &field.name) {
                        return err(field.span, format!("field `{}` is defined more than once", field.name));
                    }
                    fields.push((field.name.clone(), resolve(&field.ty)?));
                }
                types.structs.insert(decl.name.clone(), StructInfo { fields });
                type_spans.push((&decl.name, decl.name_span));
            }
            Item::Enum(decl) => {
                let mut variants: Vec<(String, Vec<Ty>)> = Vec::new();
                for variant in &decl.variants {
                    if variants.iter().any(|(name, _)| name == &variant.name) {
                        return err(variant.span, format!("variant `{}` is defined more than once", variant.name));
                    }
                    let payload = variant.payload.iter().map(&resolve).collect::<Result<Vec<_>>>()?;
                    variants.push((variant.name.clone(), payload));
                }
                if variants.is_empty() {
                    return err(decl.name_span, format!("enum `{}` needs at least one variant", decl.name));
                }
                types.enums.insert(decl.name.clone(), EnumInfo { variants });
                type_spans.push((&decl.name, decl.name_span));
            }
            Item::Fn(_) => {}
        }
    }

    // A type that contains itself by value has no finite size.
    for (name, span) in &type_spans {
        let mut path = HashSet::new();
        if contains_itself(&types, name, name, &mut path) {
            return err(
                *span,
                format!("type `{name}` contains itself, so it has no finite size (heap allocation arrives in v0.2)"),
            );
        }
    }

    for (name, sig) in builtins() {
        types.fns.insert(name.into(), sig);
    }

    let mut main_span = None;
    let mut has_test = false;
    for item in &prog.items {
        let Item::Fn(decl) = item else { continue };
        if decl.name == "print" || types.fns.contains_key(&decl.name) {
            let builtin = decl.name == "print" || builtins().iter().any(|(name, _)| *name == decl.name);
            let reason = if builtin { "is a built-in function" } else { "is defined more than once" };
            return err(decl.name_span, format!("function `{}` {reason}", decl.name));
        }
        let mut params = Vec::new();
        let mut seen = HashSet::new();
        for param in &decl.params {
            if !seen.insert(&param.name) {
                return err(param.span, format!("parameter `{}` is defined more than once", param.name));
            }
            params.push(resolve(&param.ty)?);
        }
        let ret = match &decl.ret {
            None | Some(TypeExpr::Unit(_)) => Ty::Unit,
            Some(ty) => resolve(ty)?,
        };
        if decl.name == "main" {
            main_span = Some(decl.name_span);
            if !params.is_empty() {
                return err(decl.name_span, "`main` cannot take parameters");
            }
            if !matches!(ret, Ty::Unit | Ty::I32) {
                return err(decl.name_span, "`main` must return nothing or `i32`");
            }
        }
        if tests && decl.name.starts_with("test_") {
            has_test = true;
            if !params.is_empty() || ret != Ty::Unit {
                let message = format!("test function `{}` must take no parameters and return nothing", decl.name);
                return err(decl.name_span, message);
            }
        }
        let modes = decl.params.iter().map(|param| param.mode).collect();
        types.fns.insert(decl.name.clone(), FnSig { params, modes, ret });
    }

    if tests && !has_test {
        return err(Span::default(), "no tests found; a test is a function whose name starts with `test_`");
    }
    if !tests && main_span.is_none() {
        return err(Span::default(), "no `main` function found");
    }
    Ok(types)
}

fn contains_itself(types: &Types, target: &str, current: &str, path: &mut HashSet<String>) -> bool {
    if !path.insert(current.to_string()) {
        return false;
    }
    let members: Vec<&Ty> = if let Some(info) = types.structs.get(current) {
        info.fields.iter().map(|(_, ty)| ty).collect()
    } else if let Some(info) = types.enums.get(current) {
        info.variants.iter().flat_map(|(_, payload)| payload.iter()).collect()
    } else {
        Vec::new()
    };
    members.into_iter().any(|ty| match ty {
        Ty::Struct(name) | Ty::Enum(name) => name == target || contains_itself(types, target, name, path),
        _ => false,
    })
}

struct Checker<'a> {
    types: &'a Types,
    /// Variable name -> (type, declared with `let mut`, how it was passed).
    scopes: Vec<HashMap<String, (Ty, bool, Mode)>>,
    ret: Ty,
    /// One entry per enclosing loop; true once a `break` targets it.
    loops: Vec<bool>,
}

fn is_untyped_int(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Int(_) => true,
        ExprKind::Unary(UnOp::Neg, inner) => is_untyped_int(inner),
        _ => false,
    }
}

impl<'a> Checker<'a> {
    fn lookup(&self, name: &str) -> Option<&(Ty, bool, Mode)> {
        self.scopes.iter().rev().find_map(|scope| scope.get(name))
    }

    fn declare(&mut self, name: &str, ty: Ty, mutable: bool) {
        self.scopes.last_mut().unwrap().insert(name.to_string(), (ty, mutable, Mode::Own));
    }

    fn resolve(&self, ty: &TypeExpr) -> Result<Ty> {
        match ty {
            TypeExpr::Unit(_) => Ok(Ty::Unit),
            TypeExpr::Named(name, span) => match name.as_str() {
                "i32" => Ok(Ty::I32),
                "i64" => Ok(Ty::I64),
                "f64" => Ok(Ty::F64),
                "bool" => Ok(Ty::Bool),
                "str" => Ok(Ty::Str),
                "String" => Ok(Ty::String),
                other if self.types.structs.contains_key(other) => Ok(Ty::Struct(name.clone())),
                other if self.types.enums.contains_key(other) => Ok(Ty::Enum(name.clone())),
                _ => err(*span, format!("unknown type `{name}`")),
            },
        }
    }

    fn unify(&self, expected: &Ty, actual: &Ty, span: Span) -> Result<()> {
        if actual == &Ty::Never || expected == actual {
            Ok(())
        } else {
            err(span, format!("expected `{expected}`, found `{actual}`"))
        }
    }

    fn check_fn(&mut self, decl: &mut FnDecl, sig: &FnSig) -> Result<()> {
        for (param, ty) in decl.params.iter().zip(&sig.params) {
            self.scopes.last_mut().unwrap().insert(param.name.clone(), (ty.clone(), false, param.mode));
        }
        let body_ty = self.check_block(&mut decl.body, Some(&sig.ret))?;
        if sig.ret == Ty::Unit || body_ty == Ty::Never {
            return Ok(());
        }
        match &decl.body.tail {
            Some(tail) => self.unify(&sig.ret, &body_ty, tail.span),
            None => err(
                decl.name_span,
                format!("function `{}` must return `{}`, but its body does not end with a value", decl.name, sig.ret),
            ),
        }
    }

    /// Checks a block. When `expected` is `()`, the value of the final
    /// expression is discarded and the block has type `()`.
    fn check_block(&mut self, block: &mut Block, expected: Option<&Ty>) -> Result<Ty> {
        self.scopes.push(HashMap::new());
        let result = self.check_block_inner(block, expected);
        self.scopes.pop();
        result
    }

    fn check_block_inner(&mut self, block: &mut Block, expected: Option<&Ty>) -> Result<Ty> {
        let mut diverges = false;
        for stmt in &mut block.stmts {
            match stmt {
                Stmt::Let { name, mutable, ty, init, var_ty, .. } => {
                    let declared = match ty {
                        Some(ty) => Some(self.resolve(ty)?),
                        None => None,
                    };
                    let init_ty = self.check_expr(init, declared.as_ref())?;
                    if let Some(declared) = &declared {
                        self.unify(declared, &init_ty, init.span)?;
                    }
                    diverges |= init_ty == Ty::Never;
                    *var_ty = declared.unwrap_or(init_ty);
                    self.declare(name, var_ty.clone(), *mutable);
                }
                Stmt::Expr(expr) => {
                    diverges |= self.check_expr(expr, Some(&Ty::Unit))? == Ty::Never;
                }
            }
        }
        let tail_ty = match &mut block.tail {
            Some(tail) => self.check_expr(tail, expected)?,
            None => Ty::Unit,
        };
        Ok(if diverges || tail_ty == Ty::Never {
            Ty::Never
        } else if expected == Some(&Ty::Unit) {
            Ty::Unit
        } else {
            tail_ty
        })
    }

    fn check_expr(&mut self, expr: &mut Expr, expected: Option<&Ty>) -> Result<Ty> {
        let ty = match expr.kind {
            ExprKind::Call { .. } => self.check_call(expr)?,
            ExprKind::Field(..) => self.check_field(expr)?,
            _ => self.check_kind(expr, expected)?,
        };
        expr.ty = ty.clone();
        Ok(ty)
    }

    fn check_args(&mut self, what: &str, params: &[Ty], modes: &[Mode], args: &mut [Expr], span: Span) -> Result<()> {
        if params.len() != args.len() {
            let plural = if params.len() == 1 { "" } else { "s" };
            return err(span, format!("{what} takes {} argument{plural}, but {} were given", params.len(), args.len()));
        }
        let sigil = |mutable: bool| if mutable { "&mut" } else { "&" };
        for ((param, mode), arg) in params.iter().zip(modes).zip(args.iter_mut()) {
            let arg_span = arg.span;
            let wants_mut = *mode == Mode::Mut;
            if *mode == Mode::Own {
                if matches!(arg.kind, ExprKind::Borrow { .. }) {
                    return err(arg_span, "this parameter takes a value, not a borrow; remove the `&`");
                }
                let ty = self.check_expr(arg, Some(param))?;
                self.unify(param, &ty, arg_span)?;
                continue;
            }
            let ExprKind::Borrow { mutable, expr: inner } = &mut arg.kind else {
                return err(arg_span, format!("this parameter is a borrow; write `{}` before the argument", sigil(wants_mut)));
            };
            if *mutable != wants_mut {
                return err(arg_span, format!("this parameter needs `{}`, found `{}`", sigil(wants_mut), sigil(*mutable)));
            }
            let ty = self.check_expr(inner, Some(param))?;
            self.unify(param, &ty, inner.span)?;
            if wants_mut && matches!(inner.kind, ExprKind::Ident(_) | ExprKind::Field(..)) {
                self.check_mutable(inner, "mutably borrow")?;
            }
            arg.ty = ty;
        }
        Ok(())
    }

    fn check_call(&mut self, expr: &mut Expr) -> Result<Ty> {
        let span = expr.span;
        let types = self.types;
        let ExprKind::Call { callee, mut args } = std::mem::replace(&mut expr.kind, ExprKind::Break) else {
            unreachable!()
        };
        match callee.kind {
            ExprKind::Ident(name) => {
                if self.lookup(&name).is_some() {
                    return err(callee.span, format!("`{name}` is a variable, not a function"));
                }
                if name == "print" {
                    if args.len() != 1 {
                        return err(span, format!("`print` takes 1 argument, but {} were given", args.len()));
                    }
                    let mut arg = args.pop().unwrap();
                    if let ExprKind::Borrow { mutable, expr: inner } = &mut arg.kind {
                        let ty = self.check_expr(inner, None)?;
                        if *mutable || ty != Ty::String {
                            return err(arg.span, "`print` takes a value, or `&` followed by a `String`");
                        }
                        arg.ty = ty;
                        expr.kind = ExprKind::Print(Box::new(arg));
                        return Ok(Ty::Unit);
                    }
                    let ty = self.check_expr(&mut arg, None)?;
                    if ty == Ty::String {
                        return err(arg.span, "`print` would consume this `String`; write `print(&...)` to borrow it");
                    }
                    if !matches!(ty, Ty::I32 | Ty::I64 | Ty::F64 | Ty::Bool | Ty::Str | Ty::Never) {
                        return err(arg.span, format!("`print` cannot display a value of type `{ty}`"));
                    }
                    expr.kind = ExprKind::Print(Box::new(arg));
                    return Ok(Ty::Unit);
                }
                let Some(sig) = types.fns.get(&name) else {
                    return err(callee.span, format!("unknown function `{name}`"));
                };
                self.check_args(&format!("function `{name}`"), &sig.params, &sig.modes, &mut args, span)?;
                expr.kind = ExprKind::FnCall { name, args };
                Ok(sig.ret.clone())
            }
            ExprKind::Field(base, variant) => {
                if let ExprKind::Ident(enum_name) = &base.kind {
                    if self.lookup(enum_name).is_none() {
                        if let Some(info) = types.enums.get(enum_name) {
                            let Some(index) = info.variants.iter().position(|(name, _)| name == &variant) else {
                                return err(callee.span, format!("enum `{enum_name}` has no variant `{variant}`"));
                            };
                            let what = format!("variant `{enum_name}.{variant}`");
                            let payload = &info.variants[index].1;
                            self.check_args(&what, payload, &vec![Mode::Own; payload.len()], &mut args, span)?;
                            expr.kind = ExprKind::EnumCtor { enum_name: enum_name.clone(), variant: index, args };
                            return Ok(Ty::Enum(enum_name.clone()));
                        }
                    }
                }
                err(callee.span, "this expression cannot be called; NEXUS v0.1 has no methods")
            }
            _ => err(callee.span, "this expression cannot be called"),
        }
    }

    fn check_field(&mut self, expr: &mut Expr) -> Result<Ty> {
        let span = expr.span;
        let types = self.types;
        let ExprKind::Field(base, field) = &mut expr.kind else { unreachable!() };

        if let ExprKind::Ident(enum_name) = &base.kind {
            if self.lookup(enum_name).is_none() {
                if let Some(info) = types.enums.get(enum_name) {
                    let Some(index) = info.variants.iter().position(|(name, _)| name == field) else {
                        return err(span, format!("enum `{enum_name}` has no variant `{field}`"));
                    };
                    let count = info.variants[index].1.len();
                    if count != 0 {
                        let plural = if count == 1 { "" } else { "s" };
                        return err(span, format!("variant `{enum_name}.{field}` needs {count} value{plural}"));
                    }
                    let enum_name = enum_name.clone();
                    expr.kind = ExprKind::EnumCtor { enum_name: enum_name.clone(), variant: index, args: Vec::new() };
                    return Ok(Ty::Enum(enum_name));
                }
            }
        }

        let base_ty = self.check_expr(base, None)?;
        let Ty::Struct(struct_name) = &base_ty else {
            return err(span, format!("type `{base_ty}` has no field `{field}`"));
        };
        match types.structs[struct_name].fields.iter().find(|(name, _)| name == field) {
            Some((_, ty)) => Ok(ty.clone()),
            None => err(span, format!("struct `{struct_name}` has no field `{field}`")),
        }
    }

    fn check_kind(&mut self, expr: &mut Expr, expected: Option<&Ty>) -> Result<Ty> {
        let span = expr.span;
        let types = self.types;
        match &mut expr.kind {
            ExprKind::Int(value) => {
                let ty = if expected == Some(&Ty::I64) { Ty::I64 } else { Ty::I32 };
                let (min, max) = if ty == Ty::I64 { (i64::MIN as i128, i64::MAX as i128) } else { (i32::MIN as i128, i32::MAX as i128) };
                if *value < min || *value > max {
                    return err(span, format!("integer literal `{value}` does not fit in `{ty}`"));
                }
                Ok(ty)
            }
            ExprKind::Float(_) => Ok(Ty::F64),
            ExprKind::Bool(_) => Ok(Ty::Bool),
            ExprKind::Str(_) => Ok(Ty::Str),
            ExprKind::Ident(name) => match self.lookup(name) {
                Some((ty, _, _)) => Ok(ty.clone()),
                None if types.fns.contains_key(name.as_str()) || name == "print" => {
                    err(span, format!("`{name}` is a function; call it with `{name}(...)`"))
                }
                None if types.structs.contains_key(name.as_str()) || types.enums.contains_key(name.as_str()) => {
                    err(span, format!("`{name}` is a type, not a value"))
                }
                None => err(span, format!("unknown variable `{name}`")),
            },
            ExprKind::Unary(op, operand) => match op {
                UnOp::Neg => {
                    let ty = self.check_expr(operand, expected.filter(|ty| ty.is_numeric()))?;
                    if !ty.is_numeric() && ty != Ty::Never {
                        return err(span, format!("operator `-` cannot be used with `{ty}`"));
                    }
                    Ok(ty)
                }
                UnOp::Not => {
                    let ty = self.check_expr(operand, None)?;
                    self.unify(&Ty::Bool, &ty, operand.span)?;
                    Ok(Ty::Bool)
                }
            },
            ExprKind::Binary(op, lhs, rhs) => {
                let op = *op;
                if matches!(op, BinOp::And | BinOp::Or) {
                    for side in [lhs, rhs] {
                        let ty = self.check_expr(side, None)?;
                        self.unify(&Ty::Bool, &ty, side.span)?;
                    }
                    return Ok(Ty::Bool);
                }
                let hint = if op.is_arith() { expected.filter(|ty| ty.is_numeric()) } else { None };
                // An integer literal takes its type from the other operand.
                let (lt, rt) = if is_untyped_int(lhs) && !is_untyped_int(rhs) {
                    let rt = self.check_expr(rhs, hint)?;
                    (self.check_expr(lhs, Some(&rt))?, rt)
                } else {
                    let lt = self.check_expr(lhs, hint)?;
                    let rt = self.check_expr(rhs, Some(&lt))?;
                    (lt, rt)
                };
                if lt != Ty::Never && rt != Ty::Never && lt != rt {
                    return err(span, format!("operator `{}` needs both sides to have the same type, found `{lt}` and `{rt}`", op.symbol()));
                }
                let operand = if lt == Ty::Never { rt } else { lt };
                let allowed = match op {
                    BinOp::Eq | BinOp::Ne => operand.is_numeric() || operand == Ty::Bool,
                    _ => operand.is_numeric(),
                };
                if !allowed && operand != Ty::Never {
                    return err(span, format!("operator `{}` cannot be used with `{operand}`", op.symbol()));
                }
                Ok(if op.is_arith() { operand } else { Ty::Bool })
            }
            ExprKind::Borrow { .. } => err(span, "a borrow (`&`) can only be written as a function argument"),
            ExprKind::Cast(operand, target) => {
                let target = self.resolve(target)?;
                let from = self.check_expr(operand, Some(&target))?;
                if (from.is_numeric() || from == Ty::Never) && target.is_numeric() {
                    Ok(target)
                } else {
                    err(span, format!("cannot cast `{from}` to `{target}`"))
                }
            }
            ExprKind::StructLit { name, fields } => {
                let Some(info) = types.structs.get(name.as_str()) else {
                    return err(span, format!("unknown struct `{name}`"));
                };
                let mut seen = HashSet::new();
                for (field, value, field_span) in fields.iter_mut() {
                    let Some((_, field_ty)) = info.fields.iter().find(|(declared, _)| declared == field) else {
                        return err(*field_span, format!("struct `{name}` has no field `{field}`"));
                    };
                    if !seen.insert(field.clone()) {
                        return err(*field_span, format!("field `{field}` is set more than once"));
                    }
                    let ty = self.check_expr(value, Some(field_ty))?;
                    self.unify(field_ty, &ty, value.span)?;
                }
                if let Some((missing, _)) = info.fields.iter().find(|(declared, _)| !seen.contains(declared)) {
                    return err(span, format!("missing field `{missing}` in `{name}`"));
                }
                Ok(Ty::Struct(name.clone()))
            }
            ExprKind::If { cond, then, els } => {
                let cond_ty = self.check_expr(cond, None)?;
                self.unify(&Ty::Bool, &cond_ty, cond.span)?;
                let Some(els) = els else {
                    self.check_block(then, Some(&Ty::Unit))?;
                    return Ok(Ty::Unit);
                };
                let then_ty = self.check_block(then, expected)?;
                let else_ty = self.check_expr(els, expected.or(Some(&then_ty)).filter(|ty| **ty != Ty::Never))?;
                if then_ty == Ty::Never {
                    return Ok(else_ty);
                }
                if else_ty != Ty::Never && else_ty != then_ty {
                    return err(els.span, format!("`if` and `else` have different types: `{then_ty}` and `{else_ty}`"));
                }
                Ok(then_ty)
            }
            ExprKind::While { cond, body } => {
                let cond_ty = self.check_expr(cond, None)?;
                self.unify(&Ty::Bool, &cond_ty, cond.span)?;
                self.loops.push(false);
                let result = self.check_block(body, Some(&Ty::Unit));
                self.loops.pop();
                result?;
                Ok(Ty::Unit)
            }
            ExprKind::Loop { body } => {
                self.loops.push(false);
                let result = self.check_block(body, Some(&Ty::Unit));
                let has_break = self.loops.pop().unwrap();
                result?;
                Ok(if has_break { Ty::Unit } else { Ty::Never })
            }
            ExprKind::Break | ExprKind::Continue => {
                let word = if matches!(expr.kind, ExprKind::Break) { "break" } else { "continue" };
                match self.loops.last_mut() {
                    None => err(span, format!("`{word}` outside of a loop")),
                    Some(has_break) => {
                        *has_break |= word == "break";
                        Ok(Ty::Never)
                    }
                }
            }
            ExprKind::Return(value) => {
                let ret = self.ret.clone();
                match value {
                    Some(value) => {
                        let ty = self.check_expr(value, Some(&ret))?;
                        self.unify(&ret, &ty, value.span)?;
                    }
                    None if ret != Ty::Unit => return err(span, format!("`return` needs a value of type `{ret}`")),
                    None => {}
                }
                Ok(Ty::Never)
            }
            ExprKind::Block(block) => self.check_block(block, expected),
            ExprKind::Assign { op, target, value } => {
                let target_ty = self.check_expr(target, None)?;
                self.check_mutable(target, "assign to")?;
                let value_ty = self.check_expr(value, Some(&target_ty))?;
                self.unify(&target_ty, &value_ty, value.span)?;
                if let Some(op) = op {
                    if !target_ty.is_numeric() {
                        return err(span, format!("operator `{}=` cannot be used with `{target_ty}`", op.symbol()));
                    }
                }
                Ok(Ty::Unit)
            }
            ExprKind::Match { scrutinee, arms } => {
                let scrutinee_ty = self.check_expr(scrutinee, None)?;
                self.check_match(&scrutinee_ty, arms, expected, span)
            }
            ExprKind::Call { .. }
            | ExprKind::Field(..)
            | ExprKind::FnCall { .. }
            | ExprKind::Print(_)
            | ExprKind::EnumCtor { .. } => unreachable!("handled before check_kind"),
        }
    }

    /// A place can be written to if it is a `let mut` variable, a `&mut`
    /// parameter, or a field of one. `verb` is "assign to" or "mutably borrow".
    fn check_mutable(&self, target: &Expr, verb: &str) -> Result<()> {
        match &target.kind {
            ExprKind::Ident(name) => match self.lookup(name) {
                Some((_, true, _)) | Some((_, _, Mode::Mut)) => Ok(()),
                Some((_, _, Mode::Shared)) => err(
                    target.span,
                    format!("cannot {verb} `{name}` because it is a `&` borrow; the parameter must be `&mut`"),
                ),
                _ => err(target.span, format!("cannot {verb} `{name}` because it is not declared with `let mut`")),
            },
            ExprKind::Field(base, _) => self.check_mutable(base, verb),
            _ => err(target.span, format!("cannot {verb} this expression")),
        }
    }

    fn check_match(&mut self, scrutinee: &Ty, arms: &mut [Arm], expected: Option<&Ty>, span: Span) -> Result<Ty> {
        let types = self.types;
        let discard = expected == Some(&Ty::Unit);
        let mut result: Option<Ty> = None;
        let mut catch_all = false;
        let mut seen_variants = HashSet::new();
        let mut seen_ints = HashSet::new();
        let mut seen_bools = HashSet::new();

        for arm in arms.iter_mut() {
            if catch_all {
                return err(arm.span, "unreachable pattern: an earlier arm already matches everything");
            }
            self.scopes.push(HashMap::new());
            let duplicate = match &mut arm.pat {
                Pattern::Wildcard => {
                    catch_all = true;
                    false
                }
                Pattern::Binding(name) => {
                    catch_all = true;
                    self.declare(name, scrutinee.clone(), false);
                    false
                }
                Pattern::Int(value) => {
                    let (min, max) = match scrutinee {
                        Ty::I32 => (i32::MIN as i128, i32::MAX as i128),
                        Ty::I64 => (i64::MIN as i128, i64::MAX as i128),
                        other => return err(arm.span, format!("an integer pattern cannot match a value of type `{other}`")),
                    };
                    if *value < min || *value > max {
                        return err(arm.span, format!("integer pattern `{value}` does not fit in `{scrutinee}`"));
                    }
                    !seen_ints.insert(*value)
                }
                Pattern::Bool(value) => {
                    if scrutinee != &Ty::Bool {
                        return err(arm.span, format!("a `bool` pattern cannot match a value of type `{scrutinee}`"));
                    }
                    !seen_bools.insert(*value)
                }
                Pattern::Variant { enum_name, variant, bindings, index } => {
                    if scrutinee != &Ty::Enum(enum_name.clone()) {
                        return err(arm.span, format!("pattern `{enum_name}.{variant}` cannot match a value of type `{scrutinee}`"));
                    }
                    let info = &types.enums[enum_name.as_str()];
                    let Some(found) = info.variants.iter().position(|(name, _)| name == variant) else {
                        return err(arm.span, format!("enum `{enum_name}` has no variant `{variant}`"));
                    };
                    let payload = &info.variants[found].1;
                    if payload.len() != bindings.len() {
                        let plural = if payload.len() == 1 { "" } else { "s" };
                        return err(
                            arm.span,
                            format!("variant `{enum_name}.{variant}` has {} value{plural}, but the pattern names {}", payload.len(), bindings.len()),
                        );
                    }
                    *index = found;
                    for (binding, ty) in bindings.iter().zip(payload) {
                        if let Some(name) = binding {
                            self.declare(name, ty.clone(), false);
                        }
                    }
                    !seen_variants.insert(found)
                }
            };
            if duplicate {
                self.scopes.pop();
                return err(arm.span, "unreachable pattern: an earlier arm already matches this value");
            }

            let hint = if discard { Some(&Ty::Unit) } else { expected.or(result.as_ref()) };
            let body = self.check_expr(&mut arm.body, hint);
            self.scopes.pop();
            let body_ty = body?;
            if discard || body_ty == Ty::Never {
                continue;
            }
            match &result {
                None => result = Some(body_ty),
                Some(first) if first != &body_ty => {
                    return err(arm.body.span, format!("match arms have different types: `{first}` and `{body_ty}`"));
                }
                Some(_) => {}
            }
        }

        if !catch_all {
            match scrutinee {
                Ty::Enum(name) => {
                    let info = &types.enums[name.as_str()];
                    if let Some((missing, _)) = info.variants.iter().enumerate().find(|(i, _)| !seen_variants.contains(i)) {
                        return err(span, format!("non-exhaustive match: `{name}.{}` is not covered", info.variants[missing].0));
                    }
                }
                Ty::Bool if seen_bools.len() == 2 => {}
                Ty::Bool => {
                    let missing = if seen_bools.contains(&true) { "false" } else { "true" };
                    return err(span, format!("non-exhaustive match: `{missing}` is not covered"));
                }
                Ty::Never => {}
                _ => return err(span, format!("non-exhaustive match: a value of type `{scrutinee}` needs a `_` arm")),
            }
        }

        Ok(match result {
            Some(ty) => ty,
            None if discard || arms.is_empty() => Ty::Unit,
            None => Ty::Never,
        })
    }
}

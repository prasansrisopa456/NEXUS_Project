//! NEXUS IR (NIR): a typed control-flow graph.
//!
//! Each function is a list of typed locals and basic blocks. Expressions
//! are flattened into assignments to places, and control flow is explicit.
//! Integer `add`, `sub`, `mul`, `div`, `rem`, `neg` and narrowing casts trap
//! on overflow. Later milestones run ownership analysis on this form.

use crate::ast::{BinOp, Ty, UnOp};
use crate::check::Types;
use std::fmt;

pub type LocalId = usize;
pub type BlockId = usize;

pub struct Module {
    pub functions: Vec<Function>,
}

pub struct Local {
    /// Source name; empty for compiler temporaries.
    pub name: String,
    pub ty: Ty,
}

pub struct Function {
    pub name: String,
    /// The first `params` locals are the parameters.
    pub params: usize,
    pub ret: Ty,
    pub locals: Vec<Local>,
    /// Block 0 is the entry block.
    pub blocks: Vec<Block>,
}

pub struct Block {
    pub stmts: Vec<Stmt>,
    pub term: Terminator,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Proj {
    /// Field of a struct, by declaration index.
    Field(usize),
    /// Payload value of an enum variant. Valid only when the enum holds
    /// that variant.
    Payload { variant: usize, index: usize },
}

/// A storage location: a local, or a part of one.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub local: LocalId,
    pub path: Vec<Proj>,
}

impl Place {
    pub fn local(local: LocalId) -> Place {
        Place { local, path: Vec::new() }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Operand {
    Copy(Place),
    Int(i128, Ty),
    Float(f64),
    Bool(bool),
    Str(String),
}

pub enum Rvalue {
    Use(Operand),
    Unary(UnOp, Operand),
    Binary(BinOp, Operand, Operand),
    Cast(Operand, Ty),
    /// Struct value; operands are in field declaration order.
    Struct(String, Vec<Operand>),
    Enum { name: String, variant: usize, args: Vec<Operand> },
    /// Variant index of an enum value, as `i32`.
    Tag(Place),
    Call(String, Vec<Operand>),
}

pub enum StmtKind {
    Assign(Place, Rvalue),
    /// Call to a function that returns nothing.
    Call(String, Vec<Operand>),
    Print(Operand),
}

pub struct Stmt {
    pub kind: StmtKind,
    /// Source line, reported when the statement traps.
    pub line: usize,
}

pub enum Terminator {
    Goto(BlockId),
    Branch { cond: Operand, then: BlockId, els: BlockId },
    Switch { value: Operand, cases: Vec<(i128, BlockId)>, default: BlockId },
    Return(Option<Operand>),
    Unreachable,
}

impl Terminator {
    pub fn successors(&self) -> Vec<BlockId> {
        match self {
            Terminator::Goto(target) => vec![*target],
            Terminator::Branch { then, els, .. } => vec![*then, *els],
            Terminator::Switch { cases, default, .. } => {
                cases.iter().map(|(_, target)| *target).chain([*default]).collect()
            }
            Terminator::Return(_) | Terminator::Unreachable => Vec::new(),
        }
    }
}

impl Function {
    pub fn place_ty(&self, types: &Types, place: &Place) -> Result<Ty, String> {
        let local = self.locals.get(place.local).ok_or_else(|| format!("unknown local _{}", place.local))?;
        let mut ty = local.ty.clone();
        for proj in &place.path {
            let next = match (proj, &ty) {
                (Proj::Field(index), Ty::Struct(name)) => {
                    types.structs.get(name).and_then(|info| info.fields.get(*index)).map(|(_, ty)| ty.clone())
                }
                (Proj::Payload { variant, index }, Ty::Enum(name)) => types
                    .enums
                    .get(name)
                    .and_then(|info| info.variants.get(*variant))
                    .and_then(|(_, payload)| payload.get(*index))
                    .cloned(),
                _ => None,
            };
            ty = next.ok_or_else(|| format!("projection in `{place}` does not apply to `{ty}`"))?;
        }
        Ok(ty)
    }

    pub fn operand_ty(&self, types: &Types, operand: &Operand) -> Result<Ty, String> {
        match operand {
            Operand::Copy(place) => self.place_ty(types, place),
            Operand::Int(_, ty) => Ok(ty.clone()),
            Operand::Float(_) => Ok(Ty::F64),
            Operand::Bool(_) => Ok(Ty::Bool),
            Operand::Str(_) => Ok(Ty::Str),
        }
    }
}

// ---- text form, printed by `nexus emit-ir` ----

fn list<T: fmt::Display>(items: &[T]) -> String {
    items.iter().map(|item| item.to_string()).collect::<Vec<_>>().join(", ")
}

impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "_{}", self.local)?;
        for proj in &self.path {
            match proj {
                Proj::Field(index) => write!(f, ".{index}")?,
                Proj::Payload { variant, index } => write!(f, ".<{variant}>.{index}")?,
            }
        }
        Ok(())
    }
}

impl fmt::Display for Operand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Operand::Copy(place) => write!(f, "{place}"),
            Operand::Int(value, ty) => write!(f, "{value}_{ty}"),
            Operand::Float(value) => write!(f, "{value:?}"),
            Operand::Bool(value) => write!(f, "{value}"),
            Operand::Str(text) => write!(f, "{text:?}"),
        }
    }
}

fn binary_name(op: BinOp) -> &'static str {
    match op {
        BinOp::Add => "add",
        BinOp::Sub => "sub",
        BinOp::Mul => "mul",
        BinOp::Div => "div",
        BinOp::Rem => "rem",
        BinOp::Eq => "eq",
        BinOp::Ne => "ne",
        BinOp::Lt => "lt",
        BinOp::Le => "le",
        BinOp::Gt => "gt",
        BinOp::Ge => "ge",
        BinOp::And => "and",
        BinOp::Or => "or",
    }
}

impl fmt::Display for Rvalue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Rvalue::Use(operand) => write!(f, "{operand}"),
            Rvalue::Unary(UnOp::Neg, operand) => write!(f, "neg {operand}"),
            Rvalue::Unary(UnOp::Not, operand) => write!(f, "not {operand}"),
            Rvalue::Binary(op, a, b) => write!(f, "{} {a}, {b}", binary_name(*op)),
            Rvalue::Cast(operand, ty) => write!(f, "cast {operand} as {ty}"),
            Rvalue::Struct(name, fields) => write!(f, "{name} {{ {} }}", list(fields)),
            Rvalue::Enum { name, variant, args } => write!(f, "{name}.<{variant}>({})", list(args)),
            Rvalue::Tag(place) => write!(f, "tag {place}"),
            Rvalue::Call(name, args) => write!(f, "call {name}({})", list(args)),
        }
    }
}

impl fmt::Display for Terminator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Terminator::Goto(target) => write!(f, "goto bb{target}"),
            Terminator::Branch { cond, then, els } => write!(f, "branch {cond}, bb{then}, bb{els}"),
            Terminator::Switch { value, cases, default } => {
                write!(f, "switch {value} [")?;
                for (case, target) in cases {
                    write!(f, "{case} => bb{target}, ")?;
                }
                write!(f, "_ => bb{default}]")
            }
            Terminator::Return(Some(value)) => write!(f, "return {value}"),
            Terminator::Return(None) => write!(f, "return"),
            Terminator::Unreachable => write!(f, "unreachable"),
        }
    }
}

impl fmt::Display for Function {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let params: Vec<String> = (0..self.params).map(|i| format!("_{i}: {}", self.locals[i].ty)).collect();
        writeln!(f, "fn {}({}) -> {} {{", self.name, params.join(", "), self.ret)?;
        for (i, local) in self.locals.iter().enumerate() {
            let note = if local.name.is_empty() { String::new() } else { format!("  // {}", local.name) };
            writeln!(f, "    let _{i}: {}{note}", local.ty)?;
        }
        for (i, block) in self.blocks.iter().enumerate() {
            writeln!(f, "  bb{i}:")?;
            for stmt in &block.stmts {
                match &stmt.kind {
                    StmtKind::Assign(place, rvalue) => writeln!(f, "    {place} = {rvalue}")?,
                    StmtKind::Call(name, args) => writeln!(f, "    call {name}({})", list(args))?,
                    StmtKind::Print(operand) => writeln!(f, "    print {operand}")?,
                }
            }
            writeln!(f, "    {}", block.term)?;
        }
        writeln!(f, "}}")
    }
}

impl fmt::Display for Module {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, function) in self.functions.iter().enumerate() {
            if i > 0 {
                writeln!(f)?;
            }
            write!(f, "{function}")?;
        }
        Ok(())
    }
}

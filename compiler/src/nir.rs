//! NEXUS IR (NIR): a typed control-flow graph.
//!
//! Each function is a list of typed locals and basic blocks. Expressions
//! are flattened into assignments to places, and control flow is explicit.
//! Integer `add`, `sub`, `mul`, `div`, `rem`, `neg` and narrowing casts trap
//! on overflow.
//!
//! Values that own memory are used with `move`, and lowering places a
//! `drop` for every such local where its scope ends. The ownership pass
//! (`own.rs`) then checks every use and removes the drops of values that
//! have been moved away.

use crate::ast::{BinOp, Mode, Ty, UnOp};
use crate::check::Types;
use crate::diag::Span;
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
    /// True for a `&` or `&mut` parameter: the local holds the address of a
    /// value owned by the caller, and places rooted at it refer to that value.
    /// True also for a local that holds the borrow a call returned: the
    /// call is assigned to the local, which stores the address.
    pub by_ref: bool,
}

pub struct Function {
    pub name: String,
    /// The first `params` locals are the parameters.
    pub params: usize,
    pub ret: Ty,
    /// `Shared` or `Mut` if the function returns a borrow: its `return`
    /// then has a borrow of a place as its operand.
    pub ret_mode: Mode,
    pub locals: Vec<Local>,
    /// Block 0 is the entry block.
    pub blocks: Vec<Block>,
    /// Filled by `own.rs`; empty before it has run.
    pub cleanups: Cleanups,
}

/// What a function holds at each point where it can fail, which is what
/// has to be dropped if it does (`docs/26-failure-isolation.md`). A set
/// lists no value twice, and none that is not held, the value of the
/// latest local first.
///
/// A set is a number. 0 is the empty set, and set `n` is the value of
/// `nodes[n - 1]` followed by the set that the node names. Sets with the
/// same end share it, so that they take room, and later code, in
/// proportion to the statements and not to the statements times the
/// values.
#[derive(Default)]
pub struct Cleanups {
    pub nodes: Vec<(Place, usize)>,
    /// For each block, for each of its statements.
    pub stmts: Vec<Vec<Held>>,
    /// For each block, the set while the operand of its terminator is
    /// worked out.
    pub terms: Vec<usize>,
}

impl Cleanups {
    /// The values of a set, in the order they are dropped.
    pub fn places(&self, set: usize) -> impl Iterator<Item = &Place> {
        let node = |set: usize| set.checked_sub(1).map(|n| &self.nodes[n]);
        std::iter::successors(node(set), move |(_, rest)| node(*rest)).map(|(place, _)| place)
    }
}

/// The sets of one statement.
#[derive(Clone, Copy)]
pub struct Held {
    /// While places and operands are worked out, which checks indexes,
    /// handles, parts and arithmetic. A value that the statement moves
    /// is still here.
    pub before: usize,
    /// While what the statement calls runs. A value that was moved into
    /// the call is the callee's, and is not here.
    pub during: usize,
}

pub struct Block {
    pub stmts: Vec<Stmt>,
    pub term: Terminator,
    pub term_span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Proj {
    /// Field of a struct, by declaration index.
    Field(usize),
    /// Payload value of an enum variant. Valid only when the enum holds
    /// that variant.
    Payload { variant: usize, index: usize },
    /// Element of a list. The local holds the index, an `i32`; an index
    /// out of range traps when the place is used.
    Index(LocalId),
    /// The value that a `Shared<T>` points to.
    Deref,
    /// A part of a `String`, a `str` or a list: the bytes or elements
    /// from the first index up to the second, or up to the end. The
    /// locals hold the indexes, as `i32`; a part out of range traps when
    /// the place is used. A place with a part in it is never written
    /// to, and the part itself is only borrowed with `&`.
    Range(LocalId, Option<LocalId>),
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
    /// Reads a value whose type needs no drop.
    Copy(Place),
    /// Takes a value that owns memory; the source may not be used again.
    Move(Place),
    /// Address of a place, passed to a `&` or `&mut` parameter.
    Borrow(Place, bool),
    /// The function with this name, as a value.
    Fn(String),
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
    /// For a local that holds the borrow a call returned as
    /// `Option<&T>`: 0 if the borrow is there, 1 if it is not, as the
    /// variants of `Option` are numbered.
    Present(LocalId),
    Call(String, Vec<Operand>),
}

pub enum StmtKind {
    Assign(Place, Rvalue),
    /// Call to a function that returns nothing.
    Call(String, Vec<Operand>),
    Print(Operand),
    /// Destroys the value in a place, releasing the memory it owns.
    Drop(Place),
    /// Records that a local has been taken apart by a pattern and no longer
    /// holds a value. Generates no code.
    MarkMoved(Place),
}

/// A statement in file `n` of the program has the line number
/// `n * LINES_PER_FILE + line`, so that a run-time error can name the file.
pub const LINES_PER_FILE: usize = 1_000_000;

pub struct Stmt {
    pub kind: StmtKind,
    /// Source line, reported when the statement traps.
    pub line: usize,
    pub span: Span,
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

impl Terminator {
    /// Rewrites every jump target.
    pub fn retarget(&mut self, map: impl Fn(BlockId) -> BlockId) {
        match self {
            Terminator::Goto(target) => *target = map(*target),
            Terminator::Branch { then, els, .. } => {
                *then = map(*then);
                *els = map(*els);
            }
            Terminator::Switch { cases, default, .. } => {
                for (_, target) in cases.iter_mut() {
                    *target = map(*target);
                }
                *default = map(*default);
            }
            Terminator::Return(_) | Terminator::Unreachable => {}
        }
    }

    pub fn operand(&self) -> Option<&Operand> {
        match self {
            Terminator::Branch { cond: operand, .. } | Terminator::Switch { value: operand, .. } => Some(operand),
            Terminator::Return(operand) => operand.as_ref(),
            Terminator::Goto(_) | Terminator::Unreachable => None,
        }
    }
}

impl Rvalue {
    pub fn operands(&self) -> Vec<&Operand> {
        match self {
            Rvalue::Use(a) | Rvalue::Unary(_, a) | Rvalue::Cast(a, _) => vec![a],
            Rvalue::Binary(_, a, b) => vec![a, b],
            Rvalue::Struct(_, args) | Rvalue::Enum { args, .. } | Rvalue::Call(_, args) => args.iter().collect(),
            Rvalue::Tag(_) | Rvalue::Present(_) => Vec::new(),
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
                (Proj::Index(index), Ty::List(element)) => {
                    self.locals.get(*index).filter(|local| local.ty == Ty::I32).map(|_| (**element).clone())
                }
                (Proj::Deref, Ty::Shared(element)) => Some((**element).clone()),
                (Proj::Range(start, end), Ty::String | Ty::Str | Ty::List(_)) => {
                    let is_index = |local: &LocalId| self.locals.get(*local).is_some_and(|local| local.ty == Ty::I32);
                    // A part of a `str` is read as a `String`.
                    let part = if ty == Ty::Str { Ty::String } else { ty.clone() };
                    (is_index(start) && end.iter().all(is_index)).then_some(part)
                }
                (Proj::Index(index), Ty::Arena(element)) => {
                    self.locals.get(*index).filter(|local| local.ty == Ty::Handle(element.clone())).map(|_| (**element).clone())
                }
                _ => None,
            };
            ty = next.ok_or_else(|| format!("projection in `{place}` does not apply to `{ty}`"))?;
        }
        Ok(ty)
    }

    pub fn operand_ty(&self, types: &Types, operand: &Operand) -> Result<Ty, String> {
        match operand {
            Operand::Copy(place) | Operand::Move(place) | Operand::Borrow(place, _) => self.place_ty(types, place),
            Operand::Fn(name) => {
                let sig = types.fns.get(name).ok_or_else(|| format!("unknown function `{name}`"))?;
                Ok(Ty::Fn(sig.modes.iter().copied().zip(sig.params.iter().cloned()).collect(), Box::new(sig.ret.clone())))
            }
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
                Proj::Index(local) => write!(f, "[_{local}]")?,
                Proj::Deref => write!(f, ".*")?,
                Proj::Range(start, Some(end)) => write!(f, "[_{start}.._{end}]")?,
                Proj::Range(start, None) => write!(f, "[_{start}..]")?,
            }
        }
        Ok(())
    }
}

impl fmt::Display for Operand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Operand::Copy(place) => write!(f, "{place}"),
            Operand::Move(place) => write!(f, "move {place}"),
            Operand::Borrow(place, false) => write!(f, "&{place}"),
            Operand::Borrow(place, true) => write!(f, "&mut {place}"),
            Operand::Fn(name) => write!(f, "fn {name}"),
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
        BinOp::WrapAdd => "wrap_add",
        BinOp::WrapSub => "wrap_sub",
        BinOp::WrapMul => "wrap_mul",
        BinOp::BitAnd => "bit_and",
        BinOp::BitOr => "bit_or",
        BinOp::BitXor => "bit_xor",
        BinOp::Shl => "shl",
        BinOp::Shr => "shr",
        BinOp::Ushr => "ushr",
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
            Rvalue::Present(local) => write!(f, "present _{local}"),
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
        let shown = |local: &Local| format!("{}{}", if local.by_ref { "&" } else { "" }, local.ty);
        let params: Vec<String> = (0..self.params).map(|i| format!("_{i}: {}", shown(&self.locals[i]))).collect();
        let borrow = match self.ret_mode {
            Mode::Own => "",
            Mode::Shared => "&",
            Mode::Mut => "&mut ",
        };
        writeln!(f, "fn {}({}) -> {borrow}{} {{", self.name, params.join(", "), self.ret)?;
        for (i, local) in self.locals.iter().enumerate() {
            let note = if local.name.is_empty() { String::new() } else { format!("  // {}", local.name) };
            writeln!(f, "    let _{i}: {}{note}", shown(local))?;
        }
        for (i, block) in self.blocks.iter().enumerate() {
            writeln!(f, "  bb{i}:")?;
            for stmt in &block.stmts {
                match &stmt.kind {
                    StmtKind::Assign(place, rvalue) => writeln!(f, "    {place} = {rvalue}")?,
                    StmtKind::Call(name, args) => writeln!(f, "    call {name}({})", list(args))?,
                    StmtKind::Print(operand) => writeln!(f, "    print {operand}")?,
                    StmtKind::Drop(place) => writeln!(f, "    drop {place}")?,
                    StmtKind::MarkMoved(place) => writeln!(f, "    moved {place}")?,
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

//! Syntax tree. The type checker fills in `ty` fields and rewrites a few
//! nodes (`Call`, `Field`) into their resolved forms.

use crate::diag::Span;
use std::fmt;

#[derive(Clone, Debug, PartialEq)]
pub enum Ty {
    I32,
    I64,
    F64,
    Bool,
    Str,
    /// Owned, growable, heap-allocated text.
    String,
    Unit,
    /// Type of an expression that never produces a value (`return`, `break`).
    Never,
    Struct(String),
    Enum(String),
    /// Growable sequence of values on the heap, written `List<T>`.
    List(Box<Ty>),
    /// A region that owns values of one type, written `Arena<T>`. A value
    /// in it is named by a handle, not by a borrow.
    Arena(Box<Ty>),
    /// A value on the heap with a count of its owners, written
    /// `Shared<T>`. A clone is another owner of the same value, which is
    /// destroyed with its last owner. The value cannot be changed.
    Shared(Box<Ty>),
    /// `Bound<fn(i32) -> i32>`: a function together with a value that it
    /// gets as its first argument, a borrow of its state. The type is
    /// that of the function without the state. A clone is another owner
    /// of the same function and state, and the state cannot be changed.
    Bound(Box<Ty>),
    /// An address for C code, written `Ptr`. NEXUS code cannot read
    /// what it points to.
    Ptr,
    /// A function of the program as a value, written `fn(i32, &String) -> bool`.
    /// It is the address of the function: it is copied freely, owns
    /// nothing, and holds no values of its own.
    Fn(Vec<(Mode, Ty)>, Box<Ty>),
    /// The name of a value in an `Arena<T>`, written `Handle<T>`. It is
    /// copied freely and owns nothing; using it is checked when the
    /// program runs.
    Handle(Box<Ty>),
    /// A type parameter of a generic function that is checked on its own,
    /// before any type is substituted for it.
    Param(String),
    /// Not yet checked.
    Unknown,
}

impl Ty {
    pub fn is_int(&self) -> bool {
        matches!(self, Ty::I32 | Ty::I64)
    }

    pub fn is_numeric(&self) -> bool {
        matches!(self, Ty::I32 | Ty::I64 | Ty::F64)
    }

    /// True if a value of this type occupies storage.
    pub fn has_value(&self) -> bool {
        !matches!(self, Ty::Unit | Ty::Never | Ty::Unknown)
    }
}

impl fmt::Display for Ty {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Ty::I32 => write!(f, "i32"),
            Ty::I64 => write!(f, "i64"),
            Ty::F64 => write!(f, "f64"),
            Ty::Bool => write!(f, "bool"),
            Ty::Str => write!(f, "str"),
            Ty::Ptr => write!(f, "Ptr"),
            Ty::String => write!(f, "String"),
            Ty::Unit => write!(f, "()"),
            Ty::Never => write!(f, "!"),
            Ty::Struct(name) | Ty::Enum(name) | Ty::Param(name) => write!(f, "{name}"),
            Ty::List(element) => write!(f, "List<{element}>"),
            Ty::Arena(element) => write!(f, "Arena<{element}>"),
            Ty::Handle(element) => write!(f, "Handle<{element}>"),
            Ty::Shared(element) => write!(f, "Shared<{element}>"),
            Ty::Bound(function) => write!(f, "Bound<{function}>"),
            Ty::Fn(params, ret) => {
                let params: Vec<String> = params
                    .iter()
                    .map(|(mode, ty)| match mode {
                        Mode::Own => ty.to_string(),
                        Mode::Shared => format!("&{ty}"),
                        Mode::Mut => format!("&mut {ty}"),
                    })
                    .collect();
                write!(f, "fn({})", params.join(", "))?;
                if **ret != Ty::Unit {
                    write!(f, " -> {ret}")?;
                }
                Ok(())
            }
            Ty::Unknown => write!(f, "?"),
        }
    }
}

#[derive(Clone, Debug)]
pub enum TypeExpr {
    /// A type name with its type arguments, as in `Option<i32>`.
    Named(String, Vec<TypeExpr>, Span),
    /// The type of a function value: `fn(i32, &String) -> bool`.
    Fn(Vec<(Mode, TypeExpr)>, Option<Box<TypeExpr>>, Span),
    Unit(Span),
}

impl TypeExpr {
    pub fn span(&self) -> Span {
        match self {
            TypeExpr::Named(_, _, span) | TypeExpr::Fn(_, _, span) | TypeExpr::Unit(span) => *span,
        }
    }
}

/// A whole program: the items of the main file and of every module it
/// imports, directly or not.
#[derive(Clone, Debug, Default)]
pub struct Program {
    pub items: Vec<Item>,
    /// The `import` lines of one file, as parsed.
    pub imports: Vec<Import>,
    /// One entry per source file; the main file is first.
    pub modules: Vec<Module>,
}

/// `import a.b`: the module in the file `a/b.nx`.
#[derive(Clone, Debug)]
pub struct Import {
    pub path: String,
    /// The name after `as`, if the import gives the module another name.
    pub alias: Option<String>,
    /// `pub import`: the module's exports are passed on.
    pub public: bool,
    /// `import "a/b"`: the path of a package, and of a file of it.
    pub quoted: bool,
    pub span: Span,
}

/// An import of one file, with the imported module found.
#[derive(Clone, Debug)]
pub struct ImportRef {
    /// Index of the imported module.
    pub module: usize,
    /// The name written before a dot to say which module a name is from.
    pub qualifier: String,
    pub public: bool,
    pub span: Span,
}

#[derive(Clone, Debug, Default)]
pub struct Module {
    /// Dotted name, as written in `import`; empty for the main file.
    pub name: String,
    /// The name as messages show it: the path, for a module of another
    /// package.
    pub shown: String,
    /// The modules this one imports.
    pub imports: Vec<ImportRef>,
    /// True for a module of the standard library.
    pub standard: bool,
}

#[derive(Clone, Debug)]
pub enum Item {
    Fn(FnDecl),
    Struct(StructDecl),
    Enum(EnumDecl),
    Trait(TraitDecl),
    Impl(ImplDecl),
    Extern(ExternDecl),
    Const(ConstDecl),
}

/// `extern fn name(...) -> ...`: a function written in C. `links` are
/// the texts written after `extern`: a header that declares the
/// function, a C file to compile with the program, or a library to link.
#[derive(Clone, Debug)]
pub struct ExternDecl {
    pub name: String,
    /// The name of the function in C.
    pub symbol: String,
    pub name_span: Span,
    pub module: usize,
    pub public: bool,
    pub links: Vec<String>,
    /// Whether the parameters end with `...`: the function takes any
    /// number of further arguments.
    pub variadic: bool,
    /// `= "..."` after the signature: a C expression to compute in
    /// place of a call of a function with this name.
    pub expr: Option<String>,
    pub params: Vec<Param>,
    pub ret: Option<TypeExpr>,
}

/// `trait Name { fn method(self: &Self, ...) -> ... }`: the methods that
/// a type must have to implement the trait. `Self` is that type.
#[derive(Clone, Debug)]
pub struct TraitDecl {
    pub name: String,
    pub name_span: Span,
    pub module: usize,
    pub public: bool,
    pub methods: Vec<TraitMethod>,
}

#[derive(Clone, Debug)]
pub struct TraitMethod {
    pub name: String,
    pub name_span: Span,
    pub params: Vec<Param>,
    pub ret: Option<TypeExpr>,
}

/// `impl Trait for Type { ... }`: the methods of a trait for one type.
#[derive(Clone, Debug)]
pub struct ImplDecl {
    pub trait_name: String,
    pub trait_span: Span,
    pub ty: TypeExpr,
    pub module: usize,
    pub methods: Vec<FnDecl>,
}

/// `T: Trait` in the type parameters of a function: the function can be
/// used only with a type that implements the trait.
#[derive(Clone, Debug)]
pub struct Bound {
    pub param: String,
    pub trait_name: String,
    pub span: Span,
}

/// `const NAME: type = value`: a name for a value that is known when
/// the program is compiled.
#[derive(Clone, Debug)]
pub struct ConstDecl {
    pub name: String,
    pub name_span: Span,
    pub module: usize,
    pub public: bool,
    pub ty: TypeExpr,
    pub value: Expr,
}

#[derive(Clone, Debug)]
pub struct FnDecl {
    pub name: String,
    pub name_span: Span,
    /// Index of the module that declares it.
    pub module: usize,
    /// Declared with `pub`: usable by modules that import this one.
    pub public: bool,
    /// Type parameters, as in `fn first<T>(...)`.
    pub generics: Vec<String>,
    /// The traits that the type parameters must implement.
    pub bounds: Vec<Bound>,
    pub params: Vec<Param>,
    pub ret: Option<TypeExpr>,
    /// `-> &T` or `-> &mut T`: the result is a borrow of something that
    /// a borrowed parameter refers to.
    pub ret_mode: Mode,
    /// `-> Option<&T>`: the borrow may not be there.
    pub ret_optional: bool,
    pub body: Block,
}

/// How an argument is passed to a parameter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    /// By value: copied, or moved for types that own memory.
    Own,
    /// `&T`: read-only access for the duration of the call.
    Shared,
    /// `&mut T`: exclusive, writable access for the duration of the call.
    Mut,
}

#[derive(Clone, Debug)]
pub struct Param {
    pub name: String,
    pub ty: TypeExpr,
    pub mode: Mode,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct StructDecl {
    pub name: String,
    pub name_span: Span,
    pub module: usize,
    pub public: bool,
    pub generics: Vec<String>,
    pub fields: Vec<FieldDecl>,
}

#[derive(Clone, Debug)]
pub struct FieldDecl {
    pub name: String,
    /// Written `private name: T`: only the module of the struct names it.
    pub private: bool,
    pub ty: TypeExpr,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct EnumDecl {
    pub name: String,
    pub name_span: Span,
    pub module: usize,
    pub public: bool,
    pub generics: Vec<String>,
    pub variants: Vec<VariantDecl>,
}

#[derive(Clone, Debug)]
pub struct VariantDecl {
    pub name: String,
    pub payload: Vec<TypeExpr>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct Block {
    pub stmts: Vec<Stmt>,
    /// Final expression without a `;`; it is the value of the block.
    pub tail: Option<Box<Expr>>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub enum Stmt {
    Let { name: String, mutable: bool, ty: Option<TypeExpr>, init: Expr, span: Span, var_ty: Ty },
    Expr(Expr),
}

#[derive(Clone, Debug)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
    pub ty: Ty,
}

impl Expr {
    pub fn new(kind: ExprKind, span: Span) -> Expr {
        Expr { kind, span, ty: Ty::Unknown }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum UnOp {
    Neg,
    Not,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
    /// `+%`, `-%`, `*%`: the low bits of the result, without a trap.
    WrapAdd,
    WrapSub,
    WrapMul,
    BitAnd,
    BitOr,
    BitXor,
    Shl,
    /// `>>` keeps the sign; `>>>` brings in zeros.
    Shr,
    Ushr,
}

impl BinOp {
    pub fn is_arith(self) -> bool {
        matches!(self, BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem) || self.is_bits()
    }

    /// True for the operators that only whole numbers have.
    pub fn is_bits(self) -> bool {
        use BinOp::*;
        matches!(self, WrapAdd | WrapSub | WrapMul | BitAnd | BitOr | BitXor | Shl | Shr | Ushr)
    }

    pub fn symbol(self) -> &'static str {
        match self {
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            BinOp::Div => "/",
            BinOp::Rem => "%",
            BinOp::Eq => "==",
            BinOp::Ne => "!=",
            BinOp::Lt => "<",
            BinOp::Le => "<=",
            BinOp::Gt => ">",
            BinOp::Ge => ">=",
            BinOp::And => "&&",
            BinOp::Or => "||",
            BinOp::WrapAdd => "+%",
            BinOp::WrapSub => "-%",
            BinOp::WrapMul => "*%",
            BinOp::BitAnd => "&",
            BinOp::BitOr => "|",
            BinOp::BitXor => "^",
            BinOp::Shl => "<<",
            BinOp::Shr => ">>",
            BinOp::Ushr => ">>>",
        }
    }
}

#[derive(Clone, Debug)]
pub enum ExprKind {
    Int(i128),
    /// A number written in base 16 or 2; the checker makes it an `Int`.
    Bits(i128),
    Float(f64),
    Bool(bool),
    Str(String),
    Ident(String),
    Unary(UnOp, Box<Expr>),
    /// `unsafe { ... }`: a block that may call C functions and the
    /// built-in functions that trust what C code did.
    Unsafe(Block),
    /// `*shared`: the value that a `Shared<T>` owns with others.
    Deref(Box<Expr>),
    Binary(BinOp, Box<Expr>, Box<Expr>),
    Cast(Box<Expr>, TypeExpr),
    /// `&place` or `&mut place`: a call argument, or the value of a
    /// `let`, which then gives the place another name.
    Borrow { mutable: bool, expr: Box<Expr> },
    /// `text[start..end]`: a part of a `String`, which can only be
    /// borrowed. Without `start` it begins at the first byte, without
    /// `end` it goes to the last one.
    Slice { base: Box<Expr>, start: Option<Box<Expr>>, end: Option<Box<Expr>> },
    /// Unresolved call; the checker replaces it with `FnCall`, `Print` or `EnumCtor`.
    /// `type_args` are the types written in `name<i32>(...)`.
    Call { callee: Box<Expr>, type_args: Vec<TypeExpr>, args: Vec<Expr> },
    /// Struct field access, or an unresolved `Enum.Variant` path.
    Field(Box<Expr>, String),
    /// Element of a list: `list[index]`.
    Index(Box<Expr>, Box<Expr>),
    /// `value?`: the value inside `Some` or `Ok`; otherwise the function
    /// returns the `None` or the `Err` at once.
    Try(Box<Expr>),
    StructLit { name: String, fields: Vec<(String, Expr, Span)> },
    If { cond: Box<Expr>, then: Block, els: Option<Box<Expr>> },
    While { cond: Box<Expr>, body: Block },
    Loop { body: Block },
    Break,
    Continue,
    Return(Option<Box<Expr>>),
    Block(Block),
    Assign { op: Option<BinOp>, target: Box<Expr>, value: Box<Expr> },
    Match { scrutinee: Box<Expr>, arms: Vec<Arm> },

    // Produced by the type checker.
    FnCall { name: String, args: Vec<Expr> },
    /// The function with this name, as a value.
    FnRef(String),
    /// A call of a function value.
    CallValue { callee: Box<Expr>, args: Vec<Expr> },
    Print(Box<Expr>),
    EnumCtor { enum_name: String, variant: usize, args: Vec<Expr> },
}

#[derive(Clone, Debug)]
pub struct Arm {
    pub pat: Pattern,
    pub body: Expr,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub enum Pattern {
    Wildcard,
    Binding(String),
    Int(i128),
    Bool(bool),
    Variant {
        enum_name: String,
        variant: String,
        /// One entry per payload value; `None` is `_`.
        bindings: Vec<Option<String>>,
        /// Variant index, set by the checker.
        index: usize,
    },
}

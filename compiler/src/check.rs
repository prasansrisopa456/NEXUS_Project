//! Name resolution and type checking.
//!
//! The checker annotates every expression with its type and rewrites
//! unresolved `Call` and `Field` nodes into `FnCall`, `Print` and `EnumCtor`.

use crate::ast::*;
use crate::diag::{err, Diag, Result, Span};
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Clone)]
pub struct StructInfo {
    pub fields: Vec<(String, Ty)>,
}

#[derive(Clone)]
pub struct EnumInfo {
    pub variants: Vec<(String, Vec<Ty>)>,
}

#[derive(Clone)]
pub struct FnSig {
    pub params: Vec<Ty>,
    /// How each parameter is passed; same length as `params`.
    pub modes: Vec<Mode>,
    pub ret: Ty,
    /// `Shared` or `Mut` for a function that returns a borrow of
    /// something that a borrowed parameter refers to.
    pub ret_mode: Mode,
    /// `-> Option<&T>`: the borrow may not be there. `ret` is `T`.
    pub ret_optional: bool,
}

impl FnSig {
    fn builtin(params: &[(Ty, Mode)], ret: Ty) -> FnSig {
        FnSig {
            params: params.iter().map(|(ty, _)| ty.clone()).collect(),
            modes: params.iter().map(|(_, mode)| *mode).collect(),
            ret,
            ret_mode: Mode::Own,
            ret_optional: false,
        }
    }

    /// True if the function gets the address of a place of the caller
    /// to write a part of a string or a list to: a part is made where it
    /// is taken, so one that is returned needs a place that stays.
    pub fn part_slot(&self) -> bool {
        self.ret_mode == Mode::Shared && matches!(self.ret, Ty::String | Ty::List(_))
    }
}

/// Type parameter name -> the type it stands for.
type Env = HashMap<String, Ty>;

/// The tables of types and functions of a program.
///
/// A generic declaration is kept as written. Each use with new type
/// arguments creates an instance, named like `Option<i32>`, which is then
/// an ordinary entry of `structs`, `enums` or `fns`.
#[derive(Clone, Default)]
pub struct Types {
    pub structs: BTreeMap<String, StructInfo>,
    pub enums: BTreeMap<String, EnumInfo>,
    pub fns: BTreeMap<String, FnSig>,
    generic_structs: HashMap<String, StructDecl>,
    /// The private fields of every struct that has some, by the name of
    /// its declaration, with the module that may name them.
    private_fields: HashMap<String, (usize, Vec<String>)>,
    generic_enums: HashMap<String, EnumDecl>,
    generic_fns: HashMap<String, FnDecl>,
    /// Every declared type name -> (is a struct, number of type parameters).
    kinds: HashMap<String, (bool, usize)>,
    /// Instance of a generic type -> its declaration name and type arguments.
    instances: HashMap<String, (String, Vec<Ty>)>,
    /// Types that are being instantiated right now.
    in_progress: Vec<String>,
    /// Function instances whose bodies are not checked yet:
    /// (instance name, declaration name, type arguments).
    pending: Vec<(String, String, Vec<Ty>)>,
    /// Element type of every `List` type the program names, by its name.
    pub lists: BTreeMap<String, Ty>,
    /// Element type of every `Arena` type and of every `Handle` type the
    /// program names, by its name.
    pub arenas: BTreeMap<String, Ty>,
    pub handles: BTreeMap<String, Ty>,
    /// Type of the value of every `Shared` type the program names.
    pub shareds: BTreeMap<String, Ty>,
    /// Number of `List<...>` types being resolved around the current
    /// type. A list holds its elements on the heap, so a type may contain
    /// a list of itself.
    behind_list: usize,
    names: Names,
    /// Every trait, by its name.
    traits: BTreeMap<String, TraitDecl>,
    /// The (trait, type) pairs that an `impl` exists for.
    impls: HashSet<(String, String)>,
    /// The structs that implement `Drop`.
    destructors: HashSet<String>,
    /// The methods of the `impl`s, as functions named like
    /// `Show.show<Point>`, with `Self` bound to the type.
    impl_fns: Vec<(FnDecl, Env)>,
    /// The functions written in C, by their NEXUS name.
    pub externs: BTreeMap<String, ExternDecl>,
    /// The NEXUS functions whose address is given to C with `fn_ptr`.
    pub callbacks: std::collections::BTreeSet<String>,
    /// The value of every constant, by its name.
    pub consts: BTreeMap<String, (Ty, Const)>,
    /// The declarations of the constants, by their names.
    const_decls: HashMap<String, ConstDecl>,
    /// Every type of a function value that the program names, by its name.
    pub fn_types: BTreeMap<String, Ty>,
    /// Every `Bound<fn(...)>` type the program uses, by its name.
    pub bound_types: BTreeMap<String, Ty>,
}

/// The value of a constant.
#[derive(Clone, Debug, PartialEq)]
pub enum Const {
    Int(i128),
    Float(f64),
    Bool(bool),
    Str(String),
    /// A struct: its name, and its fields in the order of the declaration.
    Struct(String, Vec<(String, Const)>),
}

impl Const {
    /// The constant as an expression of the type `ty`, as the checker
    /// would have left it.
    fn expr(&self, ty: &Ty, types: &Types, span: Span) -> Expr {
        let kind = match self {
            Const::Int(number) => ExprKind::Int(*number),
            Const::Float(number) => ExprKind::Float(*number),
            Const::Bool(value) => ExprKind::Bool(*value),
            Const::Str(text) => ExprKind::Str(text.clone()),
            Const::Struct(name, fields) => {
                let declared = &types.structs[name].fields;
                let fields = fields.iter().zip(declared).map(|((field, value), (_, ty))| (field.clone(), value.expr(ty, types, span), span));
                ExprKind::StructLit { name: name.clone(), fields: fields.collect() }
            }
        };
        let mut expr = Expr::new(kind, span);
        expr.ty = ty.clone();
        expr
    }
}

/// The name under which a call of a function value of type `ty` is
/// known: an entry of `Types::fns` that takes the value first.
pub fn value_call(ty: &Ty) -> String {
    format!("call {ty}")
}

/// Which declarations each module can name.
///
/// A declaration of the main file keeps its name. One in a module is
/// known to the compiler as `module.name`, so two modules can use the
/// same name. A module sees its own declarations and the `pub`
/// declarations of the modules it imports, all by their short names.
#[derive(Clone, Default)]
struct Names {
    /// Per module: short name -> full name.
    visible: Vec<HashMap<String, String>>,
    /// Per module: short name of a declaration without `pub` in an
    /// imported module -> that module's name.
    private: Vec<HashMap<String, String>>,
    /// Names declared by the main file, which no module can see.
    main: HashSet<String>,
    /// Per module: the name written before a dot -> the imported module.
    qualifiers: Vec<HashMap<String, usize>>,
    /// Per module: short name -> full name of everything it exports: its
    /// own `pub` declarations and those of its `pub import`s.
    exports: Vec<HashMap<String, String>>,
    /// Per module: the short names of its declarations without `pub`.
    hidden: Vec<HashSet<String>>,
    /// Per module: a short name that two imports export -> their names.
    ambiguous: Vec<HashMap<String, (String, String)>>,
    /// The dotted name of each module.
    module_names: Vec<String>,
    /// Per module: whether it is of the standard library.
    standard: Vec<bool>,
    /// Per module: the short names it declares itself.
    own: Vec<HashSet<String>>,
}

/// True for the name of a function or a type that the language has.
fn is_builtin_name(name: &str) -> bool {
    name == "print"
        || BUILTIN_TYPES.contains(&name)
        || is_builtin_generic(name)
        || builtins(Ty::Unit, Ty::Unit).iter().any(|(builtin, _)| *builtin == name)
}

impl Names {
    /// The full name of a function or type (`kind`) used in a module. A
    /// name that is not declared by the program, such as a built-in or a
    /// misspelling, is returned as it is.
    fn full(&self, module: usize, name: &str, span: Span, kind: &str) -> Result<String> {
        // `module.name`: a name from one imported module.
        if let Some((qualifier, rest)) = name.split_once('.') {
            if let Some(&target) = self.qualifiers.get(module).and_then(|known| known.get(qualifier)) {
                if let Some(full) = self.exports[target].get(rest) {
                    return Ok(full.clone());
                }
                let owner = &self.module_names[target];
                if self.hidden[target].contains(rest) {
                    return err(span, format!("`{rest}` is private to module `{owner}`; declare it with `pub` to use it here"));
                }
                return err(span, format!("module `{owner}` has no public {kind} `{rest}`"));
            }
            return Ok(name.to_string());
        }
        if let Some((first, second)) = self.ambiguous.get(module).and_then(|names| names.get(name)) {
            let message = format!(
                "`{name}` is exported by both `{first}` and `{second}`; write `{first}.{name}` or `{second}.{name}`"
            );
            return err(span, message);
        }
        // A name of the language means the language's, unless the
        // module itself declares it: what an import brings, with `pub`
        // or without, does not change what `bind` or `equal` is here.
        // The import's own is written with its module, `hmac.equal`.
        let own = self.own.get(module).is_some_and(|names| names.contains(name));
        if !own && is_builtin_name(name) {
            return Ok(name.to_string());
        }
        if let Some(full) = self.visible.get(module).and_then(|names| names.get(name)) {
            return Ok(full.clone());
        }
        if let Some(owner) = self.private.get(module).and_then(|names| names.get(name)) {
            return err(span, format!("`{name}` is private to module `{owner}`; declare it with `pub` to use it here"));
        }
        if module != 0 && self.main.contains(name) {
            return err(span, format!("unknown {kind} `{name}`"));
        }
        Ok(name.to_string())
    }

    /// True if `name` is how this module refers to an imported module.
    fn is_qualifier(&self, module: usize, name: &str) -> bool {
        self.qualifiers.get(module).is_some_and(|known| known.contains_key(name))
    }

    /// Replaces the names in the signature and the body of a function.
    fn function(&self, decl: &mut FnDecl, generics: &[String]) -> Result<()> {
        let module = decl.module;
        for bound in &mut decl.bounds {
            bound.trait_name = self.full(module, &bound.trait_name, bound.span, "trait")?;
        }
        for param in &mut decl.params {
            self.ty(module, &mut param.ty, generics)?;
        }
        if let Some(ret) = &mut decl.ret {
            self.ty(module, ret, generics)?;
        }
        self.block(module, &mut decl.body, generics)
    }

    fn ty(&self, module: usize, ty: &mut TypeExpr, generics: &[String]) -> Result<()> {
        match ty {
            TypeExpr::Named(name, args, span) => {
                if !generics.contains(name) {
                    *name = self.full(module, name, *span, "type")?;
                }
                for arg in args {
                    self.ty(module, arg, generics)?;
                }
            }
            TypeExpr::Fn(params, ret, _) => {
                for (_, param) in params {
                    self.ty(module, param, generics)?;
                }
                if let Some(ret) = ret {
                    self.ty(module, ret, generics)?;
                }
            }
            TypeExpr::Unit(_) => {}
        }
        Ok(())
    }

    fn block(&self, module: usize, block: &mut Block, generics: &[String]) -> Result<()> {
        for stmt in &mut block.stmts {
            match stmt {
                Stmt::Let { ty, init, .. } => {
                    if let Some(ty) = ty {
                        self.ty(module, ty, generics)?;
                    }
                    self.expr(module, init, generics)?;
                }
                Stmt::Expr(expr) => self.expr(module, expr, generics)?,
            }
        }
        match &mut block.tail {
            Some(tail) => self.expr(module, tail, generics),
            None => Ok(()),
        }
    }

    /// Replaces the type names written in an expression by full names.
    /// Names of functions and of enums in `Enum.Variant` are left for the
    /// checker, which knows whether a variable hides them.
    fn expr(&self, module: usize, expr: &mut Expr, generics: &[String]) -> Result<()> {
        let span = expr.span;
        let each = |exprs: &mut [&mut Expr]| exprs.iter_mut().try_for_each(|expr| self.expr(module, expr, generics));
        match &mut expr.kind {
            ExprKind::Unary(_, a) | ExprKind::Deref(a) | ExprKind::Borrow { expr: a, .. } | ExprKind::Field(a, _) | ExprKind::Try(a) => {
                each(&mut [a])
            }
            ExprKind::Binary(_, a, b) | ExprKind::Index(a, b) | ExprKind::Assign { target: a, value: b, .. } => each(&mut [a, b]),
            ExprKind::Slice { base, start, end } => {
                self.expr(module, base, generics)?;
                for bound in [start, end].into_iter().flatten() {
                    self.expr(module, bound, generics)?;
                }
                Ok(())
            }
            ExprKind::Cast(a, ty) => {
                self.ty(module, ty, generics)?;
                self.expr(module, a, generics)
            }
            ExprKind::Call { callee, type_args, args } => {
                self.expr(module, callee, generics)?;
                type_args.iter_mut().try_for_each(|ty| self.ty(module, ty, generics))?;
                args.iter_mut().try_for_each(|arg| self.expr(module, arg, generics))
            }
            ExprKind::StructLit { name, fields } => {
                *name = self.full(module, name, span, "struct")?;
                fields.iter_mut().try_for_each(|(_, value, _)| self.expr(module, value, generics))
            }
            ExprKind::If { cond, then, els } => {
                self.expr(module, cond, generics)?;
                self.block(module, then, generics)?;
                match els {
                    Some(els) => self.expr(module, els, generics),
                    None => Ok(()),
                }
            }
            ExprKind::While { cond, body } => {
                self.expr(module, cond, generics)?;
                self.block(module, body, generics)
            }
            ExprKind::Loop { body } | ExprKind::Block(body) | ExprKind::Unsafe(body) => self.block(module, body, generics),
            ExprKind::Return(Some(value)) => self.expr(module, value, generics),
            ExprKind::Match { scrutinee, arms } => {
                self.expr(module, scrutinee, generics)?;
                for arm in arms {
                    if let Pattern::Variant { enum_name, .. } = &mut arm.pat {
                        *enum_name = self.full(module, enum_name, arm.span, "type")?;
                    }
                    self.expr(module, &mut arm.body, generics)?;
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }
}

/// Gives every declaration of a module its full name and replaces the
/// type names written in the program by full names.
fn resolve_names(prog: &mut Program) -> Result<Names> {
    let count = prog.modules.len().max(1);
    let mut names = Names {
        visible: vec![HashMap::new(); count],
        private: vec![HashMap::new(); count],
        main: HashSet::new(),
        qualifiers: vec![HashMap::new(); count],
        exports: vec![HashMap::new(); count],
        hidden: vec![HashSet::new(); count],
        ambiguous: vec![HashMap::new(); count],
        module_names: prog.modules.iter().map(|module| module.shown.clone()).collect(),
        standard: prog.modules.iter().map(|module| module.standard).collect(),
        own: vec![HashSet::new(); count],
    };

    for item in &mut prog.items {
        let (name, module, is_public) = match item {
            Item::Fn(decl) => (&mut decl.name, decl.module, decl.public),
            Item::Struct(decl) => (&mut decl.name, decl.module, decl.public),
            Item::Enum(decl) => (&mut decl.name, decl.module, decl.public),
            Item::Trait(decl) => (&mut decl.name, decl.module, decl.public),
            Item::Extern(decl) => (&mut decl.name, decl.module, decl.public),
            Item::Const(decl) => (&mut decl.name, decl.module, decl.public),
            Item::Impl(_) => continue,
        };
        let short = name.clone();
        names.own[module].insert(short.clone());
        if module == 0 {
            names.main.insert(short.clone());
        } else {
            *name = format!("{}.{short}", prog.modules[module].name);
        }
        names.visible[module].insert(short.clone(), name.clone());
        if is_public {
            names.exports[module].insert(short, name.clone());
        } else {
            names.hidden[module].insert(short);
        }
    }

    // A `pub import` passes the exports of the imported module on. Modules
    // may import each other, so this repeats until nothing is added.
    loop {
        let mut added = false;
        for (module, info) in prog.modules.iter().enumerate() {
            for import in info.imports.iter().filter(|import| import.public && import.module != module) {
                let mut passed_on: Vec<(String, String)> = names.exports[import.module].clone().into_iter().collect();
                passed_on.sort();
                for (short, full) in passed_on {
                    match names.exports[module].get(&short) {
                        Some(existing) if existing != &full => {
                            let message = format!(
                                "this `pub import` would export `{short}`, but module `{}` already exports another `{short}`",
                                info.name
                            );
                            return err(import.span, message);
                        }
                        Some(_) => {}
                        None => {
                            names.exports[module].insert(short, full);
                            added = true;
                        }
                    }
                }
            }
        }
        if !added {
            break;
        }
    }

    for (module, info) in prog.modules.iter().enumerate() {
        // Short name -> the import it came from.
        let mut origin: HashMap<String, String> = HashMap::new();
        let own: HashSet<String> = names.visible[module].keys().cloned().collect();
        for import in &info.imports {
            if names.qualifiers[module].insert(import.qualifier.clone(), import.module).is_some_and(|other| other != import.module) {
                let message = format!(
                    "two imports are both called `{}`; give one another name with `as`",
                    import.qualifier
                );
                return err(import.span, message);
            }
            if import.module == module {
                continue;
            }
            let mut exported: Vec<(&String, &String)> = names.exports[import.module].iter().collect();
            exported.sort();
            for (short, full) in exported {
                // A declaration of this file wins over an imported one,
                // which can still be reached as `module.name`.
                if own.contains(short) {
                    continue;
                }
                match names.visible[module].get(short) {
                    Some(existing) if existing != full => {
                        let first = origin[short].clone();
                        names.ambiguous[module].insert(short.clone(), (first, import.qualifier.clone()));
                    }
                    Some(_) => {}
                    None => {
                        names.visible[module].insert(short.clone(), full.clone());
                        origin.insert(short.clone(), import.qualifier.clone());
                    }
                }
            }
            for short in &names.hidden[import.module] {
                if !own.contains(short) {
                    names.private[module].insert(short.clone(), prog.modules[import.module].shown.clone());
                }
            }
        }
    }

    // In a trait and in an `impl`, `Self` is the type that implements it.
    let own_type = ["Self".to_string()];
    for item in &mut prog.items {
        match item {
            Item::Fn(decl) => names.function(decl, &decl.generics.clone())?,
            Item::Trait(decl) => {
                for method in &mut decl.methods {
                    for param in &mut method.params {
                        names.ty(decl.module, &mut param.ty, &own_type)?;
                    }
                    if let Some(ret) = &mut method.ret {
                        names.ty(decl.module, ret, &own_type)?;
                    }
                }
            }
            Item::Extern(decl) => {
                for param in &mut decl.params {
                    names.ty(decl.module, &mut param.ty, &[])?;
                }
                if let Some(ret) = &mut decl.ret {
                    names.ty(decl.module, ret, &[])?;
                }
            }
            Item::Impl(decl) => {
                decl.trait_name = names.full(decl.module, &decl.trait_name, decl.trait_span, "trait")?;
                names.ty(decl.module, &mut decl.ty, &[])?;
                for method in &mut decl.methods {
                    names.function(method, &own_type)?;
                }
            }
            Item::Const(decl) => {
                names.ty(decl.module, &mut decl.ty, &[])?;
                names.expr(decl.module, &mut decl.value, &[])?;
            }
            Item::Struct(decl) => {
                for field in &mut decl.fields {
                    names.ty(decl.module, &mut field.ty, &decl.generics)?;
                }
            }
            Item::Enum(decl) => {
                for ty in decl.variants.iter_mut().flat_map(|variant| variant.payload.iter_mut()) {
                    names.ty(decl.module, ty, &decl.generics)?;
                }
            }
        }
    }
    Ok(names)
}

/// Built-in generic functions on `List`. An instance, such as
/// `list_push<i32>`, is implemented by the runtime.
pub const LIST_FNS: [&str; 6] = ["list_new", "list_push", "list_pop", "list_len", "list_swap", "list_remove"];

/// Built-in generic functions on `Arena`, implemented by the runtime.
/// `arena_add` moves a value into the arena and gives its handle;
/// `arena_remove` moves it out again, after which the handle, and every
/// copy of it, is stale. `arena[handle]` names the value, and stops the
/// program if the handle is stale.
pub const ARENA_FNS: [&str; 6] = ["arena_new", "arena_add", "arena_remove", "arena_has", "arena_len", "arena_handles"];

/// Built-in generic functions on `Shared`. `shared_new` moves a value
/// to the heap and is its first owner; `clone` gives another owner, and
/// `shared_count` tells how many there are. `shared_unique` makes an
/// owner the only one, by giving it a copy of the value if there are
/// others; the compiler calls it before the value is written to.
pub const SHARED_FNS: [&str; 3] = ["shared_new", "shared_count", "shared_unique"];

/// True for a built-in generic function that has no body in NEXUS.
pub fn is_builtin_generic(name: &str) -> bool {
    SHARED_FNS.contains(&name) || PTR_FNS.contains(&name) || LIST_FNS.contains(&name) || ARENA_FNS.contains(&name) || VALUE_FNS.contains(&name) || EXPANDED_FNS.contains(&name) || LEND_FNS.contains(&name) || TRY_FNS.contains(&name)
}

/// Built-in generic functions that work on a value of any type: `equal`
/// compares two values part by part, and `hash` gives a number that is
/// the same for equal values and is never negative. The compiler
/// generates the code for each type they are used with.
///
/// `exchange` puts a new value into a place and gives back the old one,
/// which is how a value is taken out of something borrowed.
///
/// `compare` orders two values (-1, 0 or 1), `clone` makes a copy of a
/// value with everything it owns, and `to_string` gives its text. Like
/// `equal` and `hash` they go through a value part by part, so they work
/// on every type, and a type parameter needs no bound to use them.
pub const VALUE_FNS: [&str; 6] = ["equal", "hash", "exchange", "compare", "clone", "to_string"];

/// Built-in generic functions that the compiler expands where they are
/// called: `list_try_pop` is `list_pop` that gives `None` for an empty
/// list, and `ok_or` turns an `Option` into a `Result`.
pub const EXPANDED_FNS: [&str; 2] = ["list_try_pop", "ok_or"];

/// Built-in generic functions that only the standard library can call,
/// for `task.each`: `list_data` gives the address of the elements of a
/// list of any type, and `list_lend` calls a function with a borrow of
/// the element at an index from there. Who calls them has made sure
/// that the list is borrowed meanwhile, and that no two calls at once
/// have the same element.
pub const LEND_FNS: [&str; 2] = ["list_data", "list_lend"];

/// Built-in generic function that only the standard library can call,
/// for `task.attempt`: `catch_call(state, work, out)` calls `work(state)`
/// inside a boundary. It puts the result into `out` and returns an empty
/// string, or returns why the call failed and leaves `out` alone.
/// `catch_call_with(state, target, work, out)` is the same for a
/// `work(state, target)` that changes its second argument: `std/net` and
/// `std/net/http` use it where what was changed is thrown away with the
/// connection or the request when the call fails.
/// `catch_call_both(state, first, second, work, out)` is the same for a
/// `work` that changes two things: `std/database/sql` reads all the rows
/// of `each` inside one boundary with it.
pub const TRY_FNS: [&str; 3] = ["catch_call", "catch_call_with", "catch_call_both"];

/// The call the compiler inserts before a call that borrows two elements
/// of one list: it stops the program if the two indexes are the same.
pub const DISTINCT: &str = "#distinct";

/// Declarations of the built-in generic functions, without bodies.
fn list_fns() -> Vec<FnDecl> {
    let span = Span::default();
    let named = |name: &str, args: Vec<TypeExpr>| TypeExpr::Named(name.to_string(), args, span);
    let element = || named("T", Vec::new());
    let list = || named("List", vec![element()]);
    let arena = || named("Arena", vec![element()]);
    let handle = || named("Handle", vec![element()]);
    let int = || named("i32", Vec::new());
    let param = |name: &str, ty: TypeExpr, mode: Mode| Param { name: name.to_string(), ty, mode, span };
    let decl = |name: &str, params: Vec<Param>, ret: Option<TypeExpr>| FnDecl {
        name: name.to_string(),
        name_span: span,
        module: 0,
        public: false,
        // The functions on addresses work on the types that C has too.
        bounds: match PTR_FNS.contains(&name) {
            true => vec![Bound { param: "T".to_string(), trait_name: C_TYPE.to_string(), span }],
            false => Vec::new(),
        },
        generics: vec!["T".to_string()],
        params,
        ret,
        ret_mode: Mode::Own,
        ret_optional: false,
        body: Block { stmts: Vec::new(), tail: None, span },
    };
    vec![
        decl("list_new", vec![], Some(list())),
        decl("list_push", vec![param("list", list(), Mode::Mut), param("value", element(), Mode::Own)], None),
        decl("list_pop", vec![param("list", list(), Mode::Mut)], Some(element())),
        decl("list_len", vec![param("list", list(), Mode::Shared)], Some(int())),
        decl(
            "list_swap",
            vec![param("list", list(), Mode::Mut), param("a", int(), Mode::Own), param("b", int(), Mode::Own)],
            None,
        ),
        decl(
            "equal",
            vec![param("a", element(), Mode::Shared), param("b", element(), Mode::Shared)],
            Some(named("bool", Vec::new())),
        ),
        decl("hash", vec![param("value", element(), Mode::Shared)], Some(named("i64", Vec::new()))),
        decl("exchange", vec![param("place", element(), Mode::Mut), param("value", element(), Mode::Own)], Some(element())),
        decl("compare", vec![param("a", element(), Mode::Shared), param("b", element(), Mode::Shared)], Some(int())),
        decl("clone", vec![param("value", element(), Mode::Shared)], Some(element())),
        decl("to_string", vec![param("value", element(), Mode::Shared)], Some(named("String", Vec::new()))),
        decl("list_remove", vec![param("list", list(), Mode::Mut), param("index", int(), Mode::Own)], Some(element())),
        decl("shared_new", vec![param("value", element(), Mode::Own)], Some(named("Shared", vec![element()]))),
        decl("ptr_get", vec![param("from", named("Ptr", Vec::new()), Mode::Own)], Some(element())),
        decl("ptr_set", vec![param("to", named("Ptr", Vec::new()), Mode::Own), param("value", element(), Mode::Own)], None),
        decl("ptr_to", vec![param("value", element(), Mode::Shared)], Some(named("Ptr", Vec::new()))),
        decl("ptr_to_mut", vec![param("value", element(), Mode::Mut)], Some(named("Ptr", Vec::new()))),
        decl("list_ptr", vec![param("list", list(), Mode::Shared)], Some(named("Ptr", Vec::new()))),
        decl("list_data", vec![param("list", list(), Mode::Mut)], Some(named("Ptr", Vec::new()))),
        decl(
            "list_lend",
            vec![
                param("data", named("Ptr", Vec::new()), Mode::Own),
                param("index", int(), Mode::Own),
                param("work", named("Bound", vec![TypeExpr::Fn(vec![(Mode::Mut, element())], None, span)]), Mode::Shared),
            ],
            None,
        ),
        FnDecl {
            generics: vec!["T".to_string(), "R".to_string()],
            ..decl(
                "catch_call",
                vec![
                    param("state", element(), Mode::Shared),
                    param("work", TypeExpr::Fn(vec![(Mode::Shared, element())], Some(Box::new(named("R", Vec::new()))), span), Mode::Own),
                    param("out", named("List", vec![named("R", Vec::new())]), Mode::Mut),
                ],
                Some(named("String", Vec::new())),
            )
        },
        FnDecl {
            generics: vec!["T".to_string(), "S".to_string(), "R".to_string()],
            ..decl(
                "catch_call_with",
                vec![
                    param("state", element(), Mode::Shared),
                    param("target", named("S", Vec::new()), Mode::Mut),
                    param(
                        "work",
                        TypeExpr::Fn(vec![(Mode::Shared, element()), (Mode::Mut, named("S", Vec::new()))], Some(Box::new(named("R", Vec::new()))), span),
                        Mode::Own,
                    ),
                    param("out", named("List", vec![named("R", Vec::new())]), Mode::Mut),
                ],
                Some(named("String", Vec::new())),
            )
        },
        FnDecl {
            generics: vec!["T".to_string(), "S".to_string(), "U".to_string(), "R".to_string()],
            ..decl(
                "catch_call_both",
                vec![
                    param("state", element(), Mode::Shared),
                    param("first", named("S", Vec::new()), Mode::Mut),
                    param("second", named("U", Vec::new()), Mode::Mut),
                    param(
                        "work",
                        TypeExpr::Fn(
                            vec![(Mode::Shared, element()), (Mode::Mut, named("S", Vec::new())), (Mode::Mut, named("U", Vec::new()))],
                            Some(Box::new(named("R", Vec::new()))),
                            span,
                        ),
                        Mode::Own,
                    ),
                    param("out", named("List", vec![named("R", Vec::new())]), Mode::Mut),
                ],
                Some(named("String", Vec::new())),
            )
        },
        decl("shared_count", vec![param("shared", named("Shared", vec![element()]), Mode::Shared)], Some(int())),
        decl("shared_unique", vec![param("shared", named("Shared", vec![element()]), Mode::Mut)], None),
        decl("arena_new", vec![], Some(arena())),
        decl("arena_add", vec![param("arena", arena(), Mode::Mut), param("value", element(), Mode::Own)], Some(handle())),
        decl("arena_remove", vec![param("arena", arena(), Mode::Mut), param("handle", handle(), Mode::Own)], Some(element())),
        decl(
            "arena_has",
            vec![param("arena", arena(), Mode::Shared), param("handle", handle(), Mode::Own)],
            Some(named("bool", Vec::new())),
        ),
        decl("arena_len", vec![param("arena", arena(), Mode::Shared)], Some(int())),
        decl("arena_handles", vec![param("arena", arena(), Mode::Shared)], Some(named("List", vec![handle()]))),
        decl("list_try_pop", vec![param("list", list(), Mode::Mut)], Some(named("Option", vec![element()]))),
        FnDecl {
            generics: vec!["T".to_string(), "E".to_string()],
            ..decl(
                "ok_or",
                vec![
                    param("option", named("Option", vec![element()]), Mode::Own),
                    param("error", named("E", Vec::new()), Mode::Own),
                ],
                Some(named("Result", vec![element(), named("E", Vec::new())])),
            )
        },
    ]
}

/// The result of checking a program.
pub struct Checked {
    pub types: Types,
    /// The generic functions, checked with their type parameters left
    /// open, and the tables that describe them. The ownership analysis
    /// runs on these so that a generic function is safe for every type.
    pub generic: (Program, Types),
}

/// Longest allowed instance name; stops instantiation that never ends.
/// A name holds the paths of the packages of its types, so an instance
/// that is right can be several hundred characters long.
const MAX_INSTANCE_NAME: usize = 2000;

fn instance_name(name: &str, args: &[Ty]) -> String {
    let args: Vec<String> = args.iter().map(|ty| ty.to_string()).collect();
    format!("{name}<{}>", args.join(", "))
}

fn builtin_type(name: &str) -> Option<Ty> {
    Some(match name {
        "i32" => Ty::I32,
        "i64" => Ty::I64,
        "f64" => Ty::F64,
        "bool" => Ty::Bool,
        "str" => Ty::Str,
        "String" => Ty::String,
        "Ptr" => Ty::Ptr,
        _ => return None,
    })
}

/// A signature as it is written, without parameter names.
fn describe_sig(name: &str, sig: &FnSig) -> String {
    let params: Vec<String> = sig
        .params
        .iter()
        .zip(&sig.modes)
        .map(|(ty, mode)| match mode {
            Mode::Own => ty.to_string(),
            Mode::Shared => format!("&{ty}"),
            Mode::Mut => format!("&mut {ty}"),
        })
        .collect();
    let borrow = match sig.ret_mode {
        Mode::Own => "",
        Mode::Shared => "&",
        Mode::Mut => "&mut ",
    };
    let ret = match sig.ret_optional {
        _ if sig.ret == Ty::Unit => String::new(),
        true => format!(" -> Option<{borrow}{}>", sig.ret),
        false => format!(" -> {borrow}{}", sig.ret),
    };
    format!("fn {name}({}){ret}", params.join(", "))
}

fn plural(count: usize) -> &'static str {
    if count == 1 {
        ""
    } else {
        "s"
    }
}

fn round_up(value: u64, align: u64) -> u64 {
    value.div_ceil(align) * align
}

impl Types {
    /// The headers, C files and libraries that the program names, each
    /// with the module that names it and the place of the declaration.
    pub fn links(&self) -> Vec<(usize, String, Span)> {
        self.externs.values().flat_map(|decl| decl.links.iter().map(|link| (decl.module, link.clone(), decl.name_span))).collect()
    }

    /// True for a type that has the same layout in C: a number, a
    /// `bool`, a `Ptr`, or a struct of these.
    pub fn c_layout(&self, ty: &Ty) -> bool {
        match ty {
            Ty::I32 | Ty::I64 | Ty::F64 | Ty::Bool | Ty::Ptr => true,
            Ty::Struct(name) => !self.has_destructor(name) && self.structs[name].fields.iter().all(|(_, ty)| self.c_layout(ty)),
            _ => false,
        }
    }

    /// True for a C function that is called through a small C function
    /// which the compiler writes: one that a header declares, so that
    /// the C compiler converts the values and checks the call, or one
    /// that takes or returns a struct, which only the C compiler knows
    /// how to pass.
    pub fn wrapped(&self, decl: &ExternDecl) -> bool {
        let sig = &self.fns[&decl.name];
        let by_struct = sig.params.iter().chain([&sig.ret]).any(|ty| matches!(ty, Ty::Struct(_)));
        by_struct || decl.expr.is_some() || decl.links.iter().any(|link| link.ends_with(".h"))
    }

    /// Size and alignment in bytes, matching the layout LLVM gives the
    /// types emitted by the code generator.
    pub fn size_align(&self, ty: &Ty) -> (u64, u64) {
        match ty {
            Ty::I32 => (4, 4),
            Ty::I64 | Ty::F64 | Ty::Str => (8, 8),
            Ty::String | Ty::List(_) | Ty::Arena(_) => (24, 8),
            Ty::Handle(_) | Ty::Shared(_) | Ty::Bound(_) | Ty::Ptr | Ty::Fn(..) => (8, 8),
            Ty::Bool => (1, 1),
            Ty::Struct(name) => {
                let fields: Vec<&Ty> = self.structs[name].fields.iter().map(|(_, ty)| ty).collect();
                self.layout(&fields)
            }
            Ty::Enum(name) => (8 + 8 * self.payload_words(&self.enums[name]), 8),
            Ty::Unit | Ty::Never | Ty::Unknown | Ty::Param(_) => (0, 1),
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
    /// The variant of the enum `outer` that holds exactly one value, of
    /// type `inner`, if there is one and only one. `?` uses it to turn an
    /// error into the error type of the function.
    pub fn wrapping_variant(&self, outer: &Ty, inner: &Ty) -> Option<usize> {
        let Ty::Enum(name) = outer else { return None };
        let holds = |payload: &Vec<Ty>| payload.len() == 1 && &payload[0] == inner;
        let mut found = self.enums.get(name)?.variants.iter().enumerate().filter(|(_, (_, payload))| holds(payload));
        match (found.next(), found.next()) {
            (Some((index, _)), None) => Some(index),
            _ => None,
        }
    }

    /// True for a struct that implements `Drop`.
    pub fn has_destructor(&self, name: &str) -> bool {
        self.destructors.contains(name)
    }

    /// The name of the function that an `impl` of `Drop` gave a struct.
    pub fn destructor_fn(name: &str) -> String {
        instance_name(&format!("{DROP}.drop"), &[Ty::Struct(name.to_string())])
    }

    pub fn needs_drop(&self, ty: &Ty) -> bool {
        match ty {
            // A type parameter may stand for a type that owns memory.
            Ty::String | Ty::List(_) | Ty::Arena(_) | Ty::Shared(_) | Ty::Bound(_) | Ty::Param(_) => true,
            Ty::Struct(name) => self.has_destructor(name) || self.structs[name].fields.iter().any(|(_, ty)| self.needs_drop(ty)),
            Ty::Enum(name) => self.enums[name].variants.iter().any(|(_, payload)| payload.iter().any(|ty| self.needs_drop(ty))),
            _ => false,
        }
    }

    /// The struct with a `Drop` that a copy of a `ty` would copy, if
    /// there is one. A `Shared` or a function with state is not copied
    /// with its owner.
    fn destructor_in(&self, ty: &Ty) -> Option<String> {
        self.destructor_among(ty, &mut HashSet::new())
    }

    /// `seen` are the types looked at, since a type can hold a list of
    /// itself.
    fn destructor_among(&self, ty: &Ty, seen: &mut HashSet<String>) -> Option<String> {
        match ty {
            Ty::List(element) | Ty::Arena(element) => self.destructor_among(element, seen),
            Ty::Struct(name) if self.has_destructor(name) => Some(name.clone()),
            Ty::Struct(name) if seen.insert(name.clone()) => self.structs[name].fields.iter().find_map(|(_, ty)| self.destructor_among(ty, seen)),
            Ty::Enum(name) if seen.insert(name.clone()) => {
                self.enums[name].variants.iter().find_map(|(_, payload)| payload.iter().find_map(|ty| self.destructor_among(ty, seen)))
            }
            _ => None,
        }
    }

    /// The struct with a private field that a value of this type holds,
    /// if any. `through_shared` also looks at the value of a `Shared`,
    /// which a comparison or a text of it reads and a copy of the owner
    /// does not.
    fn private_in(&self, ty: &Ty, through_shared: bool) -> Option<String> {
        self.private_among(ty, through_shared, &mut HashSet::new())
    }

    fn private_among(&self, ty: &Ty, through_shared: bool, seen: &mut HashSet<String>) -> Option<String> {
        match ty {
            Ty::List(element) | Ty::Arena(element) => self.private_among(element, through_shared, seen),
            Ty::Shared(value) if through_shared => self.private_among(value, through_shared, seen),
            Ty::Struct(name) if self.private_fields.contains_key(name.split('<').next().unwrap_or(name)) => Some(name.clone()),
            Ty::Struct(name) if seen.insert(name.clone()) => self.structs[name].fields.iter().find_map(|(_, ty)| self.private_among(ty, through_shared, seen)),
            Ty::Enum(name) if seen.insert(name.clone()) => {
                self.enums[name].variants.iter().find_map(|(_, payload)| payload.iter().find_map(|ty| self.private_among(ty, through_shared, seen)))
            }
            _ => None,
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

    /// Turns a written type into a type, creating instances of generic
    /// types as needed.
    fn resolve(&mut self, ty: &TypeExpr, env: &Env) -> Result<Ty> {
        if let TypeExpr::Fn(params, ret, _) = ty {
            // A function value holds no value of the types it names, so
            // a type may have a function that takes the type itself.
            self.behind_list += 1;
            let mut resolved = Vec::new();
            for (mode, param) in params {
                match self.member(param, env) {
                    Ok(ty) => resolved.push((*mode, ty)),
                    Err(diag) => {
                        self.behind_list -= 1;
                        return Err(diag);
                    }
                }
            }
            let ret = match ret {
                Some(ret) => self.resolve(ret, env),
                None => Ok(Ty::Unit),
            };
            self.behind_list -= 1;
            let ty = Ty::Fn(resolved, Box::new(ret?));
            self.fn_types.insert(ty.to_string(), ty.clone());
            return Ok(ty);
        }
        let TypeExpr::Named(name, args, span) = ty else { return Ok(Ty::Unit) };
        let span = *span;
        let no_arguments = || err(span, format!("type `{name}` does not take type arguments"));
        if let Some(bound) = env.get(name) {
            return if args.is_empty() { Ok(bound.clone()) } else { no_arguments() };
        }
        if let Some(builtin) = builtin_type(name) {
            return if args.is_empty() { Ok(builtin) } else { no_arguments() };
        }
        if name == "Bound" {
            // A function with its state: the argument is the type of
            // the function as it is called.
            let [function] = args.as_slice() else {
                return err(span, format!("type `Bound` needs 1 type argument, but {} were given", args.len()));
            };
            let function = match function {
                TypeExpr::Fn(..) => self.resolve(function, env)?,
                other => return err(other.span(), "`Bound` takes the type of a function, as in `Bound<fn(i32) -> i32>`"),
            };
            let ty = Ty::Bound(Box::new(function));
            self.bound_types.insert(ty.to_string(), ty.clone());
            return Ok(ty);
        }
        let unit_argument = |span: Span| err(span, "`()` cannot be used as a type argument");
        if name == "List" || name == "Arena" || name == "Handle" || name == "Shared" {
            let [element] = args.as_slice() else {
                return err(span, format!("type `{name}` needs 1 type argument, but {} were given", args.len()));
            };
            if let TypeExpr::Unit(span) = element {
                return unit_argument(*span);
            }
            self.behind_list += 1;
            let element = self.resolve(element, env);
            self.behind_list -= 1;
            let element = element?;
            let (key, boxed) = (element.to_string(), Box::new(element.clone()));
            return Ok(match name.as_str() {
                "List" => {
                    self.lists.insert(key, element);
                    Ty::List(boxed)
                }
                "Arena" => {
                    self.arenas.insert(key, element);
                    Ty::Arena(boxed)
                }
                "Shared" => {
                    self.shareds.insert(key, element);
                    Ty::Shared(boxed)
                }
                _ => {
                    self.handles.insert(key, element);
                    Ty::Handle(boxed)
                }
            });
        }
        let Some(&(is_struct, arity)) = self.kinds.get(name) else {
            return err(span, format!("unknown type `{name}`"));
        };
        if arity == 0 {
            if !args.is_empty() {
                return no_arguments();
            }
            return Ok(if is_struct { Ty::Struct(name.clone()) } else { Ty::Enum(name.clone()) });
        }
        if args.len() != arity {
            let message = format!("type `{name}` needs {arity} type argument{}, but {} were given", plural(arity), args.len());
            return err(span, message);
        }
        let mut resolved = Vec::new();
        for arg in args {
            if let TypeExpr::Unit(span) = arg {
                return unit_argument(*span);
            }
            resolved.push(self.resolve(arg, env)?);
        }
        self.instantiate(name, resolved, span)
    }

    /// Returns the instance of a generic type for the given type arguments.
    fn instantiate(&mut self, name: &str, args: Vec<Ty>, span: Span) -> Result<Ty> {
        // Written `()` is refused where it is written; this is the one
        // that a call or a value decided.
        if args.contains(&Ty::Unit) {
            return err(span, format!("`()` cannot be used as a type argument of `{name}`: a function that returns nothing gives no value to keep"));
        }
        let instance = instance_name(name, &args);
        let is_struct = self.kinds[name].0;
        let ty = if is_struct { Ty::Struct(instance.clone()) } else { Ty::Enum(instance.clone()) };
        if self.in_progress.contains(&instance) {
            if self.behind_list > 0 {
                return Ok(ty);
            }
            return err(span, format!("type `{instance}` contains itself, so it has no finite size"));
        }
        if self.instances.contains_key(&instance) {
            return Ok(ty);
        }
        if instance.len() > MAX_INSTANCE_NAME {
            return err(span, format!("type `{name}` is used with type arguments that are nested too deeply"));
        }
        self.instances.insert(instance.clone(), (name.to_string(), args.clone()));
        self.in_progress.push(instance.clone());
        let result = if is_struct {
            let decl = self.generic_structs[name].clone();
            let env: Env = decl.generics.iter().cloned().zip(args).collect();
            self.struct_info(&decl, &env).map(|info| {
                self.structs.insert(instance.clone(), info);
            })
        } else {
            let decl = self.generic_enums[name].clone();
            let env: Env = decl.generics.iter().cloned().zip(args).collect();
            self.enum_info(&decl, &env).map(|info| {
                self.enums.insert(instance.clone(), info);
            })
        };
        self.in_progress.pop();
        if result.is_err() {
            self.instances.remove(&instance);
        }
        result.map(|()| ty)
    }

    /// Returns the name of the instance of a generic function for the
    /// given type arguments. A new instance is queued for checking.
    fn instantiate_fn(&mut self, name: &str, args: Vec<Ty>, span: Span) -> Result<String> {
        let instance = instance_name(name, &args);
        if self.fns.contains_key(&instance) {
            return Ok(instance);
        }
        if instance.len() > MAX_INSTANCE_NAME {
            return err(span, format!("function `{name}` is used with type arguments that are nested too deeply"));
        }
        // The functions that the language writes for every type read
        // every field, so they would be a way around a private one: a
        // value in a mutex could be printed with the lock not held.
        if let "equal" | "hash" | "compare" | "to_string" | "clone" | "shared_unique" = name {
            let reads_shared = !matches!(name, "clone" | "shared_unique");
            if let Some(found) = args.first().and_then(|ty| self.private_in(ty, reads_shared)) {
                let what = match name {
                    "clone" => "cloned".to_string(),
                    "shared_unique" => "written to inside a `Shared`, which copies it for the owner that writes".to_string(),
                    "to_string" => "printed or made into text".to_string(),
                    other => format!("given to `{other}`"),
                };
                return err(span, format!("a `{}` cannot be {what}: `{found}` has a private field, which only its module reads; use a function of that module", args[0]));
            }
        }
        // A copy of a value with a `Drop` would be given to `drop` as
        // well: a file would be closed twice.
        if let ("clone" | "shared_unique", Some(found)) = (name, args.first().and_then(|ty| self.destructor_in(ty))) {
            let message = if name == "clone" {
                format!("a `{}` cannot be cloned: `{found}` has a `Drop`, and a copy would be given to it as well; share the value with `shared_new`, or make another", args[0])
            } else {
                format!("a `{}` inside a `Shared` cannot be written to: an owner that writes takes a copy of its own, and `{found}` has a `Drop`, which a copy would be given to as well", args[0])
            };
            return err(span, message);
        }
        let decl = &self.generic_fns[name];
        let decl = decl.clone();
        // A function that returns nothing gives no value, so a type
        // parameter that stands for nothing may only be what a function
        // returns.
        for (param, arg) in decl.generics.iter().zip(&args) {
            if *arg != Ty::Unit {
                continue;
            }
            let held = decl.params.iter().any(|p| holds(&p.ty, param, false)) || decl.ret.as_ref().is_some_and(|ret| holds(ret, param, true));
            if held {
                return err(span, format!("function `{name}` would have to keep a value for `{param}`, and there is none: what is given for it returns nothing"));
            }
        }
        let env: Env = decl.generics.iter().cloned().zip(args.iter().cloned()).collect();
        let sig = self.decl_sig(&decl, &env)?;
        self.fns.insert(instance.clone(), sig);
        if name == "list_try_pop" {
            // Its expansion calls these two.
            self.instantiate_fn("list_len", args.clone(), span)?;
            self.instantiate_fn("list_pop", args.clone(), span)?;
        }
        if !is_builtin_generic(name) {
            self.pending.push((instance.clone(), name.to_string(), args));
        }
        Ok(instance)
    }

    /// The value of the constant `name`. `stack` are the constants whose
    /// values are being found out, each of which needs the next one.
    fn constant(&mut self, name: &str, stack: &mut Vec<String>) -> Result<(Ty, Const)> {
        if let Some(known) = self.consts.get(name) {
            return Ok(known.clone());
        }
        let decl = self.const_decls[name].clone();
        if stack.iter().any(|other| other == name) {
            return err(decl.name_span, format!("the value of constant `{name}` needs the value of `{name}` itself"));
        }
        let declared = self.resolve(&decl.ty, &Env::new())?;
        if !self.const_type(&declared) {
            let message = format!("a constant can be an `i32`, `i64`, `f64`, `bool`, `str` or a struct of these, not `{declared}`");
            return err(decl.ty.span(), message);
        }
        stack.push(name.to_string());
        let value = self.const_of_type(&decl.value, &declared, decl.module, stack)?;
        stack.pop();
        self.consts.insert(name.to_string(), (declared.clone(), value.clone()));
        Ok((declared, value))
    }

    /// True for a type that a constant can have.
    fn const_type(&self, ty: &Ty) -> bool {
        match ty {
            Ty::I32 | Ty::I64 | Ty::F64 | Ty::Bool | Ty::Str => true,
            // A constant is written out again wherever it is used, and
            // each of those would be given to `drop`.
            Ty::Struct(name) => !self.has_destructor(name) && self.structs[name].fields.iter().all(|(_, ty)| self.const_type(ty)),
            _ => false,
        }
    }

    /// Works out an expression of a constant that has to have the type `wanted`.
    fn const_of_type(&mut self, expr: &Expr, wanted: &Ty, module: usize, stack: &mut Vec<String>) -> Result<Const> {
        let (found, value) = self.const_value(expr, module, stack)?;
        // A whole number that is written out takes the type that is wanted.
        let found = match found {
            Ty::Unknown if wanted.is_int() => wanted.clone(),
            Ty::Unknown => Ty::I32,
            other => other,
        };
        if found != *wanted {
            return err(expr.span, format!("expected `{wanted}`, found `{found}`"));
        }
        let value = match (&expr.kind, value) {
            (ExprKind::Bits(_), Const::Int(number)) => Const::Int(bits_as(number, wanted)),
            (_, value) => value,
        };
        if let Const::Int(number) = &value {
            Self::const_fits(*number, wanted, expr.span)?;
        }
        Ok(value)
    }

    fn const_fits(number: i128, ty: &Ty, span: Span) -> Result<()> {
        let (min, max) = if *ty == Ty::I32 { (i32::MIN as i128, i32::MAX as i128) } else { (i64::MIN as i128, i64::MAX as i128) };
        if number < min || number > max {
            let ty = if *ty == Ty::I32 { Ty::I32 } else { Ty::I64 };
            return err(span, format!("the value `{number}` does not fit in `{ty}`"));
        }
        Ok(())
    }

    /// Works out an expression of a constant. A whole number that is
    /// written out has the type `Unknown` until something decides it.
    fn const_value(&mut self, expr: &Expr, module: usize, stack: &mut Vec<String>) -> Result<(Ty, Const)> {
        let span = expr.span;
        let not_constant = || err(span, "the value of a constant is made of literals, operators and other constants only");
        match &expr.kind {
            ExprKind::Int(number) | ExprKind::Bits(number) => Ok((Ty::Unknown, Const::Int(*number))),
            ExprKind::Float(number) => Ok((Ty::F64, Const::Float(*number))),
            ExprKind::Bool(value) => Ok((Ty::Bool, Const::Bool(*value))),
            ExprKind::Str(text) => Ok((Ty::Str, Const::Str(text.clone()))),
            ExprKind::Ident(name) => {
                let full = self.names.full(module, name, span, "constant")?;
                if !self.const_decls.contains_key(&full) {
                    return not_constant();
                }
                self.constant(&full, stack)
            }
            ExprKind::StructLit { name, fields } => {
                let Some(info) = self.structs.get(name).cloned() else {
                    return err(span, format!("`{name}` is not a struct without type parameters, so it cannot be a constant"));
                };
                let mut values = Vec::new();
                for (field, ty) in &info.fields {
                    let mut given = fields.iter().filter(|(given, _, _)| given == field);
                    let (Some((_, value, _)), None) = (given.next(), given.next()) else {
                        return err(span, format!("this constant has to give field `{field}` of struct `{name}` once"));
                    };
                    values.push((field.clone(), self.const_of_type(value, ty, module, stack)?));
                }
                if let Some((private, _, at)) = fields.iter().find(|(given, _, _)| self.is_private(module, name, given)) {
                    return err(*at, format!("field `{private}` of `{name}` is private, so only the module of the struct makes one"));
                }
                if let Some((unknown, _, at)) = fields.iter().find(|(given, _, _)| !info.fields.iter().any(|(field, _)| field == given)) {
                    return err(*at, format!("struct `{name}` has no field `{unknown}`"));
                }
                Ok((Ty::Struct(name.clone()), Const::Struct(name.clone(), values)))
            }
            // A field of a constant struct.
            ExprKind::Field(base, name) if !matches!(&base.kind, ExprKind::Ident(qualifier) if self.names.is_qualifier(module, qualifier)) => {
                let (ty, value) = self.const_value(base, module, stack)?;
                let (Ty::Struct(struct_name), Const::Struct(_, values)) = (&ty, value) else { return not_constant() };
                if self.is_private(module, struct_name, name) {
                    return err(span, format!("field `{name}` of `{struct_name}` is private: only the module of the struct reads or writes it"));
                }
                let Some(index) = values.iter().position(|(field, _)| field == name) else {
                    return err(span, format!("struct `{struct_name}` has no field `{name}`"));
                };
                Ok((self.structs[struct_name].fields[index].1.clone(), values[index].1.clone()))
            }
            ExprKind::Field(base, name) => {
                let ExprKind::Ident(qualifier) = &base.kind else { return not_constant() };
                let full = self.names.full(module, &format!("{qualifier}.{name}"), span, "constant")?;
                if !self.const_decls.contains_key(&full) {
                    return not_constant();
                }
                self.constant(&full, stack)
            }
            ExprKind::Unary(op, operand) => {
                let (ty, value) = self.const_value(operand, module, stack)?;
                match (op, value) {
                    (UnOp::Neg, Const::Int(number)) => Ok((ty, Const::Int(-number))),
                    (UnOp::Neg, Const::Float(number)) => Ok((ty, Const::Float(-number))),
                    (UnOp::Not, Const::Bool(value)) => Ok((ty, Const::Bool(!value))),
                    (UnOp::Neg, _) => err(span, "operator `-` needs a number"),
                    (UnOp::Not, _) => err(span, "operator `!` needs a `bool`"),
                }
            }
            ExprKind::Binary(op, lhs, rhs) => {
                let (left_ty, left) = self.const_value(lhs, module, stack)?;
                let (right_ty, right) = self.const_value(rhs, module, stack)?;
                let ty = match (&left_ty, &right_ty) {
                    (Ty::Unknown, other) | (other, Ty::Unknown) => other.clone(),
                    _ if left_ty == right_ty => left_ty.clone(),
                    _ => {
                        let message = format!(
                            "operator `{}` needs both sides to have the same type, found `{left_ty}` and `{right_ty}`",
                            op.symbol()
                        );
                        return err(span, message);
                    }
                };
                let order = |ordering: Option<std::cmp::Ordering>| {
                    use std::cmp::Ordering::*;
                    Const::Bool(match op {
                        BinOp::Eq => ordering == Some(Equal),
                        BinOp::Ne => ordering != Some(Equal),
                        BinOp::Lt => ordering == Some(Less),
                        BinOp::Le => matches!(ordering, Some(Less | Equal)),
                        BinOp::Gt => ordering == Some(Greater),
                        _ => matches!(ordering, Some(Greater | Equal)),
                    })
                };
                match (op, left, right) {
                    (BinOp::And, Const::Bool(a), Const::Bool(b)) => Ok((Ty::Bool, Const::Bool(a && b))),
                    (BinOp::Or, Const::Bool(a), Const::Bool(b)) => Ok((Ty::Bool, Const::Bool(a || b))),
                    (BinOp::Eq, Const::Bool(a), Const::Bool(b)) => Ok((Ty::Bool, Const::Bool(a == b))),
                    (BinOp::Ne, Const::Bool(a), Const::Bool(b)) => Ok((Ty::Bool, Const::Bool(a != b))),
                    (_, Const::Int(a), Const::Int(b)) if op.is_arith() => {
                        if matches!(op, BinOp::Div | BinOp::Rem) && b == 0 {
                            return err(span, "this constant divides by zero");
                        }
                        // The bits of a value in the width of the type: a
                        // number that is written out has 64 until something
                        // decides its type.
                        let width: u32 = if ty == Ty::I32 { 32 } else { 64 };
                        let wrap = |n: i128| if width == 32 { n as i32 as i128 } else { n as i64 as i128 };
                        if matches!(op, BinOp::Shl | BinOp::Shr | BinOp::Ushr) && !(0..width as i128).contains(&b) {
                            return err(span, format!("this constant shifts by {b}, and `{}` has {width} bits", if width == 32 { "i32" } else { "i64" }));
                        }
                        // Written-out numbers on both sides have no width yet,
                        // and what these operators give depends on it.
                        let needs_width = matches!(op, BinOp::WrapAdd | BinOp::WrapSub | BinOp::WrapMul) || (*op == BinOp::Ushr && a < 0);
                        if ty == Ty::Unknown && needs_width {
                            let message = format!("operator `{}` needs to know the width of its numbers; write `as i32` or `as i64` after one of them", op.symbol());
                            return err(span, message);
                        }
                        let wrap = |n: i128| if ty == Ty::Unknown { n } else { wrap(n) };
                        let number = match op {
                            BinOp::Add => a + b,
                            BinOp::Sub => a - b,
                            BinOp::Mul => a * b,
                            BinOp::Div => a / b,
                            BinOp::Rem => a % b,
                            BinOp::WrapAdd => wrap(a.wrapping_add(b)),
                            BinOp::WrapSub => wrap(a.wrapping_sub(b)),
                            BinOp::WrapMul => wrap(a.wrapping_mul(b)),
                            BinOp::BitAnd => a & b,
                            BinOp::BitOr => a | b,
                            BinOp::BitXor => a ^ b,
                            BinOp::Shl => wrap(a << b),
                            BinOp::Shr => a >> b,
                            BinOp::Ushr if width == 32 => ((a as i32 as u32) >> b) as i32 as i128,
                            BinOp::Ushr => ((a as i64 as u64) >> b) as i64 as i128,
                            _ => unreachable!("not arithmetic"),
                        };
                        Self::const_fits(number, &ty, span)?;
                        Ok((ty, Const::Int(number)))
                    }
                    (_, Const::Float(a), Const::Float(b)) if op.is_arith() => {
                        let number = match op {
                            BinOp::Add => a + b,
                            BinOp::Sub => a - b,
                            BinOp::Mul => a * b,
                            BinOp::Div => a / b,
                            BinOp::Rem => a % b,
                            _ => return err(span, format!("operator `{}` cannot be used with `f64`", op.symbol())),
                        };
                        Ok((ty, Const::Float(number)))
                    }
                    (_, Const::Int(a), Const::Int(b)) if !matches!(op, BinOp::And | BinOp::Or) => Ok((Ty::Bool, order(Some(a.cmp(&b))))),
                    (_, Const::Float(a), Const::Float(b)) if !matches!(op, BinOp::And | BinOp::Or) => Ok((Ty::Bool, order(a.partial_cmp(&b)))),
                    _ => err(span, format!("operator `{}` cannot be used with `{ty}` in a constant", op.symbol())),
                }
            }
            ExprKind::Cast(operand, to) => {
                let to = self.resolve(to, &Env::new())?;
                let (_, value) = self.const_value(operand, module, stack)?;
                match (value, &to) {
                    (Const::Int(number), Ty::I32 | Ty::I64) => {
                        Self::const_fits(number, &to, span)?;
                        Ok((to, Const::Int(number)))
                    }
                    (Const::Int(number), Ty::F64) => Ok((to, Const::Float(number as f64))),
                    (Const::Float(number), Ty::F64) => Ok((to, Const::Float(number))),
                    (Const::Float(number), Ty::I32 | Ty::I64) => {
                        let (min, max) = if to == Ty::I32 { (i32::MIN as f64, i32::MAX as f64) } else { (i64::MIN as f64, i64::MAX as f64) };
                        if !(number.trunc() >= min && number.trunc() <= max) {
                            return err(span, format!("the value `{number}` does not fit in `{to}`"));
                        }
                        Ok((to, Const::Int(number.trunc() as i128)))
                    }
                    _ => err(span, format!("a constant cannot be converted to `{to}`")),
                }
            }
            _ => not_constant(),
        }
    }

    /// True if `module` may not name this field: it is declared
    /// `private` in another module. `struct_name` may be an instance of
    /// a generic struct.
    fn is_private(&self, module: usize, struct_name: &str, field: &str) -> bool {
        let declared = struct_name.split('<').next().unwrap_or(struct_name);
        matches!(self.private_fields.get(declared), Some((home, fields)) if *home != module && fields.iter().any(|name| name == field))
    }

    /// A field, parameter or payload type; `()` is not allowed there.
    fn member(&mut self, ty: &TypeExpr, env: &Env) -> Result<Ty> {
        match ty {
            TypeExpr::Unit(span) => err(*span, "`()` cannot be used as the type of a field or parameter"),
            named => self.resolve(named, env),
        }
    }

    fn struct_info(&mut self, decl: &StructDecl, env: &Env) -> Result<StructInfo> {
        let mut fields: Vec<(String, Ty)> = Vec::new();
        for field in &decl.fields {
            if fields.iter().any(|(name, _)| name == &field.name) {
                return err(field.span, format!("field `{}` is defined more than once", field.name));
            }
            fields.push((field.name.clone(), self.member(&field.ty, env)?));
        }
        Ok(StructInfo { fields })
    }

    fn enum_info(&mut self, decl: &EnumDecl, env: &Env) -> Result<EnumInfo> {
        let mut variants: Vec<(String, Vec<Ty>)> = Vec::new();
        for variant in &decl.variants {
            if variants.iter().any(|(name, _)| name == &variant.name) {
                return err(variant.span, format!("variant `{}` is defined more than once", variant.name));
            }
            let payload = variant.payload.iter().map(|ty| self.member(ty, env)).collect::<Result<Vec<_>>>()?;
            variants.push((variant.name.clone(), payload));
        }
        if variants.is_empty() {
            return err(decl.name_span, format!("enum `{}` needs at least one variant", decl.name));
        }
        Ok(EnumInfo { variants })
    }

    fn fn_sig(&mut self, params: &[Param], ret: &Option<TypeExpr>, env: &Env) -> Result<FnSig> {
        let mut tys = Vec::new();
        let mut seen = HashSet::new();
        for param in params {
            if !seen.insert(&param.name) {
                return err(param.span, format!("parameter `{}` is defined more than once", param.name));
            }
            tys.push(self.member(&param.ty, env)?);
        }
        let ret = match ret {
            None => Ty::Unit,
            Some(ty) => self.resolve(ty, env)?,
        };
        Ok(FnSig { params: tys, modes: params.iter().map(|param| param.mode).collect(), ret, ret_mode: Mode::Own, ret_optional: false })
    }

    /// The signature of a function of the program. One that returns a
    /// borrow returns it from what a borrowed parameter refers to.
    fn decl_sig(&mut self, decl: &FnDecl, env: &Env) -> Result<FnSig> {
        let mut sig = self.fn_sig(&decl.params, &decl.ret, env)?;
        sig.ret_mode = decl.ret_mode;
        sig.ret_optional = decl.ret_optional;
        let span = decl.ret.as_ref().map_or(decl.name_span, |ret| ret.span());
        match decl.ret_mode {
            Mode::Own => {}
            _ if !sig.ret.has_value() => return err(span, "a borrow of `()` cannot be returned"),
            Mode::Shared if sig.modes.iter().all(|mode| *mode == Mode::Own) => {
                let message = format!(
                    "function `{}` returns a borrow, so it needs a `&` or `&mut` parameter that the borrow comes from",
                    decl.name
                );
                return err(span, message);
            }
            Mode::Mut if !sig.modes.contains(&Mode::Mut) => {
                let message =
                    format!("function `{}` returns `&mut`, so it needs a `&mut` parameter that the borrow comes from", decl.name);
                return err(span, message);
            }
            _ => {}
        }
        Ok(sig)
    }
}

const BUILTIN_TYPES: [&str; 12] = ["i32", "i64", "f64", "bool", "str", "String", "Ptr", "List", "Arena", "Handle", "Shared", "Bound"];

/// Built-in functions that trust what C code did, and so can only be
/// called in an `unsafe` block: `string_added` says that C code wrote
/// bytes after the end of a string, and the others read or write the
/// memory at an address.
/// `mut_of(&place)`, written as an argument for a `&mut` parameter
/// inside `unsafe`: see `check_arg`.
pub const MUT_OF: &str = "mut_of";

pub const UNSAFE_FNS: [&str; 18] = [
    "ptr_to_fn",
    "ptr_to_bound",
    "ptr_into_bound",
    "string_added",
    "string_from_ptr",
    "string_from_bytes",
    "ptr_get",
    "ptr_set",
    "ptr_read_i8",
    "ptr_read_u8",
    "ptr_read_i16",
    "ptr_read_u16",
    "ptr_read_u32",
    "ptr_read_f32",
    "ptr_write_i8",
    "ptr_write_i16",
    "ptr_write_u32",
    "ptr_write_f32",
];

/// The built-in trait of the types that have the same layout in C: the
/// numbers, `bool`, `Ptr`, and structs of these. A type parameter with
/// this bound can be used with the functions on addresses.
pub const C_TYPE: &str = "CType";

/// The built-in trait of a struct that has something to do when its
/// owner ends, such as closing a file: `fn drop(self: &mut Self)`.
pub const DROP: &str = "Drop";

/// Built-in generic functions on addresses. `ptr_to` and `ptr_to_mut`
/// give the address of a value, and `list_ptr` the address of the first
/// element of a list, for C code to use. `ptr_get` reads a value from
/// an address and `ptr_set` writes one. They work on the types that have
/// the same layout in C.
pub const PTR_FNS: [&str; 5] = ["ptr_get", "ptr_set", "ptr_to", "ptr_to_mut", "list_ptr"];

/// Built-in functions other than `print`, with their signatures.
///
/// `option_float` and `option_int` are the types `Option<f64>` and
/// `Option<i64>`, which the conversions from text return.
fn builtins(option_float: Ty, option_int: Ty) -> Vec<(&'static str, FnSig)> {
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
        ("string_is_char_start", FnSig::builtin(&[(string(), Shared), (Ty::I32, Own)], Ty::Bool)),
        ("string_eq", FnSig::builtin(&[(string(), Shared), (string(), Shared)], Ty::Bool)),
        ("string_push", FnSig::builtin(&[(string(), Mut), (Ty::I32, Own)], Ty::Unit)),
        ("string_push_str", FnSig::builtin(&[(string(), Mut), (Ty::Str, Own)], Ty::Unit)),
        ("string_append", FnSig::builtin(&[(string(), Mut), (string(), Shared)], Ty::Unit)),
        ("string_slice", FnSig::builtin(&[(string(), Shared), (Ty::I32, Own), (Ty::I32, Own)], string())),
        ("string_push_int", FnSig::builtin(&[(string(), Mut), (Ty::I64, Own)], Ty::Unit)),
        ("string_push_float", FnSig::builtin(&[(string(), Mut), (Ty::F64, Own)], Ty::Unit)),
        ("string_to_float", FnSig::builtin(&[(string(), Shared)], option_float)),
        ("string_to_int", FnSig::builtin(&[(string(), Shared)], option_int)),
        ("ptr_null", FnSig::builtin(&[], Ty::Ptr)),
        ("ptr_is_null", FnSig::builtin(&[(Ty::Ptr, Own)], Ty::Bool)),
        ("string_ptr", FnSig::builtin(&[(string(), Shared)], Ty::Ptr)),
        ("string_spare", FnSig::builtin(&[(string(), Mut), (Ty::I32, Own)], Ty::Ptr)),
        ("string_added", FnSig::builtin(&[(string(), Mut), (Ty::I32, Own)], Ty::Unit)),
        ("string_from_ptr", FnSig::builtin(&[(Ty::Ptr, Own)], string())),
        ("string_from_bytes", FnSig::builtin(&[(Ty::Ptr, Own), (Ty::I32, Own)], string())),
        ("string_cstr", FnSig::builtin(&[(string(), Shared)], Ty::Ptr)),
        ("ptr_offset", FnSig::builtin(&[(Ty::Ptr, Own), (Ty::I64, Own)], Ty::Ptr)),
        ("ptr_read_i8", FnSig::builtin(&[(Ty::Ptr, Own)], Ty::I32)),
        ("ptr_read_u8", FnSig::builtin(&[(Ty::Ptr, Own)], Ty::I32)),
        ("ptr_read_i16", FnSig::builtin(&[(Ty::Ptr, Own)], Ty::I32)),
        ("ptr_read_u16", FnSig::builtin(&[(Ty::Ptr, Own)], Ty::I32)),
        ("ptr_read_u32", FnSig::builtin(&[(Ty::Ptr, Own)], Ty::I64)),
        ("ptr_read_f32", FnSig::builtin(&[(Ty::Ptr, Own)], Ty::F64)),
        ("ptr_write_i8", FnSig::builtin(&[(Ty::Ptr, Own), (Ty::I32, Own)], Ty::Unit)),
        ("ptr_write_i16", FnSig::builtin(&[(Ty::Ptr, Own), (Ty::I32, Own)], Ty::Unit)),
        ("ptr_write_u32", FnSig::builtin(&[(Ty::Ptr, Own), (Ty::I64, Own)], Ty::Unit)),
        ("ptr_write_f32", FnSig::builtin(&[(Ty::Ptr, Own), (Ty::F64, Own)], Ty::Unit)),
        // The argument is the name of a function; see the check of calls.
        ("fn_ptr", FnSig::builtin(&[(Ty::Str, Own)], Ty::Ptr)),
        // A function value as an address, and back; the checker gives
        // these their real types.
        ("fn_to_ptr", FnSig::builtin(&[(Ty::Ptr, Own)], Ty::Ptr)),
        ("ptr_to_fn", FnSig::builtin(&[(Ty::Ptr, Own)], Ty::Ptr)),
        // A function with its state, and one without; the checker
        // gives these their real types too.
        ("bind", FnSig::builtin(&[(Ty::Ptr, Own), (Ty::Ptr, Own)], Ty::Ptr)),
        ("bound", FnSig::builtin(&[(Ty::Ptr, Own)], Ty::Ptr)),
        ("bound_to_ptr", FnSig::builtin(&[(Ty::Ptr, Shared)], Ty::Ptr)),
        ("ptr_to_bound", FnSig::builtin(&[(Ty::Ptr, Own)], Ty::Ptr)),
        ("bound_into_ptr", FnSig::builtin(&[(Ty::Ptr, Own)], Ty::Ptr)),
        ("ptr_into_bound", FnSig::builtin(&[(Ty::Ptr, Own)], Ty::Ptr)),
        (DISTINCT, FnSig::builtin(&[(Ty::I32, Own), (Ty::I32, Own)], Ty::Unit)),
    ]
}

/// Declarations of the built-in generic enums `Option` and `Result`.
/// `?` relies on their shape: the first variant holds the value.
fn prelude() -> Vec<Item> {
    let span = Span::default();
    let named = |name: &str| TypeExpr::Named(name.to_string(), Vec::new(), span);
    let variant = |name: &str, payload: Vec<TypeExpr>| VariantDecl { name: name.to_string(), payload, span };
    let decl = |name: &str, generics: &[&str], variants: Vec<VariantDecl>| {
        let generics = generics.iter().map(|name| name.to_string()).collect();
        Item::Enum(EnumDecl { name: name.to_string(), name_span: span, module: 0, public: false, generics, variants })
    };
    vec![
        decl("Option", &["T"], vec![variant("Some", vec![named("T")]), variant("None", vec![])]),
        decl("Result", &["T", "E"], vec![variant("Ok", vec![named("T")]), variant("Err", vec![named("E")])]),
    ]
}

/// True for a test function: one named `test_...`, in the main file or,
/// as `module.test_...`, in a module.
pub fn is_test_name(name: &str) -> bool {
    !name.contains('<') && name.rsplit('.').next().is_some_and(|short| short.starts_with("test_"))
}

/// Checks a program. With `tests` set, the program is checked as a test
/// file: `main` is optional and every `test_` function must be callable
/// without arguments.
///
/// On success the program holds no generic function any more: each one is
/// replaced by its instances.
pub fn check(prog: &mut Program, tests: bool) -> std::result::Result<Checked, Vec<Diag>> {
    let mut diags = Vec::new();
    let names = match resolve_names(prog) {
        Ok(names) => names,
        Err(diag) => return Err(vec![diag]),
    };
    prog.items.splice(0..0, prelude());
    let mut types = match collect(prog, tests) {
        Ok(types) => types,
        Err(diag) => return Err(vec![diag]),
    };
    types.names = names;
    for item in &prog.items {
        if let Item::Const(decl) = item {
            if let Err(diag) = types.constant(&decl.name, &mut Vec::new()) {
                return Err(vec![diag]);
            }
        }
    }

    // Generic declarations are checked once with their type parameters
    // left open, on a copy of the tables, so that a mistake is reported
    // where it is written and not where the declaration is used.
    let mut open = types.clone();
    let mut open_fns = Vec::new();
    for item in &prog.items {
        let (name, generics, span) = match item {
            Item::Struct(decl) => (&decl.name, &decl.generics, decl.name_span),
            Item::Enum(decl) => (&decl.name, &decl.generics, decl.name_span),
            _ => continue,
        };
        if !generics.is_empty() {
            let args = generics.iter().map(|name| Ty::Param(name.clone())).collect();
            if let Err(diag) = open.instantiate(name, args, span) {
                diags.push(diag);
            }
        }
    }
    for item in &prog.items {
        let Item::Fn(decl) = item else { continue };
        if decl.generics.is_empty() {
            continue;
        }
        let env: Env = decl.generics.iter().map(|name| (name.clone(), Ty::Param(name.clone()))).collect();
        match open.decl_sig(decl, &env) {
            Ok(sig) => {
                open.fns.insert(decl.name.clone(), sig);
                open_fns.push((decl.clone(), env));
            }
            Err(diag) => diags.push(diag),
        }
    }
    let mut open_prog = Program::default();
    for (mut decl, env) in open_fns {
        match check_fn(&mut open, &mut decl, env) {
            Ok(()) => open_prog.items.push(Item::Fn(decl)),
            Err(diag) => diags.push(diag),
        }
    }

    for item in &mut prog.items {
        if let Item::Fn(decl) = item {
            if decl.generics.is_empty() {
                if let Err(diag) = check_fn(&mut types, decl, Env::new()) {
                    diags.push(diag);
                }
            }
        }
    }
    // The methods of every `impl` are functions of their own.
    let mut methods = Vec::new();
    for (mut decl, env) in std::mem::take(&mut types.impl_fns) {
        match check_fn(&mut types, &mut decl, env) {
            Ok(()) => methods.push(Item::Fn(decl)),
            Err(diag) => diags.push(diag),
        }
    }
    prog.items.retain(|item| !matches!(item, Item::Trait(_) | Item::Impl(_) | Item::Const(_)));
    prog.items.extend(methods);
    if !diags.is_empty() {
        return Err(diags);
    }

    // Check every instance of a generic function that the program uses.
    // Checking one instance can ask for more.
    let mut instances = Vec::new();
    while let Some((instance, name, args)) = types.pending.pop() {
        let mut decl = types.generic_fns[&name].clone();
        let env: Env = std::mem::take(&mut decl.generics).into_iter().zip(args).collect();
        decl.name = instance;
        match check_fn(&mut types, &mut decl, env) {
            Ok(()) => instances.push(Item::Fn(decl)),
            Err(mut diag) => {
                let place = if decl.name.len() > 60 { format!("an instance of `{name}`") } else { format!("`{}`", decl.name) };
                diag.msg = format!("{} (in {place})", diag.msg);
                diags.push(diag);
            }
        }
    }
    if !diags.is_empty() {
        return Err(diags);
    }
    prog.items.retain(|item| !matches!(item, Item::Fn(decl) if !decl.generics.is_empty()));
    prog.items.extend(instances);
    Ok(Checked { types, generic: (open_prog, open) })
}

fn check_fn(types: &mut Types, decl: &mut FnDecl, env: Env) -> Result<()> {
    let sig = types.fns[&decl.name].clone();
    let module = decl.module;
    let mut checker = Checker {
        types,
        env,
        bounds: decl.bounds.clone(),
        unsafe_depth: 0,
        wanted_fn: None,
        module,
        scopes: vec![HashMap::new()],
        ret: sig.ret.clone(),
        ret_mode: sig.ret_mode,
        tail_borrow: sig.ret_mode != Mode::Own,
        ret_optional: sig.ret_optional,
        optional_at: None,
        optional_match: false,
        loops: Vec::new(),
        solving: Default::default(),
        infer_failed: Default::default(),
        placeholders: Default::default(),
    };
    checker.check_fn(decl, &sig)
}

/// Builds the tables of structs, enums and function signatures.
fn collect(prog: &Program, tests: bool) -> Result<Types> {
    let mut types = Types::default();

    for item in &prog.items {
        let (name, span, generics, is_struct) = match item {
            Item::Struct(decl) => (&decl.name, decl.name_span, &decl.generics, true),
            Item::Enum(decl) => (&decl.name, decl.name_span, &decl.generics, false),
            _ => continue,
        };
        if BUILTIN_TYPES.contains(&name.as_str()) {
            return err(span, format!("`{name}` is a built-in type and cannot be redefined"));
        }
        if types.kinds.insert(name.clone(), (is_struct, generics.len())).is_some() {
            if name == "Option" || name == "Result" {
                return err(span, format!("`{name}` is a built-in type and cannot be redefined"));
            }
            return err(span, format!("type `{name}` is defined more than once"));
        }
    }

    let no_types = Env::new();
    let mut type_spans: Vec<(&str, Span)> = Vec::new();
    for item in &prog.items {
        if let Item::Struct(decl) = item {
            let private: Vec<String> = decl.fields.iter().filter(|field| field.private).map(|field| field.name.clone()).collect();
            if !private.is_empty() {
                types.private_fields.insert(decl.name.clone(), (decl.module, private));
            }
        }
        match item {
            Item::Struct(decl) if !decl.generics.is_empty() => {
                types.generic_structs.insert(decl.name.clone(), decl.clone());
            }
            Item::Enum(decl) if !decl.generics.is_empty() => {
                types.generic_enums.insert(decl.name.clone(), decl.clone());
            }
            _ => {}
        }
    }
    for item in &prog.items {
        match item {
            Item::Struct(decl) if decl.generics.is_empty() => {
                let info = types.struct_info(decl, &no_types)?;
                types.structs.insert(decl.name.clone(), info);
                type_spans.push((&decl.name, decl.name_span));
            }
            Item::Enum(decl) if decl.generics.is_empty() => {
                let info = types.enum_info(decl, &no_types)?;
                types.enums.insert(decl.name.clone(), info);
                type_spans.push((&decl.name, decl.name_span));
            }
            _ => {}
        }
    }

    // A type that contains itself by value has no finite size.
    for (name, span) in &type_spans {
        let mut path = HashSet::new();
        if contains_itself(&types, name, name, &mut path) {
            return err(*span, format!("type `{name}` contains itself, so it has no finite size"));
        }
    }

    let option_float = types.instantiate("Option", vec![Ty::F64], Span::default())?;
    let option_int = types.instantiate("Option", vec![Ty::I64], Span::default())?;
    for (name, sig) in builtins(option_float, option_int) {
        types.fns.insert(name.into(), sig);
    }
    for decl in list_fns() {
        types.generic_fns.insert(decl.name.clone(), decl);
    }

    // The built-in trait of the types that C has too.
    let c_type = TraitDecl { name: C_TYPE.to_string(), name_span: Span::default(), module: 0, public: true, methods: Vec::new() };
    types.traits.insert(c_type.name.clone(), c_type);
    let this = Param { name: "self".to_string(), ty: TypeExpr::Named("Self".to_string(), Vec::new(), Span::default()), mode: Mode::Mut, span: Span::default() };
    let drop = TraitMethod { name: "drop".to_string(), name_span: Span::default(), params: vec![this], ret: None };
    types.traits.insert(DROP.to_string(), TraitDecl { name: DROP.to_string(), name_span: Span::default(), module: 0, public: true, methods: vec![drop] });
    for item in &prog.items {
        let Item::Trait(decl) = item else { continue };
        if types.kinds.contains_key(&decl.name) || types.traits.contains_key(&decl.name) {
            return err(decl.name_span, format!("`{}` is defined more than once", decl.name));
        }
        let mut seen = HashSet::new();
        for method in &decl.methods {
            if !seen.insert(&method.name) {
                return err(method.name_span, format!("method `{}` is defined more than once", method.name));
            }
            // The value that the method is called on comes first.
            let own = |ty: &TypeExpr| matches!(ty, TypeExpr::Named(name, args, _) if name == "Self" && args.is_empty());
            if !method.params.first().is_some_and(|param| param.name == "self" && own(&param.ty)) {
                let message = format!(
                    "the first parameter of method `{}` must be `self: Self`, `self: &Self` or `self: &mut Self`",
                    method.name
                );
                return err(method.name_span, message);
            }
        }
        types.traits.insert(decl.name.clone(), decl.clone());
    }

    let mut main_span = None;
    let mut has_test = false;
    for item in &prog.items {
        let Item::Fn(decl) = item else { continue };
        for bound in &decl.bounds {
            if !types.traits.contains_key(&bound.trait_name) {
                return err(bound.span, format!("unknown trait `{}`", bound.trait_name));
            }
        }
        if decl.name == "print" || types.fns.contains_key(&decl.name) || types.generic_fns.contains_key(&decl.name) {
            let builtin = decl.name == "print"
                || is_builtin_generic(&decl.name)
                || builtins(Ty::Unit, Ty::Unit).iter().any(|(name, _)| *name == decl.name);
            let reason = if builtin { "is a built-in function" } else { "is defined more than once" };
            return err(decl.name_span, format!("function `{}` {reason}", decl.name));
        }
        let is_test = tests && is_test_name(&decl.name);
        if !decl.generics.is_empty() {
            if decl.name == "main" || is_test {
                return err(decl.name_span, format!("function `{}` cannot have type parameters", decl.name));
            }
            types.generic_fns.insert(decl.name.clone(), decl.clone());
            continue;
        }
        let sig = types.decl_sig(decl, &no_types)?;
        if decl.name == "main" {
            main_span = Some(decl.name_span);
            if !sig.params.is_empty() {
                return err(decl.name_span, "`main` cannot take parameters");
            }
            if !matches!(sig.ret, Ty::Unit | Ty::I32) {
                return err(decl.name_span, "`main` must return nothing or `i32`");
            }
        }
        if is_test {
            has_test = true;
            if !sig.params.is_empty() || sig.ret != Ty::Unit {
                let message = format!("test function `{}` must take no parameters and return nothing", decl.name);
                return err(decl.name_span, message);
            }
        }
        types.fns.insert(decl.name.clone(), sig);
    }

    // Which structs have a `Drop` is known before anything asks what a
    // type can do; what is wrong with an `impl` is reported further down.
    for item in &prog.items {
        let Item::Impl(decl) = item else { continue };
        if decl.trait_name == DROP {
            if let Ok(Ty::Struct(name)) = types.member(&decl.ty, &no_types) {
                types.destructors.insert(name);
            }
        }
    }

    // Functions written in C. Values cross to C as they are, so only the
    // types that C has too are allowed.
    for item in &prog.items {
        let Item::Extern(decl) = item else { continue };
        if decl.name == "print" || types.fns.contains_key(&decl.name) || types.generic_fns.contains_key(&decl.name) {
            return err(decl.name_span, format!("function `{}` is defined more than once", decl.name));
        }
        // A C expression is not a function of the program; the function
        // written for it is named after the declaration.
        let mut decl = decl.clone();
        if decl.expr.is_some() {
            decl.symbol = format!("x_{}", decl.name.replace('.', "__"));
        }
        let decl = &decl;
        // Names that the program itself is built from.
        let symbol = decl.symbol.as_str();
        if symbol == "main" || symbol.starts_with("nxrt_") || symbol.starts_with("nxin_") || symbol.starts_with("nxffi_") {
            let message = format!("`{symbol}` cannot be declared as a C function, because the compiled program uses this name itself");
            return err(decl.name_span, message);
        }
        let sig = types.fn_sig(&decl.params, &decl.ret, &no_types)?;
        for (param, ty) in decl.params.iter().zip(&sig.params) {
            if param.mode != Mode::Own {
                return err(param.span, "a C function cannot take a borrow; pass a `Ptr`, as `string_ptr` gives");
            }
            if *ty != Ty::Str && !types.c_layout(ty) {
                let message = format!(
                    "a C function cannot take a `{ty}`; the types it can take are `i32`, `i64`, `f64`, `bool`, `str`, `Ptr`, and structs of these"
                );
                return err(param.span, message);
            }
            if decl.variadic && matches!(ty, Ty::Struct(_)) {
                return err(param.span, "a C function that takes `...` cannot take a struct by value; pass its address with `ptr_to`");
            }
        }
        if sig.ret != Ty::Unit && !types.c_layout(&sig.ret) {
            let message = format!(
                "a C function cannot return a `{}`; the types it can return are `i32`, `i64`, `f64`, `bool`, `Ptr`, and structs of these",
                sig.ret
            );
            return err(decl.name_span, message);
        }
        if decl.variadic && matches!(sig.ret, Ty::Struct(_)) {
            return err(decl.name_span, "a C function that takes `...` cannot return a struct");
        }
        // The compiled program calls `printf` itself, in one way.
        if symbol == "printf" && !(decl.variadic && sig.params == [Ty::Str] && sig.ret == Ty::I32) {
            return err(decl.name_span, "`printf` is declared as `extern fn printf(format: str, ...) -> i32`");
        }
        // Two declarations of one C function must agree.
        if let Some(other) = types.externs.values().find(|other| other.symbol == decl.symbol) {
            let first = &types.fns[&other.name];
            if first.params != sig.params || first.ret != sig.ret || other.variadic != decl.variadic {
                let message = format!(
                    "C function `{}` is declared in another module as `{}`",
                    decl.symbol,
                    describe_sig(&other.symbol, first)
                );
                return err(decl.name_span, message);
            }
        }
        types.fns.insert(decl.name.clone(), sig);
        types.externs.insert(decl.name.clone(), decl.clone());
    }

    for item in &prog.items {
        let Item::Const(decl) = item else { continue };
        let name = &decl.name;
        let taken = name == "print"
            || types.fns.contains_key(name)
            || types.generic_fns.contains_key(name)
            || types.kinds.contains_key(name)
            || types.traits.contains_key(name)
            || types.const_decls.contains_key(name);
        if taken {
            return err(decl.name_span, format!("`{name}` is defined more than once"));
        }
        types.const_decls.insert(name.clone(), decl.clone());
    }

    for item in &prog.items {
        let Item::Impl(decl) = item else { continue };
        let Some(wanted) = types.traits.get(&decl.trait_name).cloned() else {
            return err(decl.trait_span, format!("unknown trait `{}`", decl.trait_name));
        };
        if wanted.name == C_TYPE {
            return err(decl.trait_span, "`CType` is built in: a type has it when C has the type too, and it cannot be implemented");
        }
        let own = types.member(&decl.ty, &no_types)?;
        if wanted.name == DROP {
            let Ty::Struct(name) = &own else {
                return err(decl.trait_span, format!("`Drop` is for a struct, and `{own}` is not one; put the value in a struct that has the `impl`"));
            };
            types.destructors.insert(name.clone());
        }
        if !types.impls.insert((wanted.name.clone(), own.to_string())) {
            return err(decl.trait_span, format!("trait `{}` is implemented for `{own}` more than once", wanted.name));
        }
        let env: Env = [("Self".to_string(), own.clone())].into_iter().collect();
        let mut seen = HashSet::new();
        for method in &decl.methods {
            let Some(declared) = wanted.methods.iter().find(|declared| declared.name == method.name) else {
                return err(method.name_span, format!("trait `{}` has no method `{}`", wanted.name, method.name));
            };
            if !seen.insert(&method.name) {
                return err(method.name_span, format!("method `{}` is defined more than once", method.name));
            }
            let expected = types.fn_sig(&declared.params, &declared.ret, &env)?;
            let found = types.fn_sig(&method.params, &method.ret, &env)?;
            if expected.params != found.params || expected.modes != found.modes || expected.ret != found.ret {
                let message = format!(
                    "method `{}` does not match trait `{}`, which declares it as `{}`",
                    method.name,
                    wanted.name,
                    describe_sig(&declared.name, &expected)
                );
                return err(method.name_span, message);
            }
            let name = instance_name(&format!("{}.{}", wanted.name, method.name), std::slice::from_ref(&own));
            types.fns.insert(name.clone(), found);
            types.impl_fns.push((FnDecl { name, ..method.clone() }, env.clone()));
        }
        if let Some(missing) = wanted.methods.iter().find(|declared| !seen.contains(&declared.name)) {
            let message = format!("this `impl` of trait `{}` for `{own}` has no method `{}`", wanted.name, missing.name);
            return err(decl.trait_span, message);
        }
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
    types: &'a mut Types,
    /// The type parameters of the function being checked.
    env: Env,
    /// The traits that its type parameters implement.
    bounds: Vec<Bound>,
    /// How many `unsafe` blocks are open around the current expression.
    unsafe_depth: usize,
    /// The types of the first parameters that a function named as a
    /// value is wanted to have, where no whole type is expected: what
    /// decides the type arguments of a generic function there.
    wanted_fn: Option<Vec<Ty>>,
    /// The module that declares the function being checked.
    module: usize,
    /// Variable name -> (type, declared with `let mut`, how it was passed).
    scopes: Vec<HashMap<String, (Ty, bool, Mode)>>,
    ret: Ty,
    /// `Shared` or `Mut` if the function returns a borrow.
    ret_mode: Mode,
    /// Set until the body of such a function is entered: the value that
    /// ends the body is the borrow it returns.
    tail_borrow: bool,
    /// The function returns `Option<&T>`.
    ret_optional: bool,
    /// Where a call that returns `Option<&T>` may stand: it is the value
    /// of a `match`, or it is returned as it is.
    optional_at: Option<Span>,
    /// Set while the arms of a `match` on such a call are checked: the
    /// name that `Option.Some(name)` gives is the borrow.
    optional_match: bool,
    /// One entry per enclosing loop; true once a `break` targets it.
    loops: Vec<bool>,
    /// Set while the code after a `let` is read to find out a type that
    /// the `let` alone does not decide. An unknown type argument is then
    /// a placeholder named `?0`, `?1`, ..., and this map records what each
    /// placeholder has to be.
    solving: std::cell::RefCell<Option<HashMap<String, Ty>>>,
    /// Set when a type argument could not be inferred.
    infer_failed: std::cell::Cell<bool>,
    /// How many placeholders have been made.
    placeholders: std::cell::Cell<usize>,
}

/// A number that was written in base 16 or 2, as a value of `ty`. One
/// that is too large for the type but has no more bits than it is the
/// number with those bits: `0xffffffff` is -1 as an `i32`. Anything
/// else is left as it is, for the test of the range to refuse.
fn bits_as(value: i128, ty: &Ty) -> i128 {
    match ty {
        Ty::I32 if (0..=u32::MAX as i128).contains(&value) => value as u32 as i32 as i128,
        Ty::I64 if (0..=u64::MAX as i128).contains(&value) => value as u64 as i64 as i128,
        _ => value,
    }
}

fn is_untyped_int(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Int(_) | ExprKind::Bits(_) => true,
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

    fn resolve(&mut self, ty: &TypeExpr) -> Result<Ty> {
        self.types.resolve(ty, &self.env)
    }

    fn unify(&self, expected: &Ty, actual: &Ty, span: Span) -> Result<()> {
        if actual == &Ty::Never || expected == actual || self.solve(expected, actual) {
            Ok(())
        } else {
            err(span, format!("expected `{expected}`, found `{actual}`"))
        }
    }

    /// While a type is being found out from later code: makes two types
    /// equal by deciding placeholders, if that is possible.
    fn solve(&self, a: &Ty, b: &Ty) -> bool {
        let mut solving = self.solving.borrow_mut();
        let Some(solutions) = solving.as_mut() else { return false };
        fn go(types: &Types, solutions: &mut HashMap<String, Ty>, a: &Ty, b: &Ty) -> bool {
            let placeholder = |ty: &Ty| matches!(ty, Ty::Param(name) if name.starts_with('?'));
            match (a, b) {
                _ if a == b => true,
                (Ty::Param(name), other) | (other, Ty::Param(name)) if name.starts_with('?') => {
                    match solutions.get(name).cloned() {
                        Some(known) => go(types, solutions, &known, other),
                        None => {
                            if !placeholder(other) {
                                solutions.insert(name.clone(), other.clone());
                            }
                            true
                        }
                    }
                }
                (Ty::List(x), Ty::List(y))
                | (Ty::Arena(x), Ty::Arena(y))
                | (Ty::Handle(x), Ty::Handle(y))
                | (Ty::Shared(x), Ty::Shared(y))
                | (Ty::Bound(x), Ty::Bound(y)) => {
                    go(types, solutions, x, y)
                }
                (Ty::Fn(xs, x), Ty::Fn(ys, y)) => {
                    xs.len() == ys.len()
                        && xs.iter().zip(ys).all(|((x_mode, x), (y_mode, y))| x_mode == y_mode && go(types, solutions, x, y))
                        && go(types, solutions, x, y)
                }
                (Ty::Struct(x), Ty::Struct(y)) | (Ty::Enum(x), Ty::Enum(y)) => {
                    match (types.instances.get(x), types.instances.get(y)) {
                        (Some((first, xs)), Some((second, ys))) if first == second && xs.len() == ys.len() => {
                            let (xs, ys) = (xs.clone(), ys.clone());
                            xs.iter().zip(&ys).all(|(x, y)| go(types, solutions, x, y))
                        }
                        _ => false,
                    }
                }
                _ => false,
            }
        }
        go(self.types, solutions, a, b)
    }

    /// Writes a type as it would be written in source, with every decided
    /// placeholder replaced. `None` if a placeholder is still open.
    fn written(&self, ty: &Ty, instances: &HashMap<String, (String, Vec<Ty>)>, solutions: &HashMap<String, Ty>) -> Option<TypeExpr> {
        let span = Span::default();
        let mut args = Vec::new();
        let name = match ty {
            Ty::Param(name) if name.starts_with('?') => return self.written(solutions.get(name)?, instances, solutions),
            Ty::Fn(params, ret) => {
                let mut written = Vec::new();
                for (mode, param) in params {
                    written.push((*mode, self.written(param, instances, solutions)?));
                }
                let ret = match **ret {
                    Ty::Unit => None,
                    _ => Some(Box::new(self.written(ret, instances, solutions)?)),
                };
                return Some(TypeExpr::Fn(written, ret, span));
            }
            Ty::List(element) | Ty::Arena(element) | Ty::Handle(element) | Ty::Shared(element) | Ty::Bound(element) => {
                args.push(self.written(element, instances, solutions)?);
                match ty {
                    Ty::List(_) => "List",
                    Ty::Arena(_) => "Arena",
                    Ty::Shared(_) => "Shared",
                    Ty::Bound(_) => "Bound",
                    _ => "Handle",
                }
                .to_string()
            }
            Ty::Struct(name) | Ty::Enum(name) => match instances.get(name) {
                Some((generic, actual)) => {
                    for ty in actual {
                        args.push(self.written(ty, instances, solutions)?);
                    }
                    generic.clone()
                }
                None => name.clone(),
            },
            other => other.to_string(),
        };
        Some(TypeExpr::Named(name, args, span))
    }

    /// The type of `let name = init`, when `init` alone leaves a type
    /// argument open, as in `let mut xs = list_new()`: the statements
    /// after it are read with the open types as placeholders, and the
    /// way the variable is used decides them. Nothing of this trial is
    /// kept except the type.
    fn infer_from_use(&mut self, name: &str, mutable: bool, init: &Expr, rest: &[Stmt], tail: &Option<Box<Expr>>) -> Option<Ty> {
        let saved = (self.types.clone(), self.scopes.clone(), self.loops.clone());
        *self.solving.borrow_mut() = Some(HashMap::new());
        let mut init = init.clone();
        let open = self.check_expr(&mut init, None).ok();
        if let Some(open) = &open {
            self.declare(name, open.clone(), mutable);
            let mut later = Block { stmts: rest.to_vec(), tail: tail.clone(), span: init.span };
            // An error here only ends the trial early.
            let _ = self.check_block_inner(&mut later, None);
        }
        let solutions = self.solving.borrow_mut().take().unwrap_or_default();
        let instances = std::mem::replace(self.types, saved.0).instances;
        self.scopes = saved.1;
        self.loops = saved.2;
        let written = self.written(&open?, &instances.into_iter().collect(), &solutions)?;
        self.resolve(&written).ok()
    }

    fn check_fn(&mut self, decl: &mut FnDecl, sig: &FnSig) -> Result<()> {
        for (param, ty) in decl.params.iter().zip(&sig.params) {
            self.scopes.last_mut().unwrap().insert(param.name.clone(), (ty.clone(), false, param.mode));
        }
        let body_ty = self.check_block(&mut decl.body, Some(&sig.ret))?;
        if sig.ret == Ty::Unit || body_ty == Ty::Never {
            return Ok(());
        }
        if let (true, Some(tail)) = (sig.ret_mode != Mode::Own, &decl.body.tail) {
            let message = "a function that returns a borrow returns it with `return &place` from each branch";
            return err(tail.span, message);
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
        if std::mem::take(&mut self.tail_borrow) {
            // The value that ends the body of a function that returns a
            // borrow is that borrow. An `if` or a `match` there has to
            // return from each branch.
            let branches = |kind: &ExprKind| {
                matches!(
                    kind,
                    ExprKind::If { .. }
                        | ExprKind::Match { .. }
                        | ExprKind::While { .. }
                        | ExprKind::Loop { .. }
                        | ExprKind::Block(_)
                        | ExprKind::Unsafe(_)
                        | ExprKind::Return(_)
                )
            };
            if let Some(tail) = block.tail.take() {
                block.tail = Some(match branches(&tail.kind) {
                    true => tail,
                    false => {
                        let span = tail.span;
                        Box::new(Expr::new(ExprKind::Return(Some(tail)), span))
                    }
                });
            }
        }
        for index in 0..block.stmts.len() {
            let (before, rest) = block.stmts.split_at_mut(index + 1);
            match &mut before[index] {
                Stmt::Let { name, mutable, ty, init, var_ty, span } if matches!(init.kind, ExprKind::Borrow { .. }) => {
                    // `let name = &place`: the name is another name for
                    // the place until the block ends.
                    let ExprKind::Borrow { mutable: writes, expr: inner } = &mut init.kind else { unreachable!() };
                    let writes = *writes;
                    if *mutable {
                        let message = "a borrow is another name for a value, so it cannot be `let mut`; write `let name = &mut ...` to change the value through it";
                        return err(*span, message);
                    }
                    if let Some(ty) = ty {
                        return err(ty.span(), "a `let` that borrows takes its type from the value; remove the type");
                    }
                    let inner_ty = self.check_borrowed(inner, None)?;
                    let is_place = matches!(inner.kind, ExprKind::Ident(_) | ExprKind::Field(..) | ExprKind::Index(..) | ExprKind::Deref(_) | ExprKind::Slice { .. });
                    if !is_place && self.borrow_root(inner).is_none() {
                        let message = "`let` can borrow a variable, a field, an element or a part of a string; store this value in a variable first";
                        return err(inner.span, message);
                    }
                    if writes && matches!(inner.kind, ExprKind::Slice { .. }) {
                        return err(inner.span, "a part of a string or a list cannot be changed; `&mut` takes the whole value");
                    }
                    if writes {
                        self.check_mutable(inner, "mutably borrow")?;
                        self.written_through(inner)?;
                    }
                    init.ty = inner_ty.clone();
                    *var_ty = inner_ty.clone();
                    let mode = if writes { Mode::Mut } else { Mode::Shared };
                    self.scopes.last_mut().unwrap().insert(name.clone(), (inner_ty, false, mode));
                }
                Stmt::Let { name, mutable, ty, init, var_ty, .. } => {
                    let mut declared = match ty {
                        Some(ty) => Some(self.resolve(ty)?),
                        None => None,
                    };
                    self.infer_failed.set(false);
                    let unchecked = init.clone();
                    let walked = match &init.kind {
                        ExprKind::Call { args, .. } => match args.first() {
                            Some(Expr { kind: ExprKind::Ident(list), span, .. }) => Some((list.clone(), *span)),
                            _ => None,
                        },
                        _ => None,
                    };
                    let mut checked = self.check_expr(init, declared.as_ref());
                    if checked.is_err() && declared.is_none() && self.infer_failed.get() && self.solving.borrow().is_none() {
                        // The value alone does not decide its type; the
                        // code that uses the variable may.
                        if let Some(found) = self.infer_from_use(name, *mutable, &unchecked, rest, &block.tail) {
                            *init = unchecked;
                            checked = self.check_expr(init, Some(&found));
                            declared = Some(found);
                        }
                    }
                    if checked.is_err() && name.starts_with("$len") {
                        // The length of what a `for` loop walks.
                        if let Some((list, span)) = &walked {
                            match self.lookup(list) {
                                Some((Ty::List(_), ..)) | None => {}
                                Some((found, ..)) => {
                                    let message = format!("a `for` loop walks a list, a part of a list, or a range of numbers `start..end`, found `{found}`");
                                    return err(*span, message);
                                }
                            }
                        }
                    }
                    let init_ty = checked?;
                    if let Some(declared) = &declared {
                        self.unify(declared, &init_ty, init.span)?;
                    }
                    diverges |= init_ty == Ty::Never;
                    // The borrow that a call returns stays a borrow under
                    // its new name. With `let mut` or a type, the name is
                    // a variable that holds a copy of the value.
                    let borrowed = match (&init.kind, *mutable, ty.is_some()) {
                        (ExprKind::FnCall { .. }, false, false) => self.borrow_root(init),
                        _ => None,
                    };
                    if let Some(mode) = borrowed {
                        let inner = Expr { ty: init_ty.clone(), ..Expr::new(std::mem::replace(&mut init.kind, ExprKind::Bool(false)), init.span) };
                        init.kind = ExprKind::Borrow { mutable: mode == Mode::Mut, expr: Box::new(inner) };
                        *var_ty = init_ty.clone();
                        self.scopes.last_mut().unwrap().insert(name.clone(), (init_ty, false, mode));
                        continue;
                    }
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
            ExprKind::Call { .. } => {
                let ty = self.check_call(expr, expected)?;
                self.optional_result(expr, ty)?
            }
            ExprKind::Field(..) => self.check_field(expr, expected)?,
            _ => self.check_kind(expr, expected)?,
        };
        expr.ty = ty.clone();
        Ok(ty)
    }

    /// The type of a call that has been checked. A call that returns
    /// `Option<&T>` has the type `Option<T>`, and stands only where the
    /// program finds out at once whether the borrow is there.
    fn optional_result(&mut self, expr: &Expr, ty: Ty) -> Result<Ty> {
        let ExprKind::FnCall { name, .. } = &expr.kind else { return Ok(ty) };
        if !self.types.fns.get(name).is_some_and(|sig| sig.ret_optional) {
            return Ok(ty);
        }
        if self.optional_at != Some(expr.span) {
            let message = format!(
                "`{name}` returns a borrow that may not be there; use the call as the value of a `match` with `Option.Some(name)` and `Option.None`"
            );
            return err(expr.span, message);
        }
        self.types.instantiate("Option", vec![ty], expr.span)
    }

    /// The function that `fn_ptr(name)` names. C code calls it with
    /// values that C has, so it can take and return only those.
    fn callback(&mut self, args: &[Expr], span: Span) -> Result<String> {
        let no_name = || err(span, "`fn_ptr` takes the name of a function, as in `fn_ptr(compare)`");
        let target = match args {
            [Expr { kind: ExprKind::Ident(target), span, .. }] if self.lookup(target).is_none() => {
                self.types.names.full(self.module, target, *span, "function")?
            }
            // `module.function`.
            [Expr { kind: ExprKind::Field(base, target), span, .. }] => match &base.kind {
                ExprKind::Ident(module) if self.lookup(module).is_none() && self.types.names.is_qualifier(self.module, module) => {
                    self.types.names.full(self.module, &format!("{module}.{target}"), *span, "function")?
                }
                _ => return no_name(),
            },
            _ => return no_name(),
        };
        if self.types.generic_fns.contains_key(&target) || builtins(Ty::Unit, Ty::Unit).iter().any(|(name, _)| *name == target) {
            return err(span, format!("`{target}` is not a function of the program whose address C code can call"));
        }
        let Some(sig) = self.types.fns.get(&target) else {
            return err(span, format!("unknown function `{target}`"));
        };
        if let Some(decl) = self.types.externs.get(&target) {
            if decl.expr.is_some() {
                return err(span, format!("`{target}` is a C expression, not a function, so it has no address"));
            }
            // The address of a C function is the function itself.
            return Ok(target);
        }
        let plain = |ty: &Ty| self.types.c_layout(ty);
        if sig.modes.iter().any(|mode| *mode != Mode::Own) || !sig.params.iter().all(plain) || !(sig.ret == Ty::Unit || plain(&sig.ret)) {
            let message = format!(
                "C code cannot call `{}`; a function for C takes and returns only `i32`, `i64`, `f64`, `bool`, `Ptr`, and structs of these",
                describe_sig(&target, sig)
            );
            return err(span, message);
        }
        self.types.callbacks.insert(target.clone());
        Ok(target)
    }

    fn arg_count(&self, what: &str, expected: usize, given: usize, span: Span) -> Result<()> {
        if expected == given {
            Ok(())
        } else {
            err(span, format!("{what} takes {expected} argument{}, but {given} were given", plural(expected)))
        }
    }

    /// Checks what a `&` or `&mut` is written before. Only there can it
    /// be a part of a string, `text[start..end]`.
    fn check_borrowed(&mut self, inner: &mut Expr, expected: Option<&Ty>) -> Result<Ty> {
        let ExprKind::Slice { base, start, end } = &mut inner.kind else {
            return self.check_expr(inner, expected);
        };
        let ty = self.check_borrowed(base, None)?;
        // A part of a `str` is read like a part of a `String`.
        let part = match &ty {
            Ty::String | Ty::Str => Ty::String,
            Ty::List(_) => ty.clone(),
            other => return err(base.span, format!("`[start..end]` takes a part of a `String`, a `str` or a list, found `{other}`")),
        };
        let is_place = matches!(base.kind, ExprKind::Ident(_) | ExprKind::Field(..) | ExprKind::Index(..) | ExprKind::Deref(_) | ExprKind::Slice { .. });
        if !is_place && ty != Ty::Str {
            return err(base.span, "a part can be taken of a value in a variable, a field or an element; store this value in a variable first");
        }
        for bound in [start, end].into_iter().flatten() {
            let ty = self.check_expr(bound, Some(&Ty::I32))?;
            self.unify(&Ty::I32, &ty, bound.span)?;
        }
        inner.ty = part.clone();
        Ok(part)
    }

    /// A name that is not a variable, used as a value: a constant, which
    /// is replaced by its value, or a function. `None` for another name.
    fn named_value(&mut self, expr: &mut Expr, name: &str, expected: Option<&Ty>) -> Result<Option<Ty>> {
        let wanted = self.wanted_fn.take();
        let mut full = self.types.names.full(self.module, name, expr.span, "name")?;
        if let Some((ty, value)) = self.types.consts.get(&full).cloned() {
            expr.kind = value.expr(&ty, self.types, expr.span).kind;
            return Ok(Some(ty));
        }
        let (span, spelled) = (expr.span, full.clone());
        let no_value = |why: &str| err(span, format!("`{spelled}` {why}; to have it as a value, write a function that calls it"));
        if self.types.generic_fns.contains_key(&full) && !is_builtin_generic(&full) {
            // A generic function is one function once its type arguments
            // are known, and the type that the value is wanted to have
            // says them: the whole type of a function, or the types of
            // its first parameters.
            let decl = self.types.generic_fns[&full].clone();
            let (firsts, ret): (Vec<Ty>, Option<&Ty>) = match (expected, wanted) {
                (Some(Ty::Fn(params, ret)), _) => (params.iter().map(|(_, ty)| ty.clone()).collect(), Some(&**ret)),
                (_, Some(firsts)) => (firsts, None),
                _ => {
                    let message = format!("`{spelled}` has type parameters, and nothing here says which types they are; give the type of the function, as in `let work: fn(i64) -> i64 = {name}`");
                    return err(span, message);
                }
            };
            if firsts.len() > decl.params.len() {
                return no_value("has fewer parameters than the function that is wanted here");
            }
            let mut bindings = Env::new();
            for (param, actual) in decl.params.iter().zip(&firsts) {
                self.bind(&param.ty, actual, &decl.generics, &mut bindings);
            }
            if let (Some(declared), Some(actual)) = (&decl.ret, ret) {
                if actual.has_value() {
                    self.bind(declared, actual, &decl.generics, &mut bindings);
                }
            }
            let what = format!("function `{full}`");
            let type_args = self.type_args(&what, &decl.generics, &bindings, expr.span)?;
            for bound in &decl.bounds {
                let Some(ty) = decl.generics.iter().position(|param| *param == bound.param).map(|index| &type_args[index]) else {
                    continue;
                };
                if !self.implements(&bound.trait_name, ty) {
                    let message =
                        format!("type `{ty}` does not implement trait `{}`, which type parameter `{}` of {what} needs", bound.trait_name, bound.param);
                    return err(expr.span, message);
                }
            }
            full = self.types.instantiate_fn(&full, type_args, expr.span)?;
        } else if self.types.generic_fns.contains_key(&full) {
            return no_value("has type parameters, so it is not one function");
        }
        if full == "print" || builtins(Ty::Unit, Ty::Unit).iter().any(|(builtin, _)| *builtin == full) {
            return no_value("is a built-in function");
        }
        if self.types.externs.contains_key(&full) {
            return no_value("is a C function, which can be called only inside `unsafe`");
        }
        let Some(sig) = self.types.fns.get(&full).cloned() else { return Ok(None) };
        if sig.ret_mode != Mode::Own {
            return err(expr.span, format!("`{full}` returns a borrow, so it cannot be a value"));
        }
        let ty = Ty::Fn(sig.modes.into_iter().zip(sig.params).collect(), Box::new(sig.ret));
        self.types.fn_types.insert(ty.to_string(), ty.clone());
        expr.kind = ExprKind::FnRef(full);
        Ok(Some(ty))
    }

    /// A call of a function value: `callee` has been checked and has
    /// the type `ty`.
    fn call_value(&mut self, expr: &mut Expr, callee: Expr, ty: Ty, mut args: Vec<Expr>) -> Result<Ty> {
        // A function with its state is borrowed for the call; a plain
        // function value is an address, which is copied.
        let (function, first) = match &ty {
            Ty::Bound(function) => (&**function, Mode::Shared),
            _ => (&ty, Mode::Own),
        };
        let Ty::Fn(params, ret) = function else { unreachable!("only a function value is called") };
        let (modes, tys): (Vec<Mode>, Vec<Ty>) = params.iter().cloned().unzip();
        self.check_args("this function value", &tys, &modes, &mut args, expr.span)?;
        // The call is known as a function that takes the value first.
        let sig = FnSig {
            params: std::iter::once(ty.clone()).chain(tys).collect(),
            modes: std::iter::once(first).chain(modes).collect(),
            ret: (**ret).clone(),
            ret_mode: Mode::Own,
            ret_optional: false,
        };
        self.types.fns.insert(value_call(&ty), sig);
        match &ty {
            Ty::Bound(_) => self.types.bound_types.insert(ty.to_string(), ty.clone()),
            _ => self.types.fn_types.insert(ty.to_string(), ty.clone()),
        };
        expr.kind = ExprKind::CallValue { callee: Box::new(callee), args };
        Ok((**ret).clone())
    }

    /// True for a name that is itself a borrow, and for a field, an
    /// element or a part of the value it refers to.
    fn passed_on(&self, arg: &Expr) -> bool {
        self.borrow_root(arg).is_some()
    }

    /// The value that a place expression starts from: a variable, or a
    /// call.
    fn root(expr: &Expr) -> &Expr {
        let mut root = expr;
        while let ExprKind::Field(base, _) | ExprKind::Index(base, _) | ExprKind::Deref(base) | ExprKind::Slice { base, .. } = &root.kind {
            root = base;
        }
        root
    }

    /// How the value that a place expression starts from is borrowed, if
    /// it is: a name that is a borrow, or a call that returns one. A call
    /// is known only after it has been checked.
    fn borrow_root(&self, expr: &Expr) -> Option<Mode> {
        let mode = match &Self::root(expr).kind {
            ExprKind::Ident(name) => self.lookup(name)?.2,
            ExprKind::FnCall { name, .. } => self.types.fns.get(name)?.ret_mode,
            _ => Mode::Own,
        };
        (mode != Mode::Own).then_some(mode)
    }

    /// Checks the value of a `return` in a function that returns a
    /// borrow, and writes it as `&place` or `&mut place`.
    fn check_returned_borrow(&mut self, value: &mut Expr) -> Result<bool> {
        if self.ret_optional {
            return self.check_returned_optional(value);
        }
        self.check_returned_place(value)?;
        Ok(false)
    }

    /// The value of a `return` in a function that returns `Option<&T>`:
    /// `Option.Some(&place)`, `Option.None`, for which the result is
    /// true, or a call of another such function.
    fn check_returned_optional(&mut self, value: &mut Expr) -> Result<bool> {
        let span = value.span;
        let wants_mut = self.ret_mode == Mode::Mut;
        let variant = |expr: &Expr, wanted: &str| match &expr.kind {
            ExprKind::Field(base, name) => name == wanted && matches!(&base.kind, ExprKind::Ident(option) if option == "Option"),
            _ => false,
        };
        if variant(value, "None") {
            return Ok(true);
        }
        if let ExprKind::Call { callee, args, .. } = &mut value.kind {
            if variant(callee, "Some") {
                if args.len() != 1 {
                    return err(span, format!("variant `Option.Some` takes 1 value, but {} were given", args.len()));
                }
                *value = args.pop().unwrap();
                self.check_returned_place(value)?;
                return Ok(false);
            }
            // The result of another such function is passed on as it is.
            self.optional_at = Some(span);
            let checked = self.check_expr(value, None);
            self.optional_at = None;
            let ty = checked?;
            let passed = match &value.kind {
                ExprKind::FnCall { name, .. } => self.types.fns.get(name).filter(|sig| sig.ret_optional).map(|sig| sig.ret_mode),
                _ => None,
            };
            if let Some(mode) = passed {
                if wants_mut && mode != Mode::Mut {
                    return err(span, "this function returns `Option<&mut ...>`, but the call returns a `&` borrow");
                }
                let wanted = self.types.instantiate("Option", vec![self.ret.clone()], span)?;
                self.unify(&wanted, &ty, span)?;
                let inner = Expr { ty: self.ret.clone(), ..Expr::new(std::mem::replace(&mut value.kind, ExprKind::Bool(false)), span) };
                value.kind = ExprKind::Borrow { mutable: wants_mut, expr: Box::new(inner) };
                value.ty = self.ret.clone();
                return Ok(false);
            }
            if ty == Ty::Never {
                return Ok(false);
            }
        }
        let sigil = if wants_mut { "&mut " } else { "&" };
        err(span, format!("this function returns a borrow that may not be there; write `Option.Some({sigil}place)` or `Option.None`"))
    }

    fn check_returned_place(&mut self, value: &mut Expr) -> Result<()> {
        let ret = self.ret.clone();
        let span = value.span;
        let wants_mut = self.ret_mode == Mode::Mut;
        let sigil = |mutable: bool| if mutable { "&mut" } else { "&" };
        if let ExprKind::Borrow { mutable, .. } = &value.kind {
            if *mutable != wants_mut {
                return err(span, format!("this function returns `{}`, found `{}`", sigil(wants_mut), sigil(*mutable)));
            }
        } else {
            // A borrow is returned as it is: a name that is one, what a
            // call returns, or something inside either.
            let inner = Expr::new(std::mem::replace(&mut value.kind, ExprKind::Bool(false)), span);
            value.kind = ExprKind::Borrow { mutable: wants_mut, expr: Box::new(inner) };
            let ExprKind::Borrow { expr: inner, .. } = &mut value.kind else { unreachable!() };
            let ty = self.check_borrowed(inner, Some(&ret))?;
            if ty == Ty::Never {
                // The value never arrives, so nothing is returned here.
                let inner = std::mem::replace(&mut **inner, Expr::new(ExprKind::Bool(false), span));
                *value = Expr { ty: Ty::Never, ..inner };
                return Ok(());
            }
            if self.borrow_root(inner).is_none() {
                let sigil = if wants_mut { "&mut " } else { "&" };
                let message = format!("this function returns a borrow; write `{sigil}place`, where the place is reached through a borrowed parameter");
                return err(span, message);
            }
            return self.finish_returned_borrow(value, ty);
        }
        let ExprKind::Borrow { expr: inner, .. } = &mut value.kind else { unreachable!() };
        let ty = self.check_borrowed(inner, Some(&ret))?;
        let is_place = matches!(inner.kind, ExprKind::Ident(_) | ExprKind::Field(..) | ExprKind::Index(..) | ExprKind::Deref(_) | ExprKind::Slice { .. });
        if !is_place && self.borrow_root(inner).is_none() {
            return err(inner.span, "this value ends with the function, so a borrow of it cannot be returned; return the value itself");
        }
        self.finish_returned_borrow(value, ty)
    }

    fn finish_returned_borrow(&mut self, value: &mut Expr, ty: Ty) -> Result<()> {
        let ret = self.ret.clone();
        let ExprKind::Borrow { mutable, expr: inner } = &mut value.kind else { unreachable!() };
        self.unify(&ret, &ty, inner.span)?;
        if *mutable {
            if matches!(inner.kind, ExprKind::Slice { .. }) {
                return err(inner.span, "a part of a string or a list cannot be changed; `&mut` takes the whole value");
            }
            self.check_mutable(inner, "mutably borrow")?;
            self.written_through(inner)?;
        }
        inner.ty = ty.clone();
        value.ty = ty;
        Ok(())
    }

    /// Checks one argument against the way its parameter is passed.
    /// Returns the type of the argument and the span to report it at.
    fn check_arg(&mut self, arg: &mut Expr, mode: Mode, expected: Option<&Ty>) -> Result<(Ty, Span)> {
        let arg_span = arg.span;
        let sigil = |mutable: bool| if mutable { "&mut" } else { "&" };
        let wants_mut = mode == Mode::Mut;
        if mode == Mode::Own {
            if matches!(arg.kind, ExprKind::Borrow { .. }) {
                return err(arg_span, "this parameter takes a value, not a borrow; remove the `&`");
            }
            return Ok((self.check_expr(arg, expected)?, arg_span));
        }
        // `mut_of(&place)`: a `&mut` borrow of a place that the function
        // itself only has a `&` borrow of. The compiler cannot know that
        // nobody else reads or writes the place meanwhile, so it is for
        // `unsafe` code that has made sure of it, as a lock does.
        let mut unchecked = false;
        if let ExprKind::Call { callee, args, .. } = &mut arg.kind {
            if matches!(&callee.kind, ExprKind::Ident(name) if name == MUT_OF) {
                if self.unsafe_depth == 0 {
                    let message = format!("`{MUT_OF}` trusts that nothing else uses the value meanwhile; call it inside `unsafe {{ ... }}`");
                    return err(arg_span, message);
                }
                if !wants_mut {
                    return err(arg_span, format!("`{MUT_OF}` gives a `&mut` borrow, and this parameter takes `&`"));
                }
                let [Expr { kind: ExprKind::Borrow { mutable: false, expr: inner }, .. }] = args.as_mut_slice() else {
                    return err(arg_span, format!("`{MUT_OF}` takes one `&` borrow of a place, as in `{MUT_OF}(&cell.value)`"));
                };
                let inner = std::mem::replace(inner, Box::new(Expr::new(ExprKind::Bool(false), arg_span)));
                arg.kind = ExprKind::Borrow { mutable: true, expr: inner };
                unchecked = true;
            }
        }
        // A name that is itself a borrow is passed on as it is, and so is
        // a field or an element of the value it refers to.
        if !unchecked && self.passed_on(arg) {
            let inner = Expr::new(std::mem::replace(&mut arg.kind, ExprKind::Bool(false)), arg_span);
            arg.kind = ExprKind::Borrow { mutable: wants_mut, expr: Box::new(inner) };
        }
        // So is the borrow that a call returns, and what is inside it.
        if matches!(Self::root(arg).kind, ExprKind::Call { .. }) {
            let ty = self.check_borrowed(arg, expected)?;
            if self.borrow_root(arg).is_none() {
                return err(arg_span, format!("this parameter is a borrow; write `{}` before the argument", sigil(wants_mut)));
            }
            if let Some(expected) = expected {
                self.unify(expected, &ty, arg_span)?;
            }
            if wants_mut {
                if matches!(arg.kind, ExprKind::Slice { .. }) {
                    return err(arg_span, "a part of a string or a list cannot be changed; `&mut` takes the whole value");
                }
                self.check_mutable(arg, "mutably borrow")?;
                self.written_through(arg)?;
            }
            let inner = Expr { ty: ty.clone(), ..Expr::new(std::mem::replace(&mut arg.kind, ExprKind::Bool(false)), arg_span) };
            arg.kind = ExprKind::Borrow { mutable: wants_mut, expr: Box::new(inner) };
            arg.ty = ty.clone();
            return Ok((ty, arg_span));
        }
        let ExprKind::Borrow { mutable, expr: inner } = &mut arg.kind else {
            return err(arg_span, format!("this parameter is a borrow; write `{}` before the argument", sigil(wants_mut)));
        };
        if *mutable != wants_mut {
            return err(arg_span, format!("this parameter needs `{}`, found `{}`", sigil(wants_mut), sigil(*mutable)));
        }
        let mut ty = self.check_borrowed(inner, expected)?;
        // `&shared` is accepted where a borrow of its value is wanted.
        if let (Ty::Shared(value), Some(expected), false) = (&ty, expected, wants_mut) {
            if **value == *expected {
                ty = self.deref(inner);
            }
        }
        if let Some(expected) = expected {
            self.unify(expected, &ty, inner.span)?;
        }
        if wants_mut && matches!(inner.kind, ExprKind::Slice { .. }) {
            return err(inner.span, "a part of a string or a list cannot be changed; `&mut` takes the whole value");
        }
        let is_place = matches!(inner.kind, ExprKind::Ident(_) | ExprKind::Field(..) | ExprKind::Index(..) | ExprKind::Deref(_));
        if unchecked && !is_place {
            return err(inner.span, format!("`{MUT_OF}` takes a place: a name, a field, or an element"));
        }
        if wants_mut && !unchecked && (is_place || self.borrow_root(inner).is_some()) {
            self.check_mutable(inner, "mutably borrow")?;
            self.written_through(inner)?;
        }
        let span = inner.span;
        arg.ty = ty.clone();
        Ok((ty, span))
    }

    fn check_args(&mut self, what: &str, params: &[Ty], modes: &[Mode], args: &mut [Expr], span: Span) -> Result<()> {
        self.arg_count(what, params.len(), args.len(), span)?;
        for ((param, mode), arg) in params.iter().zip(modes).zip(args.iter_mut()) {
            let (ty, arg_span) = self.check_arg(arg, *mode, Some(param))?;
            self.unify(param, &ty, arg_span)?;
        }
        Ok(())
    }

    /// Matches a written type against an actual type and records what
    /// each type parameter in it has to be.
    fn bind(&self, declared: &TypeExpr, actual: &Ty, params: &[String], bindings: &mut Env) {
        if let (TypeExpr::Fn(declared, declared_ret, _), Ty::Fn(actual, actual_ret)) = (declared, actual) {
            for ((_, declared), (_, actual)) in declared.iter().zip(actual) {
                self.bind(declared, actual, params, bindings);
            }
            if let Some(declared_ret) = declared_ret {
                self.bind(declared_ret, actual_ret, params, bindings);
            }
            return;
        }
        let TypeExpr::Named(name, args, _) = declared else { return };
        if params.contains(name) {
            if !matches!(actual, Ty::Never | Ty::Unknown) {
                bindings.entry(name.clone()).or_insert_with(|| actual.clone());
            }
            return;
        }
        if let (Ty::List(element), "List", [declared])
        | (Ty::Arena(element), "Arena", [declared])
        | (Ty::Handle(element), "Handle", [declared])
        | (Ty::Shared(element), "Shared", [declared])
        | (Ty::Bound(element), "Bound", [declared]) = (actual, name.as_str(), args.as_slice())
        {
            return self.bind(declared, element, params, bindings);
        }
        let (Ty::Struct(instance) | Ty::Enum(instance)) = actual else { return };
        if let Some((generic, actual_args)) = self.types.instances.get(instance) {
            if generic == name && args.len() == actual_args.len() {
                for (declared, actual) in args.iter().zip(actual_args) {
                    self.bind(declared, actual, params, bindings);
                }
            }
        }
    }

    /// The type arguments that the expected type gives to a generic type.
    fn expected_bindings(&self, generic: &str, params: &[String], expected: Option<&Ty>) -> Env {
        if let Some(Ty::Struct(instance) | Ty::Enum(instance)) = expected {
            if let Some((name, args)) = self.types.instances.get(instance) {
                if name == generic {
                    return params.iter().cloned().zip(args.iter().cloned()).collect();
                }
            }
        }
        Env::new()
    }

    /// Returns the type arguments once every type parameter is known.
    fn type_args(&self, what: &str, params: &[String], bindings: &Env, span: Span) -> Result<Vec<Ty>> {
        match params.iter().find(|param| !bindings.contains_key(*param)) {
            Some(_) if self.solving.borrow().is_some() => {
                // Later code may decide the type: stand in a placeholder.
                let mut args = Vec::new();
                for param in params {
                    args.push(match bindings.get(param) {
                        Some(ty) => ty.clone(),
                        None => {
                            self.placeholders.set(self.placeholders.get() + 1);
                            Ty::Param(format!("?{}", self.placeholders.get()))
                        }
                    });
                }
                Ok(args)
            }
            Some(missing) => {
                self.infer_failed.set(true);
                err(
                    span,
                    format!("cannot infer the type parameter `{missing}` of {what}; give the value a type, as in `let x: Type<...> = ...`"),
                )
            }
            None => Ok(params.iter().map(|param| bindings[param].clone()).collect()),
        }
    }

    /// Checks one value against a written type that may name type
    /// parameters. If they are all known, the value is checked against the
    /// resulting type. Otherwise the value is checked on its own, its type
    /// decides the parameters, and the comparison is left for `finish_generic`.
    fn check_generic_value(
        &mut self,
        declared: &TypeExpr,
        mode: Mode,
        value: &mut Expr,
        params: &[String],
        bindings: &mut Env,
        later: &mut Vec<(TypeExpr, Ty, Span)>,
    ) -> Result<()> {
        if mentioned(declared, params).into_iter().all(|name| bindings.contains_key(name)) {
            let param = self.types.resolve(declared, bindings)?;
            let (ty, span) = self.check_arg(value, mode, Some(&param))?;
            self.unify(&param, &ty, span)
        } else {
            // A generic function given for a parameter such as
            // `work: fn(&mut T, A) -> R`, with `T` and `A` known from
            // the arguments before it: they decide which function it
            // is, and its result decides `R`.
            if let (TypeExpr::Fn(wanted, _, _), true) = (declared, self.names_generic_fn(value)) {
                if wanted.iter().all(|(_, ty)| mentioned(ty, params).into_iter().all(|name| bindings.contains_key(name))) {
                    let mut firsts = Vec::new();
                    for (_, ty) in wanted {
                        firsts.push(self.types.resolve(ty, bindings)?);
                    }
                    self.wanted_fn = Some(firsts);
                }
            }
            let checked = self.check_arg(value, mode, None);
            self.wanted_fn = None;
            let (mut ty, span) = checked?;
            // `&shared` where the parameter is a borrow of another kind of
            // type, as in `list_len(&shared_list)`: the value is passed.
            if let (Ty::Shared(_), TypeExpr::Named(name, ..), ExprKind::Borrow { mutable: false, expr }) = (&ty, declared, &mut value.kind) {
                if name != "Shared" && !params.contains(name) {
                    ty = self.deref(expr);
                    value.ty = ty.clone();
                }
            }
            self.bind(declared, &ty, params, bindings);
            later.push((declared.clone(), ty, span));
            Ok(())
        }
    }

    /// True if the expression is the name of a generic function of the
    /// program, which is a value only where its type arguments are
    /// known.
    fn names_generic_fn(&self, expr: &Expr) -> bool {
        let name = match &expr.kind {
            ExprKind::Ident(name) if self.lookup(name).is_none() => name.clone(),
            ExprKind::Field(base, name) => match &base.kind {
                ExprKind::Ident(module) if self.lookup(module).is_none() && self.types.names.is_qualifier(self.module, module) => {
                    format!("{module}.{name}")
                }
                _ => return false,
            },
            _ => return false,
        };
        match self.types.names.full(self.module, &name, expr.span, "name") {
            Ok(full) => self.types.generic_fns.contains_key(&full) && !is_builtin_generic(&full),
            Err(_) => false,
        }
    }

    fn finish_generic(
        &mut self,
        what: &str,
        params: &[String],
        bindings: &Env,
        later: Vec<(TypeExpr, Ty, Span)>,
        span: Span,
    ) -> Result<Vec<Ty>> {
        let args = self.type_args(what, params, bindings, span)?;
        for (declared, ty, span) in later {
            let param = self.types.resolve(&declared, bindings)?;
            self.unify(&param, &ty, span)?;
        }
        Ok(args)
    }

    /// Checks the arguments of a generic function or variant and returns
    /// its type arguments.
    #[allow(clippy::too_many_arguments)]
    fn check_generic_args(
        &mut self,
        what: &str,
        params: &[String],
        declared: &[TypeExpr],
        modes: &[Mode],
        args: &mut [Expr],
        mut bindings: Env,
        span: Span,
    ) -> Result<Vec<Ty>> {
        self.arg_count(what, declared.len(), args.len(), span)?;
        let mut later = Vec::new();
        for ((declared, mode), arg) in declared.iter().zip(modes).zip(args.iter_mut()) {
            self.check_generic_value(declared, *mode, arg, params, &mut bindings, &mut later)?;
        }
        self.finish_generic(what, params, &bindings, later, span)
    }

    fn check_call(&mut self, expr: &mut Expr, expected: Option<&Ty>) -> Result<Ty> {
        let span = expr.span;
        let ExprKind::Call { mut callee, type_args, mut args } = std::mem::replace(&mut expr.kind, ExprKind::Break) else {
            unreachable!()
        };
        // `module.function(...)` and `module.Enum.Variant(...)`: the part
        // with the module becomes one name, which `full` looks up.
        let qualified = |checker: &Self, expr: &Expr| match &expr.kind {
            ExprKind::Field(base, name) => match &base.kind {
                ExprKind::Ident(module) if checker.lookup(module).is_none() && checker.types.names.is_qualifier(checker.module, module) => {
                    Some(format!("{module}.{name}"))
                }
                _ => None,
            },
            _ => None,
        };
        if let Some(name) = qualified(self, &callee) {
            callee.kind = ExprKind::Ident(name);
        } else if let ExprKind::Field(base, _) = &mut callee.kind {
            if let Some(name) = qualified(self, base) {
                base.kind = ExprKind::Ident(name);
            }
        }
        if !type_args.is_empty() && !matches!(callee.kind, ExprKind::Ident(_)) {
            return err(callee.span, "type arguments can only be written after the name of a function");
        }
        match callee.kind {
            ExprKind::Ident(name) if self.lookup(&name).is_some() => {
                callee.kind = ExprKind::Ident(name.clone());
                match self.check_expr(&mut callee, None)? {
                    ty @ (Ty::Fn(..) | Ty::Bound(_)) if type_args.is_empty() => self.call_value(expr, *callee, ty, args),
                    Ty::Fn(..) | Ty::Bound(_) => err(callee.span, "a function value has no type parameters"),
                    other => err(callee.span, format!("`{name}` is a variable of type `{other}`, not a function")),
                }
            }
            ExprKind::Ident(name) => {
                if name == "print" {
                    if args.len() != 1 {
                        return err(span, format!("`print` takes 1 argument, but {} were given", args.len()));
                    }
                    let mut arg = args.pop().unwrap();
                    // A name that is a borrow is printed as one, unless
                    // its value is a number, a `bool` or a `str`.
                    if !matches!(arg.kind, ExprKind::Borrow { .. }) && self.passed_on(&arg) {
                        let by_value = match self.check_borrowed(&mut arg.clone(), None) {
                            Ok(ty) => matches!(ty, Ty::I32 | Ty::I64 | Ty::F64 | Ty::Bool | Ty::Str | Ty::Never),
                            Err(_) => true,
                        };
                        if !by_value {
                            let span = arg.span;
                            arg = Expr::new(ExprKind::Borrow { mutable: false, expr: Box::new(arg) }, span);
                        }
                    }
                    if let ExprKind::Borrow { mutable, expr: inner } = &mut arg.kind {
                        let ty = self.check_borrowed(inner, None)?;
                        if *mutable {
                            return err(arg.span, "`print` takes a value or a `&` borrow, not `&mut`");
                        }
                        if !ty.has_value() {
                            return err(arg.span, format!("`print` cannot display a value of type `{ty}`"));
                        }
                        if ty != Ty::String {
                            // Any other value is turned into text first.
                            self.types.instantiate_fn("to_string", vec![ty.clone()], span)?;
                        }
                        arg.ty = ty;
                        expr.kind = ExprKind::Print(Box::new(arg));
                        return Ok(Ty::Unit);
                    }
                    let ty = self.check_borrowed(&mut arg, None)?;
                    let by_value = matches!(ty, Ty::I32 | Ty::I64 | Ty::F64 | Ty::Bool | Ty::Str | Ty::Never);
                    if !by_value && self.borrow_root(&arg).is_some() {
                        // What a call returned as a borrow is printed as one.
                        if ty != Ty::String {
                            self.types.instantiate_fn("to_string", vec![ty.clone()], span)?;
                        }
                        let span = arg.span;
                        arg.ty = ty.clone();
                        arg = Expr { ty, ..Expr::new(ExprKind::Borrow { mutable: false, expr: Box::new(arg) }, span) };
                        expr.kind = ExprKind::Print(Box::new(arg));
                        return Ok(Ty::Unit);
                    }
                    if matches!(arg.kind, ExprKind::Slice { .. }) {
                        return err(arg.span, "a part of a string or a list can only be borrowed; write `&` before it");
                    }
                    if ty == Ty::String {
                        return err(arg.span, "`print` would consume this `String`; write `print(&...)` to borrow it");
                    }
                    if !matches!(ty, Ty::I32 | Ty::I64 | Ty::F64 | Ty::Bool | Ty::Str | Ty::Never) {
                        return err(arg.span, format!("`print` cannot display a value of type `{ty}` passed by value; write `print(&...)`"));
                    }
                    expr.kind = ExprKind::Print(Box::new(arg));
                    return Ok(Ty::Unit);
                }
                let name = self.types.names.full(self.module, &name, callee.span, "function")?;
                let what = format!("function `{name}`");
                if self.unsafe_depth == 0 {
                    if self.types.externs.contains_key(&name) {
                        let message = format!("`{name}` is a C function, which the compiler cannot check; call it inside `unsafe {{ ... }}`");
                        return err(callee.span, message);
                    }
                    if UNSAFE_FNS.contains(&name.as_str()) {
                        let message = format!("`{name}` trusts what C code did; call it inside `unsafe {{ ... }}`");
                        return err(callee.span, message);
                    }
                }
                if LEND_FNS.contains(&name.as_str()) {
                    if !self.types.names.standard[self.module] {
                        let message = format!("`{name}` is for the standard library only; `task.each` of `std/task` does this safely");
                        return err(callee.span, message);
                    }
                    if self.unsafe_depth == 0 {
                        let message = format!("`{name}` trusts that the list is borrowed meanwhile; call it inside `unsafe {{ ... }}`");
                        return err(callee.span, message);
                    }
                }
                if TRY_FNS.contains(&name.as_str()) && !self.types.names.standard[self.module] {
                    let message = format!("`{name}` is for the standard library only; use `task.attempt` of `std/task`");
                    return err(callee.span, message);
                }
                if name == "fn_ptr" {
                    let target = self.callback(&args, span)?;
                    let mut arg = Expr::new(ExprKind::Str(target), span);
                    arg.ty = Ty::Str;
                    expr.kind = ExprKind::FnCall { name, args: vec![arg] };
                    return Ok(Ty::Ptr);
                }
                if name == "bind" || name == "bound" {
                    // `bind(state, function)` makes a function with its
                    // state: the function gets a borrow of the state as
                    // its first argument at every call. `bound(function)`
                    // gives a function without state the same type.
                    let with_state = name == "bind";
                    self.arg_count(&what, if with_state { 2 } else { 1 }, args.len(), span)?;
                    let mut function = args.pop().unwrap();
                    // For a generic function the state is looked at
                    // first: its type says which function it is.
                    let mut state_first = None;
                    if with_state && self.names_generic_fn(&function) {
                        let mut state = args.pop().unwrap();
                        if matches!(state.kind, ExprKind::Borrow { .. }) {
                            return err(state.span, "`bind` takes the state by value and keeps it; remove the `&`");
                        }
                        let state_ty = self.check_expr(&mut state, None)?;
                        self.wanted_fn = Some(vec![state_ty.clone()]);
                        state_first = Some((state, state_ty));
                    }
                    // Where the type of the result is written, as on a
                    // `let`, it says the rest.
                    let written = match expected {
                        Some(Ty::Bound(inner)) if self.names_generic_fn(&function) => match &**inner {
                            Ty::Fn(params, ret) => {
                                let mut params = params.clone();
                                match &state_first {
                                    Some((_, state_ty)) => params.insert(0, (Mode::Shared, state_ty.clone())),
                                    None => {}
                                }
                                Some(Ty::Fn(params, ret.clone()))
                            }
                            _ => None,
                        },
                        _ => None,
                    };
                    if written.is_some() {
                        self.wanted_fn = None;
                    }
                    let checked = self.check_expr(&mut function, written.as_ref());
                    self.wanted_fn = None;
                    let function_ty = checked?;
                    let Ty::Fn(params, ret) = &function_ty else {
                        return err(function.span, format!("`{name}` takes a function value, found `{function_ty}`"));
                    };
                    let (instance, rest, state) = if with_state {
                        let Some((Mode::Shared, first)) = params.first() else {
                            let message = format!(
                                "`bind` takes a function whose first parameter is a `&` borrow of the state, as in `fn(&State, i32) -> i32`, found `{function_ty}`"
                            );
                            return err(function.span, message);
                        };
                        let state = match state_first {
                            Some((state, state_ty)) => {
                                self.unify(first, &state_ty, state.span)?;
                                state
                            }
                            None => {
                                let mut state = args.pop().unwrap();
                                if matches!(state.kind, ExprKind::Borrow { .. }) {
                                    return err(state.span, "`bind` takes the state by value and keeps it; remove the `&`");
                                }
                                let state_ty = self.check_expr(&mut state, Some(first))?;
                                self.unify(first, &state_ty, state.span)?;
                                state
                            }
                        };
                        let rest = Ty::Fn(params[1..].to_vec(), ret.clone());
                        (format!("bind<{first}, {rest}>"), rest, Some((state, first.clone())))
                    } else {
                        (format!("bound<{function_ty}>"), function_ty.clone(), None)
                    };
                    let bound = Ty::Bound(Box::new(rest));
                    self.types.bound_types.insert(bound.to_string(), bound.clone());
                    let mut sig = FnSig::builtin(&[(function_ty.clone(), Mode::Own)], bound.clone());
                    let mut values = vec![function];
                    if let Some((state, state_ty)) = state {
                        sig.params.insert(0, state_ty);
                        sig.modes.insert(0, Mode::Own);
                        values.insert(0, state);
                    }
                    self.types.fns.insert(instance.clone(), sig);
                    expr.kind = ExprKind::FnCall { name: instance, args: values };
                    return Ok(bound);
                }
                if name == "bound_to_ptr" {
                    // The address of a function with its state, for C
                    // code to hand back. It is good for as long as the
                    // function has an owner.
                    self.arg_count(&what, 1, args.len(), span)?;
                    let (found, at) = self.check_arg(&mut args[0], Mode::Shared, None)?;
                    if !matches!(found, Ty::Bound(_)) {
                        return err(at, format!("`bound_to_ptr` takes a borrow of a function with state, found `{found}`"));
                    }
                    let instance = format!("bound_to_ptr<{found}>");
                    let mut sig = FnSig::builtin(&[(found, Mode::Shared)], Ty::Ptr);
                    sig.modes = vec![Mode::Shared];
                    self.types.fns.insert(instance.clone(), sig);
                    expr.kind = ExprKind::FnCall { name: instance, args };
                    return Ok(Ty::Ptr);
                }
                if name == "bound_into_ptr" {
                    // A function with its state, given away as an
                    // address: this owner is not ended here, and lives
                    // until `ptr_into_bound` takes it back, once. It is
                    // how a function goes to another thread, which may
                    // start after its maker has gone on.
                    self.arg_count(&what, 1, args.len(), span)?;
                    let found = self.check_expr(&mut args[0], None)?;
                    if !matches!(found, Ty::Bound(_)) {
                        return err(args[0].span, format!("`bound_into_ptr` takes a function with state, found `{found}`"));
                    }
                    let instance = format!("bound_into_ptr<{found}>");
                    self.types.fns.insert(instance.clone(), FnSig::builtin(&[(found, Mode::Own)], Ty::Ptr));
                    expr.kind = ExprKind::FnCall { name: instance, args };
                    return Ok(Ty::Ptr);
                }
                if name == "ptr_to_bound" || name == "ptr_into_bound" {
                    // `ptr_to_bound`: another owner of the function at
                    // an address that `bound_to_ptr` gave.
                    // `ptr_into_bound`: the owner that `bound_into_ptr`
                    // gave away. Only the program knows what is at an
                    // address.
                    self.arg_count(&what, 1, args.len(), span)?;
                    let found = self.check_expr(&mut args[0], Some(&Ty::Ptr))?;
                    self.unify(&Ty::Ptr, &found, args[0].span)?;
                    let Some(ty @ Ty::Bound(_)) = expected.cloned() else {
                        let message = format!("`{name}` needs to know the type of the function; write it on the `let`, as in `let f: Bound<fn(i32) -> i32> = unsafe {{ {name}(address) }}`");
                        return err(span, message);
                    };
                    let instance = format!("{name}<{ty}>");
                    self.types.fns.insert(instance.clone(), FnSig::builtin(&[(Ty::Ptr, Mode::Own)], ty.clone()));
                    expr.kind = ExprKind::FnCall { name: instance, args };
                    return Ok(ty);
                }
                if name == "fn_to_ptr" || name == "ptr_to_fn" {
                    // A function value is the address of its function, so
                    // it can travel through C code as a `Ptr`. Only the
                    // program knows what function an address is.
                    self.arg_count(&what, 1, args.len(), span)?;
                    let mut arg = args.pop().unwrap();
                    let found = self.check_expr(&mut arg, None)?;
                    let ty = if name == "fn_to_ptr" {
                        if !matches!(found, Ty::Fn(..) | Ty::Never) {
                            return err(arg.span, format!("`fn_to_ptr` takes a function value, found `{found}`"));
                        }
                        Ty::Ptr
                    } else {
                        self.unify(&Ty::Ptr, &found, arg.span)?;
                        match expected {
                            Some(ty @ Ty::Fn(..)) => ty.clone(),
                            _ => {
                                let message = "`ptr_to_fn` needs to know the type of the function; write it on the `let`, as in `let f: fn(i32) -> i32 = unsafe { ptr_to_fn(address) }`";
                                return err(span, message);
                            }
                        }
                    };
                    expr.kind = ExprKind::Cast(Box::new(arg), TypeExpr::Unit(span));
                    return Ok(ty);
                }
                if let Some(decl) = self.types.generic_fns.get(&name) {
                    let params = decl.generics.clone();
                    let declared: Vec<TypeExpr> = decl.params.iter().map(|param| param.ty.clone()).collect();
                    let modes: Vec<Mode> = decl.params.iter().map(|param| param.mode).collect();
                    let ret = decl.ret.clone();
                    let mut bindings = Env::new();
                    if !type_args.is_empty() {
                        // The types are written out: `name<i32>(...)`.
                        if type_args.len() != params.len() {
                            let message = format!(
                                "{what} has {} type parameter{}, but {} type argument{} were given",
                                params.len(),
                                plural(params.len()),
                                type_args.len(),
                                plural(type_args.len())
                            );
                            return err(span, message);
                        }
                        for (param, ty) in params.iter().zip(&type_args) {
                            if let TypeExpr::Unit(span) = ty {
                                return err(*span, "`()` cannot be used as a type argument");
                            }
                            let ty = self.resolve(ty)?;
                            bindings.insert(param.clone(), ty);
                        }
                    } else if let (Some(ret), Some(expected)) = (&ret, expected) {
                        // The expected type can decide a parameter that only the result mentions.
                        if expected.has_value() {
                            self.bind(ret, expected, &params, &mut bindings);
                        }
                    }
                    let type_args = self.check_generic_args(&what, &params, &declared, &modes, &mut args, bindings, span)?;
                    for bound in self.types.generic_fns[&name].bounds.clone() {
                        let Some(ty) = params.iter().position(|param| *param == bound.param).map(|index| &type_args[index]) else {
                            continue;
                        };
                        if !self.implements(&bound.trait_name, ty) {
                            let message = format!(
                                "type `{ty}` does not implement trait `{}`, which type parameter `{}` of {what} needs",
                                bound.trait_name, bound.param
                            );
                            return err(span, message);
                        }
                    }
                    let instance = self.types.instantiate_fn(&name, type_args, span)?;
                    let ret = self.types.fns[&instance].ret.clone();
                    expr.kind = ExprKind::FnCall { name: instance, args };
                    return Ok(ret);
                }
                let Some(sig) = self.types.fns.get(&name).cloned() else {
                    // A method of a trait, called as a function.
                    if let Some(receiver) = args.first() {
                        if let Some((method, sig)) = self.trait_method(&name, None, receiver, callee.span)? {
                            self.check_args(&format!("method `{name}`"), &sig.params, &sig.modes, &mut args, span)?;
                            expr.kind = ExprKind::FnCall { name: method, args };
                            return Ok(sig.ret);
                        }
                    }
                    if name == MUT_OF {
                        return err(callee.span, format!("`{MUT_OF}` is not a value: it is written where a function takes a `&mut` borrow, as in `change({MUT_OF}(&cell.value))`"));
                    }
                    return err(callee.span, format!("unknown function `{name}`"));
                };
                if !type_args.is_empty() {
                    return err(callee.span, format!("{what} has no type parameters"));
                }
                if let Some(decl) = self.types.externs.get(&name).filter(|decl| decl.variadic).cloned() {
                    // Each call of a function with `...` is a function of
                    // its own, with the arguments of that call.
                    let fixed = sig.params.len();
                    if args.len() < fixed {
                        let message = format!("{what} takes at least {fixed} argument{}, but {} were given", plural(fixed), args.len());
                        return err(span, message);
                    }
                    let (first, rest) = args.split_at_mut(fixed);
                    self.check_args(&what, &sig.params, &sig.modes, first, span)?;
                    let mut sig = sig;
                    for arg in rest {
                        let (ty, arg_span) = self.check_arg(arg, Mode::Own, None)?;
                        if !matches!(ty, Ty::I32 | Ty::I64 | Ty::F64 | Ty::Bool | Ty::Str | Ty::Ptr) {
                            let message = format!(
                                "a C function cannot take a `{ty}` for `...`; the types it can take there are `i32`, `i64`, `f64`, `bool`, `str` and `Ptr`"
                            );
                            return err(arg_span, message);
                        }
                        sig.params.push(ty);
                        sig.modes.push(Mode::Own);
                    }
                    let extra: Vec<String> = sig.params[fixed..].iter().map(|ty| ty.to_string()).collect();
                    let instance = format!("{name}(... {})", extra.join(" "));
                    let ret = sig.ret.clone();
                    self.types.fns.insert(instance.clone(), sig);
                    self.types.externs.insert(instance.clone(), decl);
                    expr.kind = ExprKind::FnCall { name: instance, args };
                    return Ok(ret);
                }
                self.check_args(&what, &sig.params, &sig.modes, &mut args, span)?;
                expr.kind = ExprKind::FnCall { name, args };
                Ok(sig.ret)
            }
            ExprKind::Field(base, variant) => {
                if let ExprKind::Ident(short) = &base.kind {
                    if self.lookup(short).is_none() {
                        let enum_name = &self.types.names.full(self.module, short, base.span, "type")?;
                        let what = format!("variant `{enum_name}.{variant}`");
                        let no_variant = || err(callee.span, format!("enum `{enum_name}` has no variant `{variant}`"));
                        if let Some(decl) = self.types.generic_enums.get(enum_name) {
                            let Some(index) = decl.variants.iter().position(|v| v.name == variant) else {
                                return no_variant();
                            };
                            let params = decl.generics.clone();
                            let declared = decl.variants[index].payload.clone();
                            let modes = vec![Mode::Own; declared.len()];
                            let bindings = self.expected_bindings(enum_name, &params, expected);
                            let type_args = self.check_generic_args(&what, &params, &declared, &modes, &mut args, bindings, span)?;
                            let ty = self.types.instantiate(enum_name, type_args, span)?;
                            expr.kind = ExprKind::EnumCtor { enum_name: ty.to_string(), variant: index, args };
                            return Ok(ty);
                        }
                        if let Some(info) = self.types.enums.get(enum_name) {
                            let Some(index) = info.variants.iter().position(|(name, _)| name == &variant) else {
                                return no_variant();
                            };
                            let payload = info.variants[index].1.clone();
                            self.check_args(&what, &payload, &vec![Mode::Own; payload.len()], &mut args, span)?;
                            expr.kind = ExprKind::EnumCtor { enum_name: enum_name.clone(), variant: index, args };
                            return Ok(Ty::Enum(enum_name.clone()));
                        }
                    }
                }
                // `Trait.method(value, args)` names the trait.
                if let ExprKind::Ident(short) = &base.kind {
                    if self.lookup(short).is_none() {
                        let named = self.types.names.full(self.module, short, base.span, "trait")?;
                        if self.types.traits.contains_key(&named) {
                            let found = match args.first() {
                                Some(receiver) => self.trait_method(&variant, Some(&named), receiver, callee.span)?,
                                None => None,
                            };
                            let Some((method, sig)) = found else {
                                return err(callee.span, format!("trait `{named}` has no method `{variant}` for this value"));
                            };
                            self.check_args(&format!("method `{variant}`"), &sig.params, &sig.modes, &mut args, span)?;
                            expr.kind = ExprKind::FnCall { name: method, args };
                            return Ok(sig.ret);
                        }
                    }
                }
                if let ExprKind::Ident(unknown) = &base.kind {
                    if self.lookup(unknown).is_none() {
                        let message = format!("unknown name `{unknown}`: it is not a variable, an enum, or an imported module");
                        return err(base.span, message);
                    }
                }
                // A field that holds a function value is called.
                let mut field = Expr::new(ExprKind::Field(base.clone(), variant.clone()), callee.span);
                if let Ok(ty @ (Ty::Fn(..) | Ty::Bound(_))) = self.check_expr(&mut field, None) {
                    return self.call_value(expr, field, ty, args);
                }
                // `value.function(args)` is `function(value, args)`. The
                // value is borrowed the way the first parameter asks for.
                // A method of a trait that the type has comes before a
                // function of that name, which may only be there because
                // a module that was imported has one. The name of such a
                // method is not looked up as a function: a function of
                // the main file with that name is not one that another
                // module can see.
                let is_method = self.has_trait_method(&variant, &base)?;
                let method = match is_method {
                    true => String::new(),
                    false => self.types.names.full(self.module, &variant, callee.span, "function")?,
                };
                let mode = match (is_method, self.types.generic_fns.get(&method), self.types.fns.get(&method)) {
                    (false, Some(decl), _) => decl.params.first().map(|param| param.mode),
                    (false, None, Some(sig)) => sig.modes.first().copied(),
                    _ => {
                        // A method of a trait that the type of the value implements.
                        let Some((method, sig)) = self.trait_method(&variant, None, &base, callee.span)? else {
                            return err(callee.span, format!("unknown function `{variant}`"));
                        };
                        let receiver = match sig.modes[0] {
                            Mode::Own => *base,
                            mode => {
                                let span = base.span;
                                Expr::new(ExprKind::Borrow { mutable: mode == Mode::Mut, expr: base }, span)
                            }
                        };
                        args.insert(0, receiver);
                        self.check_args(&format!("method `{variant}`"), &sig.params, &sig.modes, &mut args, span)?;
                        expr.kind = ExprKind::FnCall { name: method, args };
                        return Ok(sig.ret);
                    }
                };
                let Some(mode) = mode else {
                    return err(callee.span, format!("function `{variant}` takes no arguments, so it cannot be called on a value"));
                };
                let receiver = match mode {
                    Mode::Own => *base,
                    _ => {
                        let span = base.span;
                        Expr::new(ExprKind::Borrow { mutable: mode == Mode::Mut, expr: base }, span)
                    }
                };
                args.insert(0, receiver);
                let function = Expr::new(ExprKind::Ident(variant), callee.span);
                expr.kind = ExprKind::Call { callee: Box::new(function), type_args, args };
                self.check_call(expr, expected)
            }
            other => {
                callee.kind = other;
                match self.check_expr(&mut callee, None)? {
                    ty @ (Ty::Fn(..) | Ty::Bound(_)) => self.call_value(expr, *callee, ty, args),
                    other => err(callee.span, format!("this expression has the type `{other}` and cannot be called")),
                }
            }
        }
    }

    fn check_field(&mut self, expr: &mut Expr, expected: Option<&Ty>) -> Result<Ty> {
        let span = expr.span;
        let ExprKind::Field(base, field) = &mut expr.kind else { unreachable!() };

        // `module.Enum.Variant`: the first two parts become one name.
        if let ExprKind::Field(inner, name) = &base.kind {
            if let ExprKind::Ident(module) = &inner.kind {
                if self.lookup(module).is_none() && self.types.names.is_qualifier(self.module, module) {
                    base.kind = ExprKind::Ident(format!("{module}.{name}"));
                }
            }
        }

        // `module.NAME`: a constant or a function of an imported module.
        if let ExprKind::Ident(module) = &base.kind {
            if self.lookup(module).is_none() && self.types.names.is_qualifier(self.module, module) {
                let name = format!("{module}.{field}");
                return match self.named_value(expr, &name, expected)? {
                    Some(ty) => Ok(ty),
                    None => err(span, format!("`{name}` is not a constant or a function")),
                };
            }
        }

        if let ExprKind::Ident(short) = &base.kind {
            if self.lookup(short).is_none() {
                let enum_name = &self.types.names.full(self.module, short, base.span, "type")?;
                // `Enum.Variant` without arguments. `found` is the variant's
                // index and the number of values it needs.
                let generic = self.types.generic_enums.get(enum_name);
                let found = match (generic, self.types.enums.get(enum_name)) {
                    (Some(decl), _) => Some(decl.variants.iter().position(|v| &v.name == field).map(|i| (i, decl.variants[i].payload.len()))),
                    (None, Some(info)) => Some(info.variants.iter().position(|(name, _)| name == field).map(|i| (i, info.variants[i].1.len()))),
                    (None, None) => None,
                };
                if let Some(found) = found {
                    let Some((index, count)) = found else {
                        return err(span, format!("enum `{enum_name}` has no variant `{field}`"));
                    };
                    if count != 0 {
                        return err(span, format!("variant `{enum_name}.{field}` needs {count} value{}", plural(count)));
                    }
                    let ty = match generic.map(|decl| decl.generics.clone()) {
                        Some(params) => {
                            let bindings = self.expected_bindings(enum_name, &params, expected);
                            let what = format!("`{enum_name}.{field}`");
                            let type_args = self.type_args(&what, &params, &bindings, span)?;
                            self.types.instantiate(enum_name, type_args, span)?
                        }
                        None => Ty::Enum(enum_name.clone()),
                    };
                    expr.kind = ExprKind::EnumCtor { enum_name: ty.to_string(), variant: index, args: Vec::new() };
                    return Ok(ty);
                }
            }
        }

        let mut base_ty = self.check_expr(base, None)?;
        // A field of a shared struct is read through the `Shared`.
        if let Ty::Shared(inner) = &base_ty {
            if matches!(**inner, Ty::Struct(_)) {
                base_ty = self.deref(base);
            }
        }
        let Ty::Struct(struct_name) = &base_ty else {
            return err(span, format!("type `{base_ty}` has no field `{field}`"));
        };
        if self.types.is_private(self.module, struct_name, field) {
            return err(span, format!("field `{field}` of `{struct_name}` is private: only the module of the struct reads or writes it"));
        }
        match self.types.structs[struct_name].fields.iter().find(|(name, _)| name == field) {
            Some((_, ty)) => Ok(ty.clone()),
            None => err(span, format!("struct `{struct_name}` has no field `{field}`")),
        }
    }

    /// True if a type implements a trait: there is an `impl` for it, or it
    /// is a type parameter of this function with the trait as a bound.
    fn implements(&self, trait_name: &str, ty: &Ty) -> bool {
        match ty {
            // Not decided yet; checked again when it is.
            Ty::Param(name) if name.starts_with('?') => true,
            Ty::Param(name) => self.bounds.iter().any(|bound| bound.param == *name && bound.trait_name == trait_name),
            Ty::Never | Ty::Unknown => true,
            _ if trait_name == C_TYPE => self.types.c_layout(ty),
            _ => self.types.impls.contains(&(trait_name.to_string(), ty.to_string())),
        }
    }

    /// True if the type of `receiver` is known and implements a trait
    /// that has a method `method`.
    fn has_trait_method(&mut self, method: &str, receiver: &Expr) -> Result<bool> {
        let candidates: Vec<String> =
            self.types.traits.values().filter(|decl| decl.methods.iter().any(|declared| declared.name == method)).map(|decl| decl.name.clone()).collect();
        if candidates.is_empty() {
            return Ok(false);
        }
        let mut probe = match &receiver.kind {
            ExprKind::Borrow { expr, .. } => (**expr).clone(),
            _ => receiver.clone(),
        };
        let Ok(ty) = self.check_expr(&mut probe, None) else { return Ok(false) };
        let ty = match ty {
            Ty::Param(name) if name.starts_with('?') => return Ok(false),
            Ty::Never | Ty::Unknown => return Ok(false),
            Ty::Shared(inner) if !candidates.iter().any(|name| self.implements(name, &Ty::Shared(inner.clone()))) => *inner,
            other => other,
        };
        Ok(candidates.iter().any(|name| self.implements(name, &ty)))
    }

    /// The function that `method` is for the value `receiver`, if it is a
    /// method of a trait that the type of the value implements: its name,
    /// such as `Show.show<Point>`, and its signature. `only` names the
    /// trait to look in.
    fn trait_method(&mut self, method: &str, only: Option<&str>, receiver: &Expr, span: Span) -> Result<Option<(String, FnSig)>> {
        let mut candidates: Vec<String> = self
            .types
            .traits
            .values()
            .filter(|decl| only.is_none_or(|name| name == decl.name) && decl.methods.iter().any(|declared| declared.name == method))
            .map(|decl| decl.name.clone())
            .collect();
        if candidates.is_empty() {
            return Ok(None);
        }
        // The type of the value, found on a copy: the value itself is
        // checked later, as an argument.
        let mut probe = match &receiver.kind {
            ExprKind::Borrow { expr, .. } => (**expr).clone(),
            _ => receiver.clone(),
        };
        let mut ty = self.check_expr(&mut probe, None)?;
        if matches!(&ty, Ty::Param(name) if name.starts_with('?')) {
            return Ok(None);
        }
        candidates.retain(|name| self.implements(name, &ty));
        // A method of the value inside a `Shared` is found through it.
        if let (true, Ty::Shared(inner)) = (candidates.is_empty(), &ty) {
            let inner = (**inner).clone();
            candidates = self.types.traits.values().map(|decl| decl.name.clone()).collect();
            candidates.retain(|name| {
                only.is_none_or(|wanted| wanted == name)
                    && self.types.traits[name].methods.iter().any(|declared| declared.name == method)
                    && self.implements(name, &inner)
            });
            ty = inner;
        }
        let trait_name = match candidates.as_slice() {
            [] if only.is_none() => {
                return err(span, format!("type `{ty}` does not implement a trait with a method `{method}`"));
            }
            [] => return Ok(None),
            [one] => one.clone(),
            [first, second, ..] => {
                let message = format!(
                    "`{method}` is a method of trait `{first}` and of trait `{second}` for `{ty}`; write `{first}.{method}(...)` or `{second}.{method}(...)`"
                );
                return err(span, message);
            }
        };
        if trait_name == DROP {
            return err(span, "`drop` runs by itself when the owner of the value ends, and cannot be called; to end a value sooner, give it to a function that takes it");
        }
        let name = instance_name(&format!("{trait_name}.{method}"), std::slice::from_ref(&ty));
        if !self.types.fns.contains_key(&name) {
            // The type is a type parameter: the trait gives the signature.
            let declared = self.types.traits[&trait_name].methods.iter().find(|declared| declared.name == method).cloned();
            let declared = declared.expect("the trait was chosen for this method");
            let env: Env = [("Self".to_string(), ty)].into_iter().collect();
            let sig = self.types.fn_sig(&declared.params, &declared.ret, &env)?;
            self.types.fns.insert(name.clone(), sig);
        }
        let sig = self.types.fns[&name].clone();
        Ok(Some((name, sig)))
    }

    /// A place that is written to may be inside a `Shared` value. Each
    /// such value is made the only owner first, by `shared_unique`.
    fn written_through(&mut self, place: &Expr) -> Result<()> {
        match &place.kind {
            ExprKind::Field(base, _) | ExprKind::Index(base, _) => self.written_through(base),
            ExprKind::Deref(base) => {
                self.written_through(base)?;
                self.types.instantiate_fn("shared_unique", vec![place.ty.clone()], place.span)?;
                Ok(())
            }
            _ => Ok(()),
        }
    }

    /// True for a place inside a `Shared` value.
    fn through_shared(expr: &Expr) -> bool {
        match &expr.kind {
            ExprKind::Field(base, _) | ExprKind::Index(base, _) => Self::through_shared(base),
            ExprKind::Deref(_) => true,
            _ => false,
        }
    }

    /// Puts `*` around an expression of type `Shared<T>`, which has been
    /// checked, and returns `T`.
    fn deref(&self, expr: &mut Expr) -> Ty {
        let Ty::Shared(inner) = expr.ty.clone() else { unreachable!("only a `Shared` is read through") };
        let shared = std::mem::replace(expr, Expr::new(ExprKind::Bool(false), expr.span));
        *expr = Expr::new(ExprKind::Deref(Box::new(shared)), expr.span);
        expr.ty = (*inner).clone();
        *inner
    }

    fn check_kind(&mut self, expr: &mut Expr, expected: Option<&Ty>) -> Result<Ty> {
        let span = expr.span;
        if let ExprKind::Bits(value) = expr.kind {
            let ty = if expected == Some(&Ty::I64) { Ty::I64 } else { Ty::I32 };
            expr.kind = ExprKind::Int(bits_as(value, &ty));
        }
        match &mut expr.kind {
            ExprKind::Int(value) => {
                let ty = if expected == Some(&Ty::I64) { Ty::I64 } else { Ty::I32 };
                let (min, max) = if ty == Ty::I64 { (i64::MIN as i128, i64::MAX as i128) } else { (i32::MIN as i128, i32::MAX as i128) };
                if *value < min || *value > max {
                    return err(span, format!("integer literal `{value}` does not fit in `{ty}`"));
                }
                Ok(ty)
            }
            ExprKind::Bits(_) => unreachable!("made an `Int` above"),
            ExprKind::Float(_) => Ok(Ty::F64),
            ExprKind::Bool(_) => Ok(Ty::Bool),
            ExprKind::Str(_) => Ok(Ty::Str),
            ExprKind::Ident(name) => {
                if let Some((ty, _, _)) = self.lookup(name) {
                    return Ok(ty.clone());
                }
                let name = name.clone();
                if let Some(ty) = self.named_value(expr, &name, expected)? {
                    return Ok(ty);
                }
                let full = self.types.names.full(self.module, &name, span, "name")?;
                if self.types.kinds.contains_key(&full) {
                    return err(span, format!("`{name}` is a type, not a value"));
                }
                err(span, format!("unknown variable `{name}`"))
            }
            ExprKind::Deref(operand) => match self.check_expr(operand, None)? {
                Ty::Shared(inner) => Ok(*inner),
                other => err(span, format!("`*` reads the value of a `Shared`, found `{other}`")),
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
                    // Two handles are the same if they name the same value.
                    BinOp::Eq | BinOp::Ne => operand.is_numeric() || operand == Ty::Bool || matches!(operand, Ty::Handle(_) | Ty::Ptr | Ty::Fn(..)),
                    _ if op.is_bits() => matches!(operand, Ty::I32 | Ty::I64),
                    _ => operand.is_numeric(),
                };
                if !allowed && operand != Ty::Never {
                    return err(span, format!("operator `{}` cannot be used with `{operand}`", op.symbol()));
                }
                Ok(if op.is_arith() { operand } else { Ty::Bool })
            }
            ExprKind::Borrow { .. } => {
                err(span, "a borrow (`&`) can only be written as a function argument or as the value of a `let`")
            }
            ExprKind::Slice { .. } => err(span, "a part of a string or a list can only be borrowed; write `&` before it"),
            ExprKind::FnRef(name) => {
                let sig = self.types.fns[name.as_str()].clone();
                Ok(Ty::Fn(sig.modes.into_iter().zip(sig.params).collect(), Box::new(sig.ret)))
            }
            ExprKind::Try(inner) => {
                let ty = self.check_expr(inner, None)?;
                let ret = self.ret.clone();
                let of = |ty: &Ty| match ty {
                    Ty::Enum(instance) => self.types.instances.get(instance).filter(|(name, _)| name == "Option" || name == "Result").cloned(),
                    _ => None,
                };
                let Some((kind, args)) = of(&ty) else {
                    return err(inner.span, format!("`?` can only be used on an `Option` or a `Result`, found `{ty}`"));
                };
                match of(&ret) {
                    Some((ret_kind, ret_args)) if ret_kind == kind => {
                        if kind == "Result" && args[1] != ret_args[1] && self.types.wrapping_variant(&ret_args[1], &args[1]).is_none() {
                            let message = format!(
                                "`?` would return an error of type `{}`, but the function returns `{ret}`; the error type of the function can be an enum with one variant that holds a `{}`",
                                args[1], args[1]
                            );
                            return err(span, message);
                        }
                    }
                    _ => {
                        let article = if kind == "Option" { "an" } else { "a" };
                        let message = format!(
                            "`?` on {article} `{kind}` needs the function to return {article} `{kind}`, but it returns `{ret}`"
                        );
                        return err(span, message);
                    }
                }
                Ok(args[0].clone())
            }
            ExprKind::Index(base, index) => {
                let mut base_ty = self.check_expr(base, None)?;
                // A shared list or arena is indexed through the `Shared`.
                if let Ty::Shared(inner) = &base_ty {
                    if matches!(**inner, Ty::List(_) | Ty::Arena(_)) {
                        base_ty = self.deref(base);
                    }
                }
                // A list is indexed by a number, an arena by a handle.
                let (element, wanted) = match base_ty {
                    Ty::List(element) => (element, Ty::I32),
                    Ty::Arena(element) => (element.clone(), Ty::Handle(element)),
                    _ => return err(base.span, format!("only a `List` or an `Arena` can be indexed, found `{base_ty}`")),
                };
                let index_ty = self.check_expr(index, Some(&wanted))?;
                self.unify(&wanted, &index_ty, index.span)?;
                Ok(*element)
            }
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
                if let Some(decl) = self.types.generic_structs.get(name.as_str()) {
                    let params = decl.generics.clone();
                    let declared: Vec<(String, TypeExpr)> = decl.fields.iter().map(|f| (f.name.clone(), f.ty.clone())).collect();
                    let mut bindings = self.expected_bindings(name, &params, expected);
                    let mut later = Vec::new();
                    let mut seen = HashSet::new();
                    for (field, value, field_span) in fields.iter_mut() {
                        let Some((_, field_ty)) = declared.iter().find(|(declared, _)| declared == field) else {
                            return err(*field_span, format!("struct `{name}` has no field `{field}`"));
                        };
                        if self.types.is_private(self.module, name, field) {
                            return err(*field_span, format!("field `{field}` of `{name}` is private, so only the module of the struct makes one"));
                        }
                        if !seen.insert(field.clone()) {
                            return err(*field_span, format!("field `{field}` is set more than once"));
                        }
                        self.check_generic_value(field_ty, Mode::Own, value, &params, &mut bindings, &mut later)?;
                    }
                    if let Some((missing, _)) = declared.iter().find(|(declared, _)| !seen.contains(declared)) {
                        return err(span, format!("missing field `{missing}` in `{name}`"));
                    }
                    let type_args = self.finish_generic(&format!("struct `{name}`"), &params, &bindings, later, span)?;
                    let ty = self.types.instantiate(name, type_args, span)?;
                    *name = ty.to_string();
                    return Ok(ty);
                }
                let Some(info) = self.types.structs.get(name.as_str()) else {
                    return err(span, format!("unknown struct `{name}`"));
                };
                let declared = info.fields.clone();
                let mut seen = HashSet::new();
                for (field, value, field_span) in fields.iter_mut() {
                    let Some((_, field_ty)) = declared.iter().find(|(declared, _)| declared == field) else {
                        return err(*field_span, format!("struct `{name}` has no field `{field}`"));
                    };
                    if self.types.is_private(self.module, name, field) {
                        return err(*field_span, format!("field `{field}` of `{name}` is private, so only the module of the struct makes one"));
                    }
                    if !seen.insert(field.clone()) {
                        return err(*field_span, format!("field `{field}` is set more than once"));
                    }
                    let ty = self.check_expr(value, Some(field_ty))?;
                    self.unify(field_ty, &ty, value.span)?;
                }
                if let Some((missing, _)) = declared.iter().find(|(declared, _)| !seen.contains(declared)) {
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
                    Some(inner) if self.ret_mode != Mode::Own => {
                        // `Option.None` returns no borrow.
                        if self.check_returned_borrow(inner)? {
                            *value = None;
                        }
                    }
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
            ExprKind::Unsafe(block) => {
                self.unsafe_depth += 1;
                let ty = self.check_block(block, expected);
                self.unsafe_depth -= 1;
                // From here on it is an ordinary block.
                let block = std::mem::replace(block, Block { stmts: Vec::new(), tail: None, span });
                expr.kind = ExprKind::Block(block);
                ty
            }
            ExprKind::Assign { op, target, value } => {
                if let ExprKind::Ident(name) = &target.kind {
                    if self.lookup(name).is_none() {
                        let full = self.types.names.full(self.module, name, target.span, "name")?;
                        if self.types.consts.contains_key(&full) {
                            return err(target.span, format!("cannot assign to `{name}` because it is a constant"));
                        }
                    }
                }
                let target_ty = self.check_expr(target, None)?;
                self.check_mutable(target, "assign to")?;
                self.written_through(target)?;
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
                self.optional_at = Some(scrutinee.span);
                let scrutinee_ty = self.check_expr(scrutinee, None);
                self.optional_at = None;
                let scrutinee_ty = scrutinee_ty?;
                let optional = match &scrutinee.kind {
                    ExprKind::FnCall { name, .. } => self.types.fns.get(name).is_some_and(|sig| sig.ret_optional),
                    _ => false,
                };
                if optional {
                    if let Some(arm) = arms.iter().find(|arm| matches!(arm.pat, Pattern::Binding(_))) {
                        return err(arm.span, "a borrow that may not be there has no name of its own; write `Option.Some(name)` and `Option.None`, or `_`");
                    }
                    let in_place = self.borrow_root(scrutinee).unwrap_or(Mode::Shared);
                    self.optional_match = true;
                    let checked = self.check_match(&scrutinee_ty, arms, in_place, expected, span);
                    self.optional_match = false;
                    return checked;
                }
                // In a borrowed enum or a list element, a payload that owns
                // memory stays where it is, and the name bound to it is a
                // borrow of it: `&mut` if the enum can be written to.
                let in_place = if !self.stays_in_place(scrutinee) {
                    Mode::Own
                } else if self.check_mutable(scrutinee, "").is_ok() && !Self::through_shared(scrutinee) {
                    // A pattern on a shared value only reads it.
                    Mode::Mut
                } else {
                    Mode::Shared
                };
                self.check_match(&scrutinee_ty, arms, in_place, expected, span)
            }
            ExprKind::Call { .. }
            | ExprKind::Field(..)
            | ExprKind::FnCall { .. }
            | ExprKind::CallValue { .. }
            | ExprKind::Print(_)
            | ExprKind::EnumCtor { .. } => unreachable!("handled before check_kind"),
        }
    }

    /// A place can be written to if it is a `let mut` variable, a `&mut`
    /// parameter, or a field of one. `verb` is "assign to" or "mutably borrow".
    fn check_mutable(&self, target: &Expr, verb: &str) -> Result<()> {
        match &target.kind {
            // What a `for` loop walks, when it is the result of a call.
            ExprKind::Ident(name) if name.starts_with("$value") => match self.lookup(name) {
                Some((_, _, Mode::Mut)) => Ok(()),
                _ => {
                    let message = "a `for` loop with `&mut` changes the list that it walks, so the list is a variable or the `&mut` borrow that a call returns";
                    err(target.span, message)
                }
            },
            ExprKind::Ident(name) => match self.lookup(name) {
                Some((_, true, _)) | Some((_, _, Mode::Mut)) => Ok(()),
                // Parameters are in the outermost scope; any other borrow is
                // a name that a pattern bound to a value inside an enum.
                Some((_, _, Mode::Shared)) if !self.scopes[0].contains_key(name) || self.scopes[1..].iter().any(|scope| scope.contains_key(name)) => err(
                    target.span,
                    format!("cannot {verb} `{name}` because the value it refers to cannot be changed here"),
                ),
                Some((_, _, Mode::Shared)) => err(
                    target.span,
                    format!("cannot {verb} `{name}` because it is a `&` borrow; the parameter must be `&mut`"),
                ),
                _ => err(target.span, format!("cannot {verb} `{name}` because it is not declared with `let mut`")),
            },
            ExprKind::Field(base, _) | ExprKind::Index(base, _) => self.check_mutable(base, verb),
            // Writing to a shared value changes this owner only, so the
            // owner has to be a place that can be written to.
            ExprKind::Deref(base) => self.check_mutable(base, verb),
            ExprKind::FnCall { name, .. } => match self.types.fns.get(name).map(|sig| sig.ret_mode) {
                Some(Mode::Mut) => Ok(()),
                Some(Mode::Shared) => {
                    err(target.span, format!("cannot {verb} what `{name}` returns because it is a `&` borrow; the function must return `&mut`"))
                }
                _ => err(target.span, format!("cannot {verb} this expression")),
            },
            _ => err(target.span, format!("cannot {verb} this expression")),
        }
    }

    /// True for a place that a value cannot be moved out of: one reached
    /// through a borrow or through a list element.
    fn stays_in_place(&self, expr: &Expr) -> bool {
        match &expr.kind {
            ExprKind::Ident(_) | ExprKind::FnCall { .. } => self.borrow_root(expr).is_some(),
            ExprKind::Field(base, _) => self.stays_in_place(base),
            ExprKind::Index(..) | ExprKind::Deref(_) | ExprKind::Slice { .. } => true,
            _ => false,
        }
    }

    fn check_match(
        &mut self,
        scrutinee: &Ty,
        arms: &mut [Arm],
        in_place: Mode,
        expected: Option<&Ty>,
        span: Span,
    ) -> Result<Ty> {
        // True for a `match` on a call that returns `Option<&T>`.
        let optional = std::mem::take(&mut self.optional_match);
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
                    if self.types.needs_drop(scrutinee) {
                        // In place, the name is a borrow of the value.
                        let open = matches!(scrutinee, Ty::Param(_)) && in_place == Mode::Mut;
                        let mode = if open { Mode::Shared } else { in_place };
                        self.scopes.last_mut().unwrap().get_mut(name.as_str()).unwrap().2 = mode;
                    }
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
                    // A pattern names a generic enum without its type arguments.
                    let actual = match scrutinee {
                        Ty::Enum(actual)
                            if actual == enum_name
                                || self.types.instances.get(actual).is_some_and(|(generic, _)| generic == enum_name) =>
                        {
                            actual.clone()
                        }
                        _ => {
                            return err(arm.span, format!("pattern `{enum_name}.{variant}` cannot match a value of type `{scrutinee}`"));
                        }
                    };
                    let info = &self.types.enums[actual.as_str()];
                    let Some(found) = info.variants.iter().position(|(name, _)| name == variant) else {
                        return err(arm.span, format!("enum `{enum_name}` has no variant `{variant}`"));
                    };
                    let payload = info.variants[found].1.clone();
                    *enum_name = actual;
                    if payload.len() != bindings.len() {
                        let plural = if payload.len() == 1 { "" } else { "s" };
                        return err(
                            arm.span,
                            format!("variant `{enum_name}.{variant}` has {} value{plural}, but the pattern names {}", payload.len(), bindings.len()),
                        );
                    }
                    *index = found;
                    for (binding, ty) in bindings.iter().zip(&payload) {
                        if let Some(name) = binding {
                            self.declare(name, ty.clone(), false);
                            // The name for a borrow that a call returned
                            // is that borrow, whatever its type.
                            if self.types.needs_drop(ty) || optional {
                                // A value of an open type may turn out to be
                                // copied, so it is never written through.
                                let open = matches!(ty, Ty::Param(_)) && in_place == Mode::Mut && !optional;
                                let mode = if open { Mode::Shared } else { in_place };
                                self.scopes.last_mut().unwrap().get_mut(name.as_str()).unwrap().2 = mode;
                            }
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
                    let info = &self.types.enums[name.as_str()];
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

/// The type parameters that a written type names.
/// True if the written type needs a value of the type parameter:
/// anywhere but as what is returned, by the function itself or by a
/// function type in it.
fn holds(ty: &TypeExpr, param: &str, returned: bool) -> bool {
    match ty {
        TypeExpr::Named(name, args, _) => (name == param && !returned) || args.iter().any(|arg| holds(arg, param, false)),
        TypeExpr::Fn(args, ret, _) => {
            args.iter().any(|(_, arg)| holds(arg, param, false)) || ret.as_ref().is_some_and(|ret| holds(ret, param, true))
        }
        TypeExpr::Unit(_) => false,
    }
}

fn mentioned<'a>(ty: &'a TypeExpr, params: &[String]) -> Vec<&'a String> {
    let mut names = Vec::new();
    match ty {
        TypeExpr::Named(name, args, _) => {
            if params.contains(name) {
                names.push(name);
            }
            for arg in args {
                names.extend(mentioned(arg, params));
            }
        }
        TypeExpr::Fn(args, ret, _) => {
            for (_, arg) in args {
                names.extend(mentioned(arg, params));
            }
            if let Some(ret) = ret {
                names.extend(mentioned(ret, params));
            }
        }
        TypeExpr::Unit(_) => {}
    }
    names
}

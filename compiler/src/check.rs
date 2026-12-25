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
    /// Number of `List<...>` types being resolved around the current
    /// type. A list holds its elements on the heap, so a type may contain
    /// a list of itself.
    behind_list: usize,
    names: Names,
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
}

impl Names {
    /// The full name of a function or type (`kind`) used in a module. A
    /// name that is not declared by the program, such as a built-in or a
    /// misspelling, is returned as it is.
    fn full(&self, module: usize, name: &str, span: Span, kind: &str) -> Result<String> {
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

    fn ty(&self, module: usize, ty: &mut TypeExpr, generics: &[String]) -> Result<()> {
        if let TypeExpr::Named(name, args, span) = ty {
            if !generics.contains(name) {
                *name = self.full(module, name, *span, "type")?;
            }
            for arg in args {
                self.ty(module, arg, generics)?;
            }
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
            ExprKind::Unary(_, a) | ExprKind::Borrow { expr: a, .. } | ExprKind::Field(a, _) | ExprKind::Try(a) => each(&mut [a]),
            ExprKind::Binary(_, a, b) | ExprKind::Index(a, b) | ExprKind::Assign { target: a, value: b, .. } => each(&mut [a, b]),
            ExprKind::Cast(a, ty) => {
                self.ty(module, ty, generics)?;
                self.expr(module, a, generics)
            }
            ExprKind::Call { callee, args } => {
                self.expr(module, callee, generics)?;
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
            ExprKind::Loop { body } | ExprKind::Block(body) => self.block(module, body, generics),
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
    let mut names = Names { visible: vec![HashMap::new(); count], private: vec![HashMap::new(); count], main: HashSet::new() };
    // Per module: (short name, full name) of its `pub` and of its other declarations.
    let mut public: Vec<Vec<(String, String)>> = vec![Vec::new(); count];
    let mut hidden: Vec<Vec<String>> = vec![Vec::new(); count];

    for item in &mut prog.items {
        let (name, module, is_public) = match item {
            Item::Fn(decl) => (&mut decl.name, decl.module, decl.public),
            Item::Struct(decl) => (&mut decl.name, decl.module, decl.public),
            Item::Enum(decl) => (&mut decl.name, decl.module, decl.public),
        };
        let short = name.clone();
        if module == 0 {
            names.main.insert(short.clone());
        } else {
            *name = format!("{}.{short}", prog.modules[module].name);
        }
        names.visible[module].insert(short.clone(), name.clone());
        if is_public {
            public[module].push((short, name.clone()));
        } else {
            hidden[module].push(short);
        }
    }

    for (module, info) in prog.modules.iter().enumerate() {
        for (imported, span) in &info.imports {
            if *imported == module {
                continue;
            }
            let owner = &prog.modules[*imported].name;
            for (short, full) in &public[*imported] {
                if let Some(existing) = names.visible[module].insert(short.clone(), full.clone()) {
                    if &existing != full {
                        let message = format!("module `{owner}` exports `{short}`, but that name is already used here by `{existing}`");
                        return err(*span, message);
                    }
                }
            }
            for short in &hidden[*imported] {
                names.private[module].insert(short.clone(), owner.clone());
            }
        }
    }

    for item in &mut prog.items {
        match item {
            Item::Fn(decl) => {
                let (module, generics) = (decl.module, decl.generics.clone());
                for param in &mut decl.params {
                    names.ty(module, &mut param.ty, &generics)?;
                }
                if let Some(ret) = &mut decl.ret {
                    names.ty(module, ret, &generics)?;
                }
                names.block(module, &mut decl.body, &generics)?;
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
pub const LIST_FNS: [&str; 5] = ["list_new", "list_push", "list_pop", "list_len", "list_swap"];

/// Declarations of the built-in generic functions, without bodies.
fn list_fns() -> Vec<FnDecl> {
    let span = Span::default();
    let named = |name: &str, args: Vec<TypeExpr>| TypeExpr::Named(name.to_string(), args, span);
    let element = || named("T", Vec::new());
    let list = || named("List", vec![element()]);
    let int = || named("i32", Vec::new());
    let param = |name: &str, ty: TypeExpr, mode: Mode| Param { name: name.to_string(), ty, mode, span };
    let decl = |name: &str, params: Vec<Param>, ret: Option<TypeExpr>| FnDecl {
        name: name.to_string(),
        name_span: span,
        module: 0,
        public: false,
        generics: vec!["T".to_string()],
        params,
        ret,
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
const MAX_INSTANCE_NAME: usize = 200;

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
        _ => return None,
    })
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
    /// Size and alignment in bytes, matching the layout LLVM gives the
    /// types emitted by the code generator.
    pub fn size_align(&self, ty: &Ty) -> (u64, u64) {
        match ty {
            Ty::I32 => (4, 4),
            Ty::I64 | Ty::F64 | Ty::Str => (8, 8),
            Ty::String | Ty::List(_) => (24, 8),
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
    pub fn needs_drop(&self, ty: &Ty) -> bool {
        match ty {
            // A type parameter may stand for a type that owns memory.
            Ty::String | Ty::List(_) | Ty::Param(_) => true,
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

    /// Turns a written type into a type, creating instances of generic
    /// types as needed.
    fn resolve(&mut self, ty: &TypeExpr, env: &Env) -> Result<Ty> {
        let TypeExpr::Named(name, args, span) = ty else { return Ok(Ty::Unit) };
        let span = *span;
        let no_arguments = || err(span, format!("type `{name}` does not take type arguments"));
        if let Some(bound) = env.get(name) {
            return if args.is_empty() { Ok(bound.clone()) } else { no_arguments() };
        }
        if let Some(builtin) = builtin_type(name) {
            return if args.is_empty() { Ok(builtin) } else { no_arguments() };
        }
        let unit_argument = |span: Span| err(span, "`()` cannot be used as a type argument");
        if name == "List" {
            let [element] = args.as_slice() else {
                return err(span, format!("type `List` needs 1 type argument, but {} were given", args.len()));
            };
            if let TypeExpr::Unit(span) = element {
                return unit_argument(*span);
            }
            self.behind_list += 1;
            let element = self.resolve(element, env);
            self.behind_list -= 1;
            let element = element?;
            self.lists.insert(element.to_string(), element.clone());
            return Ok(Ty::List(Box::new(element)));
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
        let decl = &self.generic_fns[name];
        let (params, ret) = (decl.params.clone(), decl.ret.clone());
        let env: Env = decl.generics.iter().cloned().zip(args.iter().cloned()).collect();
        let sig = self.fn_sig(&params, &ret, &env)?;
        self.fns.insert(instance.clone(), sig);
        if !LIST_FNS.contains(&name) {
            self.pending.push((instance.clone(), name.to_string(), args));
        }
        Ok(instance)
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
        Ok(FnSig { params: tys, modes: params.iter().map(|param| param.mode).collect(), ret })
    }
}

const BUILTIN_TYPES: [&str; 7] = ["i32", "i64", "f64", "bool", "str", "String", "List"];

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

    // Generic declarations are checked once with their type parameters
    // left open, on a copy of the tables, so that a mistake is reported
    // where it is written and not where the declaration is used.
    let mut open = types.clone();
    let mut open_fns = Vec::new();
    for item in &prog.items {
        let (name, generics, span) = match item {
            Item::Struct(decl) => (&decl.name, &decl.generics, decl.name_span),
            Item::Enum(decl) => (&decl.name, &decl.generics, decl.name_span),
            Item::Fn(_) => continue,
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
        match open.fn_sig(&decl.params, &decl.ret, &env) {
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
    let mut checker = Checker { types, env, module, scopes: vec![HashMap::new()], ret: sig.ret.clone(), loops: Vec::new() };
    checker.check_fn(decl, &sig)
}

/// Builds the tables of structs, enums and function signatures.
fn collect(prog: &Program, tests: bool) -> Result<Types> {
    let mut types = Types::default();

    for item in &prog.items {
        let (name, span, generics, is_struct) = match item {
            Item::Struct(decl) => (&decl.name, decl.name_span, &decl.generics, true),
            Item::Enum(decl) => (&decl.name, decl.name_span, &decl.generics, false),
            Item::Fn(_) => continue,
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

    for (name, sig) in builtins() {
        types.fns.insert(name.into(), sig);
    }
    for decl in list_fns() {
        types.generic_fns.insert(decl.name.clone(), decl);
    }

    let mut main_span = None;
    let mut has_test = false;
    for item in &prog.items {
        let Item::Fn(decl) = item else { continue };
        if decl.name == "print" || types.fns.contains_key(&decl.name) || types.generic_fns.contains_key(&decl.name) {
            let builtin = decl.name == "print"
                || LIST_FNS.contains(&decl.name.as_str())
                || builtins().iter().any(|(name, _)| *name == decl.name);
            let reason = if builtin { "is a built-in function" } else { "is defined more than once" };
            return err(decl.name_span, format!("function `{}` {reason}", decl.name));
        }
        let is_test = tests && decl.name.starts_with("test_");
        if !decl.generics.is_empty() {
            if decl.name == "main" || is_test {
                return err(decl.name_span, format!("function `{}` cannot have type parameters", decl.name));
            }
            types.generic_fns.insert(decl.name.clone(), decl.clone());
            continue;
        }
        let sig = types.fn_sig(&decl.params, &decl.ret, &no_types)?;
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
    /// The module that declares the function being checked.
    module: usize,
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

    fn resolve(&mut self, ty: &TypeExpr) -> Result<Ty> {
        self.types.resolve(ty, &self.env)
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
            ExprKind::Call { .. } => self.check_call(expr, expected)?,
            ExprKind::Field(..) => self.check_field(expr, expected)?,
            _ => self.check_kind(expr, expected)?,
        };
        expr.ty = ty.clone();
        Ok(ty)
    }

    fn arg_count(&self, what: &str, expected: usize, given: usize, span: Span) -> Result<()> {
        if expected == given {
            Ok(())
        } else {
            err(span, format!("{what} takes {expected} argument{}, but {given} were given", plural(expected)))
        }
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
        let ExprKind::Borrow { mutable, expr: inner } = &mut arg.kind else {
            return err(arg_span, format!("this parameter is a borrow; write `{}` before the argument", sigil(wants_mut)));
        };
        if *mutable != wants_mut {
            return err(arg_span, format!("this parameter needs `{}`, found `{}`", sigil(wants_mut), sigil(*mutable)));
        }
        let ty = self.check_expr(inner, expected)?;
        if let Some(expected) = expected {
            self.unify(expected, &ty, inner.span)?;
        }
        if wants_mut && matches!(inner.kind, ExprKind::Ident(_) | ExprKind::Field(..) | ExprKind::Index(..)) {
            self.check_mutable(inner, "mutably borrow")?;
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
        let TypeExpr::Named(name, args, _) = declared else { return };
        if params.contains(name) {
            if !matches!(actual, Ty::Never | Ty::Unknown) {
                bindings.entry(name.clone()).or_insert_with(|| actual.clone());
            }
            return;
        }
        if let (Ty::List(element), "List", [declared]) = (actual, name.as_str(), args.as_slice()) {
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
            Some(missing) => err(
                span,
                format!("cannot infer the type parameter `{missing}` of {what}; give the value a type, as in `let x: Type<...> = ...`"),
            ),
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
            let (ty, span) = self.check_arg(value, mode, None)?;
            self.bind(declared, &ty, params, bindings);
            later.push((declared.clone(), ty, span));
            Ok(())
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
                let name = self.types.names.full(self.module, &name, callee.span, "function")?;
                let what = format!("function `{name}`");
                if let Some(decl) = self.types.generic_fns.get(&name) {
                    let params = decl.generics.clone();
                    let declared: Vec<TypeExpr> = decl.params.iter().map(|param| param.ty.clone()).collect();
                    let modes: Vec<Mode> = decl.params.iter().map(|param| param.mode).collect();
                    let ret = decl.ret.clone();
                    // The expected type can decide a parameter that only the result mentions.
                    let mut bindings = Env::new();
                    if let (Some(ret), Some(expected)) = (&ret, expected) {
                        if expected.has_value() {
                            self.bind(ret, expected, &params, &mut bindings);
                        }
                    }
                    let type_args = self.check_generic_args(&what, &params, &declared, &modes, &mut args, bindings, span)?;
                    let instance = self.types.instantiate_fn(&name, type_args, span)?;
                    let ret = self.types.fns[&instance].ret.clone();
                    expr.kind = ExprKind::FnCall { name: instance, args };
                    return Ok(ret);
                }
                let Some(sig) = self.types.fns.get(&name).cloned() else {
                    return err(callee.span, format!("unknown function `{name}`"));
                };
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
                err(callee.span, "this expression cannot be called; NEXUS has no methods yet")
            }
            _ => err(callee.span, "this expression cannot be called"),
        }
    }

    fn check_field(&mut self, expr: &mut Expr, expected: Option<&Ty>) -> Result<Ty> {
        let span = expr.span;
        let ExprKind::Field(base, field) = &mut expr.kind else { unreachable!() };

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

        let base_ty = self.check_expr(base, None)?;
        let Ty::Struct(struct_name) = &base_ty else {
            return err(span, format!("type `{base_ty}` has no field `{field}`"));
        };
        match self.types.structs[struct_name].fields.iter().find(|(name, _)| name == field) {
            Some((_, ty)) => Ok(ty.clone()),
            None => err(span, format!("struct `{struct_name}` has no field `{field}`")),
        }
    }

    fn check_kind(&mut self, expr: &mut Expr, expected: Option<&Ty>) -> Result<Ty> {
        let span = expr.span;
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
                None if self.types.fns.contains_key(name.as_str())
                    || self.types.generic_fns.contains_key(name.as_str())
                    || name == "print" =>
                {
                    err(span, format!("`{name}` is a function; call it with `{name}(...)`"))
                }
                None if self.types.kinds.contains_key(name.as_str()) => {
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
                        if kind == "Result" && args[1] != ret_args[1] {
                            let message = format!(
                                "`?` would return an error of type `{}`, but the function returns `{ret}`",
                                args[1]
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
                let base_ty = self.check_expr(base, None)?;
                let Ty::List(element) = base_ty else {
                    return err(base.span, format!("only a `List` can be indexed, found `{base_ty}`"));
                };
                let index_ty = self.check_expr(index, Some(&Ty::I32))?;
                self.unify(&Ty::I32, &index_ty, index.span)?;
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
                // In a borrowed enum or a list element, a payload that owns
                // memory stays where it is, and the name bound to it is a
                // borrow of it: `&mut` if the enum can be written to.
                let in_place = if !self.stays_in_place(scrutinee) {
                    Mode::Own
                } else if self.check_mutable(scrutinee, "").is_ok() {
                    Mode::Mut
                } else {
                    Mode::Shared
                };
                self.check_match(&scrutinee_ty, arms, in_place, expected, span)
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
                // Parameters are in the outermost scope; any other borrow is
                // a name that a pattern bound to a value inside an enum.
                Some((_, _, Mode::Shared)) if !self.scopes[0].contains_key(name) || self.scopes[1..].iter().any(|scope| scope.contains_key(name)) => err(
                    target.span,
                    format!("cannot {verb} `{name}` because the value it was matched in cannot be changed here"),
                ),
                Some((_, _, Mode::Shared)) => err(
                    target.span,
                    format!("cannot {verb} `{name}` because it is a `&` borrow; the parameter must be `&mut`"),
                ),
                _ => err(target.span, format!("cannot {verb} `{name}` because it is not declared with `let mut`")),
            },
            ExprKind::Field(base, _) | ExprKind::Index(base, _) => self.check_mutable(base, verb),
            _ => err(target.span, format!("cannot {verb} this expression")),
        }
    }

    /// True for a place that a value cannot be moved out of: one reached
    /// through a borrow or through a list element.
    fn stays_in_place(&self, expr: &Expr) -> bool {
        match &expr.kind {
            ExprKind::Ident(name) => self.lookup(name).is_some_and(|(_, _, mode)| *mode != Mode::Own),
            ExprKind::Field(base, _) => self.stays_in_place(base),
            ExprKind::Index(..) => true,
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
                            if self.types.needs_drop(ty) {
                                // A value of an open type may turn out to be
                                // copied, so it is never written through.
                                let open = matches!(ty, Ty::Param(_)) && in_place == Mode::Mut;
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
fn mentioned<'a>(ty: &'a TypeExpr, params: &[String]) -> Vec<&'a String> {
    let mut names = Vec::new();
    if let TypeExpr::Named(name, args, _) = ty {
        if params.contains(name) {
            names.push(name);
        }
        for arg in args {
            names.extend(mentioned(arg, params));
        }
    }
    names
}

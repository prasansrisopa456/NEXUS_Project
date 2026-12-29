//! NEXUS bootstrap compiler.
//!
//! Pipeline: source text -> tokens -> syntax tree -> checked syntax tree
//! -> NIR -> ownership analysis -> LLVM IR. The NIR is verified before and
//! after the ownership analysis.

pub mod ast;
pub mod borrow;
pub mod doc;
pub mod fetch;
pub mod package;
pub mod parallel;
pub mod serve;
pub mod check;
pub mod cshim;
pub mod diag;
pub mod lexer;
pub mod llvm;
pub mod lower;
pub mod nir;
pub mod own;
pub mod parser;
pub mod verify;

use std::path::Path;

pub struct Output {
    module: nir::Module,
    types: check::Types,
    files: Vec<String>,
    module_names: Vec<String>,
    is_test: bool,
    /// Names of the test functions, when compiled as a test file.
    pub tests: Vec<String>,
    /// Paths of the C files that `extern "file.c" fn` declarations name;
    /// they are compiled with the program.
    pub c_sources: Vec<String>,
    /// What the linker is given for the libraries that `extern`
    /// declarations name: `-lname`, the path of a library file, or
    /// `-framework` and a name.
    pub link_args: Vec<String>,
    /// The packages named as `extern "pkg:name" fn`, which `pkg-config`
    /// knows the options for.
    pub packages: Vec<String>,
    /// The directories of the source files that name a header.
    pub include_dirs: Vec<String>,
    /// C code that the compiler wrote to call some of the C functions.
    pub shim: Option<String>,
    /// Whether the program declares any function written in C.
    pub foreign: bool,
}

/// What was compiled, in one of three forms. Each is written when it is
/// asked for: a command needs one of them, or none.
impl Output {
    /// NEXUS IR in text form.
    pub fn nir(&self) -> String {
        self.module.to_string()
    }

    /// LLVM IR in text form.
    pub fn llvm(&self) -> String {
        llvm::generate(&self.module, &self.types, self.entry(), &self.files)
    }

    /// The same program as one LLVM module per source file, main file
    /// first, and several for a very large one. A build compiles each one
    /// on its own.
    pub fn units(&self) -> Vec<String> {
        llvm::generate_units(&self.module, &self.types, self.entry(), &self.files, &self.module_names)
    }

    fn entry(&self) -> llvm::Entry<'_> {
        if self.is_test { llvm::Entry::Tests(&self.tests) } else { llvm::Entry::Program }
    }
}

/// C source of the runtime library, compiled together with every program.
pub const RUNTIME_C: &str = include_str!("runtime.c");

/// The part of the runtime that runs tasks on stacks of their own, also
/// compiled with every program.
pub const TASKS_C: &str = include_str!("tasks.c");

/// The main file and every module it imports, parsed into one program.
struct Sources {
    program: ast::Program,
    /// File names, main file first.
    files: Vec<String>,
    /// The text of every file, joined by `diag::FILE_SEPARATOR`. Spans
    /// are offsets into it.
    text: String,
}

/// Parses the main file and loads its imports. `import a.b` names the
/// file `a/b.nx` of the package of the file that says it, and
/// `import "path"` a file of the package that the path starts with; see
/// `package.rs`. A program without a `nexus.mod` is a package of its
/// own, in the directory of the main file.
fn load(file: &str, src: &str) -> Result<Sources, String> {
    let dir = Path::new(file).parent().unwrap_or(Path::new("")).to_path_buf();
    let canonical = |path: &Path| std::fs::canonicalize(path).unwrap_or(path.to_path_buf());
    let mut sources = Sources { program: ast::Program::default(), files: vec![file.to_string()], text: src.to_string() };
    let mut paths = vec![canonical(Path::new(file))];
    sources.program.modules.push(ast::Module::default());
    // The packages of the program, the first being that of the main
    // file, and the package of each file.
    let mut packages = vec![match package::Package::find(&dir) {
        Some(found) => found?,
        None => package::Package::bare(&dir),
    }];
    let mut package_of = vec![0];

    let mut index = 0;
    let mut start = 0;
    while index < sources.files.len() {
        let end = sources.text[start..].find(diag::FILE_SEPARATOR).map_or(sources.text.len(), |i| start + i);
        let shift = |d: diag::Diag| diag::Diag { msg: d.msg, span: diag::Span::new(d.span.start + start, d.span.end + start) };
        let parsed = lexer::lex(&sources.text[start..end]).map_err(shift).and_then(|mut tokens| {
            for token in &mut tokens {
                token.span = diag::Span::new(token.span.start + start, token.span.end + start);
            }
            parser::parse(tokens)
        });
        let mut parsed = parsed.map_err(|d| diag::render(&d, &sources.files, &sources.text))?;

        for import in &parsed.imports {
            let fail = |sources: &Sources, msg: String| diag::render(&diag::Diag { msg, span: import.span }, &sources.files, &sources.text);
            let from = package_of[index];
            // The package of the imported file, the file, and the name
            // of the module inside its package.
            let (owner, path, inner) = match import.quoted {
                false => (from, packages[from].dir.join(format!("{}.nx", import.path.replace('.', "/"))), import.path.clone()),
                true => {
                    let this = &packages[from];
                    let of_std = package::rest_of(&import.path, package::STD).is_some();
                    if this.path.is_empty() && !of_std {
                        let message = format!("`import \"{}\"` names a package, and this program is not in one: there is no `{}` beside it or above it", import.path, package::FILE);
                        return Err(fail(&sources, message));
                    }
                    // The longest path of a package that the import
                    // starts with: this package, one that it requires,
                    // or the standard library, which needs no `require`.
                    let mut known = Vec::new();
                    if !this.path.is_empty() {
                        known.push((this.path.clone(), this.dir.clone(), None));
                    }
                    known.extend(this.requires.iter().map(|require| (require.path.clone(), require.dir.clone(), require.version.clone())));
                    if of_std && known.iter().all(|(path, ..)| path != package::STD) {
                        let Some(dir) = package::std_dir() else {
                            let message = format!("the standard library was not found for `{}`: there is no `std` beside the compiler or above it; set `NEXUS_STD` to its directory", import.path);
                            return Err(fail(&sources, message));
                        };
                        known.push((package::STD.to_string(), dir, None));
                    }
                    let best = known.iter().filter(|(path, ..)| package::rest_of(&import.path, path).is_some()).max_by_key(|(path, ..)| path.len());
                    let Some((found, found_dir, version)) = best else {
                        let message = format!(
                            "no package for `{}`: `{}` does not require it; add `require <path> <directory>` there",
                            import.path,
                            this.dir.join(package::FILE).display()
                        );
                        return Err(fail(&sources, message));
                    };
                    let rest = package::rest_of(&import.path, found).unwrap().to_string();
                    let found_dir = canonical(found_dir);
                    let owner = match packages.iter().position(|package| canonical(&package.dir) == found_dir) {
                        Some(owner) => owner,
                        None => {
                            if !found_dir.join(package::FILE).is_file() {
                                let message = match version {
                                    Some(version) => format!("`{found}` {version} is not on this machine; run `nexus get` to fetch what `{}` requires", package::FILE),
                                    None => format!("`{}` is not a package: there is no `{}` in `{}`", found, package::FILE, found_dir.display()),
                                };
                                return Err(fail(&sources, message));
                            }
                            // One program has one version of a package.
                            if let Some(other) = packages.iter().find(|package| package.path == *found) {
                                let message = format!(
                                    "the program needs `{found}` twice: from `{}` and from `{}`; make the packages that require it agree on one version",
                                    other.dir.display(),
                                    found_dir.display()
                                );
                                return Err(fail(&sources, message));
                            }
                            let package = package::Package::read(&found_dir)?;
                            if package.path != *found {
                                let message = format!("the package in `{}` is `{}`, not `{}`", found_dir.display(), package.path, found);
                                return Err(fail(&sources, message));
                            }
                            packages.push(package);
                            packages.len() - 1
                        }
                    };
                    let dir = &packages[owner].dir;
                    let (path, inner) = match rest.as_str() {
                        "" => (dir.join("lib.nx"), "lib".to_string()),
                        rest => match dir.join(format!("{rest}.nx")) {
                            file if file.is_file() => (file, package::dotted(rest)),
                            _ => (dir.join(rest).join("lib.nx"), format!("{}.lib", package::dotted(rest))),
                        },
                    };
                    (owner, path, inner)
                }
            };
            let position = match paths.iter().position(|known| *known == canonical(&path)) {
                Some(position) => position,
                None => {
                    let text = std::fs::read_to_string(&path)
                        .map_err(|_| fail(&sources, format!("cannot find module `{}`: there is no file `{}`", import.path, path.display())))?;
                    if text.contains(diag::FILE_SEPARATOR) {
                        return Err(fail(&sources, format!("module `{}` is not a text file", import.path)));
                    }
                    // A module of another package has the path of its
                    // package before its name.
                    let (name, shown) = match owner {
                        0 => (inner.clone(), inner),
                        _ => (format!("{}.{inner}", package::dotted(&packages[owner].path)), import.path.clone()),
                    };
                    sources.text.push(diag::FILE_SEPARATOR);
                    sources.text.push_str(&text);
                    sources.files.push(path.display().to_string());
                    let standard = packages[owner].path == package::STD;
                    sources.program.modules.push(ast::Module { name, shown, imports: Vec::new(), standard });
                    paths.push(canonical(&path));
                    package_of.push(owner);
                    paths.len() - 1
                }
            };
            if position == 0 {
                let msg = format!("`{}` is the program's main file and cannot be imported", import.path);
                return Err(fail(&sources, msg));
            }
            let last = match import.quoted {
                true => import.path.rsplit('/').next().unwrap_or(&import.path).to_string(),
                false => import.path.rsplit('.').next().unwrap_or(&import.path).to_string(),
            };
            let qualifier = import.alias.clone().unwrap_or(last);
            let is_name = qualifier.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !qualifier.starts_with(|c: char| c.is_ascii_digit());
            if !is_name {
                return Err(fail(&sources, format!("`{qualifier}` cannot be the name of a module in a program; give it one with `as`")));
            }
            let import = ast::ImportRef { module: position, qualifier, public: import.public, span: import.span };
            sources.program.modules[index].imports.push(import);
        }
        for item in &mut parsed.items {
            match item {
                ast::Item::Fn(decl) => decl.module = index,
                ast::Item::Struct(decl) => decl.module = index,
                ast::Item::Enum(decl) => decl.module = index,
                ast::Item::Trait(decl) => decl.module = index,
                ast::Item::Extern(decl) => decl.module = index,
                ast::Item::Const(decl) => decl.module = index,
                ast::Item::Impl(decl) => {
                    decl.module = index;
                    decl.methods.iter_mut().for_each(|method| method.module = index);
                }
            }
        }
        sources.program.items.append(&mut parsed.items);
        start = end + 1;
        index += 1;
    }
    Ok(sources)
}

/// Whether `pkg-config` reads this as the name of an installed package.
/// A path or a name ending in `.pc` is a file that a package could bring
/// with it, and what that file says is given to clang as options.
fn is_package_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphanumeric()) && !name.ends_with(".pc") && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '+' | '-' | '_'))
}

/// Compiles the NEXUS program whose main file is `file`, with the text
/// `src`, or returns rendered diagnostics. Imported modules are read from disk. With `tests`
/// set, the result runs the `test_` functions instead of `main`.
pub fn compile(file: &str, src: &str, tests: bool) -> Result<Output, String> {
    let Sources { mut program, files, text } = load(file, src)?;
    let module_names: Vec<String> = program.modules.iter().map(|module| module.name.clone()).collect();
    let src = text.as_str();
    let render = |diags: &[diag::Diag]| diags.iter().map(|d| diag::render(d, &files, src)).collect::<Vec<_>>().join("\n");

    let checked = check::check(&mut program, tests).map_err(|diags| render(&diags))?;
    let types = checked.types;

    // Generic functions are analysed once with their type parameters left
    // open, where a parameter counts as a type that owns memory. A generic
    // function that passes is safe for every type it is used with.
    let (generic_program, generic_types) = checked.generic;
    let (mut generic_module, diags) = lower::lower(&generic_program, &generic_types, src);
    if !diags.is_empty() {
        return Err(render(&diags));
    }
    let diags = borrow::returns(&generic_module, &generic_types);
    if !diags.is_empty() {
        return Err(render(&diags));
    }
    let diags = own::analyze(&mut generic_module, &generic_types, src);
    if !diags.is_empty() {
        return Err(render(&diags));
    }
    let diags = borrow::analyze(&generic_module, &generic_types);
    if !diags.is_empty() {
        return Err(render(&diags));
    }

    let internal_error = |problems: Vec<String>| {
        format!("internal compiler error: the generated IR is invalid. Please report this.\n  {}\n", problems.join("\n  "))
    };

    let (mut module, diags) = lower::lower(&program, &types, src);
    if !diags.is_empty() {
        return Err(render(&diags));
    }
    let problems = verify::verify(&module, &types);
    if !problems.is_empty() {
        return Err(internal_error(problems));
    }

    let diags = borrow::returns(&module, &types);
    if !diags.is_empty() {
        return Err(render(&diags));
    }
    let diags = own::analyze(&mut module, &types, src);
    if !diags.is_empty() {
        return Err(render(&diags));
    }
    let diags = borrow::analyze(&module, &types);
    if !diags.is_empty() {
        return Err(render(&diags));
    }
    let problems = verify::verify(&module, &types);
    if !problems.is_empty() {
        return Err(internal_error(problems));
    }

    let test_names: Vec<String> = if tests {
        module.functions.iter().map(|f| f.name.clone()).filter(|name| check::is_test_name(name)).collect()
    } else {
        Vec::new()
    };
    // A C file, a header and a library file are found next to the
    // source file that names them.
    let (mut c_sources, mut link_args, mut packages, mut include_dirs) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let add = |list: &mut Vec<String>, text: String| {
        if !list.contains(&text) {
            list.push(text);
        }
    };
    // A file that two modules name by two paths is one file, and is
    // given to the linker once, by the path that named it first.
    let mut linked_files = Vec::new();
    for (module, link, span) in types.links() {
        let dir = Path::new(&files[module]).parent().unwrap_or(Path::new(""));
        let is_file = link.contains('/') || [".c", ".a", ".o", ".so", ".dylib"].iter().any(|end| link.ends_with(end));
        if link.ends_with(".h") {
            let dir = if dir.as_os_str().is_empty() { ".".to_string() } else { dir.display().to_string() };
            add(&mut include_dirs, dir);
        } else if let Some(package) = link.strip_prefix("pkg:") {
            if !is_package_name(package) {
                let msg = format!("`{package}` is not the name of a `pkg-config` package, which is made of letters, digits, `.`, `+`, `-`, and `_`, starts with a letter or a digit, and does not end in `.pc`");
                return Err(render(&[diag::Diag { msg, span }]));
            }
            add(&mut packages, package.to_string());
        } else if let Some(framework) = link.strip_prefix("framework:") {
            if !link_args.contains(&framework.to_string()) {
                link_args.extend(["-framework".to_string(), framework.to_string()]);
            }
        } else if is_file {
            let path = dir.join(&link);
            if !path.is_file() {
                let what = if link.ends_with(".c") { "C file" } else { "library file" };
                let msg = format!("cannot find the {what} `{link}`; it is looked for next to this source file");
                return Err(render(&[diag::Diag { msg, span }]));
            }
            let real = std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
            if !linked_files.contains(&real) {
                linked_files.push(real);
                let list = if link.ends_with(".c") { &mut c_sources } else { &mut link_args };
                list.push(path.display().to_string());
            }
        } else {
            add(&mut link_args, format!("-l{link}"));
        }
    }
    let shim = cshim::generate(&types, &files, src);
    let foreign = !types.externs.is_empty();
    Ok(Output { module, types, files, module_names, is_test: tests, tests: test_names, c_sources, link_args, packages, include_dirs, shim, foreign })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_for_pkg_config() {
        for good in ["openssl", "gtk+-3.0", "glib-2.0", "libpq", "sdl2_image"] {
            assert!(is_package_name(good), "{good}");
        }
        for bad in ["", "x.pc", "./x", "/tmp/x", "a/b", "--cflags", "-x", "a b", "a\nb"] {
            assert!(!is_package_name(bad), "{bad:?}");
        }
    }
}

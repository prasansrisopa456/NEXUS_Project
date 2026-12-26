//! Recursive-descent parser.

use crate::ast::*;
use crate::diag::{err, Result, Span};
use crate::lexer::{Tok, Token};

pub fn parse(tokens: Vec<Token>) -> Result<Program> {
    let mut parser = Parser { toks: tokens, pos: 0, no_struct: false, fresh: 0 };
    let mut items = Vec::new();
    let mut imports = Vec::new();
    loop {
        parser.skip_terminators();
        let public = parser.eat(&Tok::Pub);
        if parser.peek() == &Tok::Import {
            let start = parser.bump().span;
            let quoted = matches!(parser.peek(), Tok::Str(_));
            let (mut path, mut end) = match parser.peek().clone() {
                Tok::Str(path) => (path, parser.bump().span),
                _ => parser.ident("a module name")?,
            };
            while !quoted && parser.eat(&Tok::Dot) {
                let (part, span) = parser.ident("a module name")?;
                path = format!("{path}.{part}");
                end = span;
            }
            let mut alias = None;
            if parser.eat(&Tok::As) {
                let (name, span) = parser.ident("a name for the module")?;
                alias = Some(name);
                end = span;
            }
            imports.push(Import { path, alias, public, quoted, span: start.to(end) });
            continue;
        }
        match parser.peek() {
            Tok::Eof if !public => break,
            Tok::Fn => items.push(Item::Fn(FnDecl { public, ..parser.parse_fn()? })),
            Tok::Struct => items.push(Item::Struct(StructDecl { public, ..parser.parse_struct()? })),
            Tok::Enum => items.push(Item::Enum(EnumDecl { public, ..parser.parse_enum()? })),
            // `trait` and `impl` are words with a meaning only here, so
            // they can still be used as names.
            Tok::Ident(word) if word == "trait" => items.push(Item::Trait(TraitDecl { public, ..parser.parse_trait()? })),
            Tok::Ident(word) if word == "impl" && !public => items.push(Item::Impl(parser.parse_impl()?)),
            Tok::Ident(word) if word == "extern" => items.push(Item::Extern(ExternDecl { public, ..parser.parse_extern()? })),
            Tok::Ident(word) if word == "const" => items.push(Item::Const(ConstDecl { public, ..parser.parse_const()? })),
            other => {
                return err(
                    parser.span(),
                    format!("expected `fn`, `struct`, `enum`, `trait`, `impl`, `extern` or `const`, found {}", other.describe()),
                )
            }
        }
    }
    Ok(Program { items, imports, modules: Vec::new() })
}

struct Parser {
    toks: Vec<Token>,
    pos: usize,
    /// Set while parsing an `if`, `while` or `match` head, where `name {`
    /// starts the body and is not a struct literal.
    no_struct: bool,
    /// How many names the parser has made up, for nested patterns.
    fresh: usize,
}

impl Parser {
    fn peek(&self) -> &Tok {
        &self.toks[self.pos].tok
    }

    fn peek_at(&self, offset: usize) -> &Tok {
        &self.toks[(self.pos + offset).min(self.toks.len() - 1)].tok
    }

    fn span(&self) -> Span {
        self.toks[self.pos].span
    }

    fn prev_span(&self) -> Span {
        self.toks[self.pos.saturating_sub(1)].span
    }

    fn bump(&mut self) -> Token {
        let token = self.toks[self.pos].clone();
        if self.pos + 1 < self.toks.len() {
            self.pos += 1;
        }
        token
    }

    fn eat(&mut self, tok: &Tok) -> bool {
        if self.peek() == tok {
            self.bump();
            true
        } else {
            false
        }
    }

    fn expect(&mut self, tok: Tok) -> Result<Span> {
        if self.peek() == &tok {
            Ok(self.bump().span)
        } else {
            err(self.span(), format!("expected {}, found {}", tok.describe(), self.peek().describe()))
        }
    }

    fn ident(&mut self, what: &str) -> Result<(String, Span)> {
        match self.peek() {
            Tok::Ident(name) => {
                let name = name.clone();
                Ok((name, self.bump().span))
            }
            other => err(self.span(), format!("expected {what}, found {}", other.describe())),
        }
    }

    /// True at `..`: two dots with nothing between them.
    fn at_range(&self) -> bool {
        let (first, second) = (&self.toks[self.pos], self.toks.get(self.pos + 1));
        first.tok == Tok::Dot && second.is_some_and(|second| second.tok == Tok::Dot && second.span.start == first.span.end)
    }

    fn skip_newlines(&mut self) {
        while self.peek() == &Tok::Newline {
            self.bump();
        }
    }

    fn skip_terminators(&mut self) {
        while matches!(self.peek(), Tok::Newline | Tok::Semi) {
            self.bump();
        }
    }

    /// After a list element inside braces: accepts `,`, or the closing brace
    /// (possibly on a following line).
    fn list_separator(&mut self) -> Result<()> {
        if self.eat(&Tok::Comma) {
            return Ok(());
        }
        self.skip_newlines();
        if self.peek() == &Tok::RBrace {
            Ok(())
        } else {
            err(self.span(), format!("expected `,` or `}}`, found {}", self.peek().describe()))
        }
    }

    // ---- items ----

    /// `const NAME: type = value`.
    fn parse_const(&mut self) -> Result<ConstDecl> {
        self.bump();
        let (name, name_span) = self.ident("a name for the constant")?;
        if self.peek() != &Tok::Colon {
            return err(self.span(), format!("a constant is written with its type, as in `const {name}: i32 = 10`"));
        }
        self.bump();
        let ty = self.parse_type()?;
        self.expect(Tok::Eq)?;
        let value = self.parse_expr()?;
        Ok(ConstDecl { name, name_span, module: 0, public: false, ty, value })
    }

    /// A parameter type with the way it is passed: `T`, `&T` or `&mut T`.
    fn parse_mode(&mut self) -> Mode {
        match (self.eat(&Tok::Amp), self.eat(&Tok::Mut)) {
            (true, true) => Mode::Mut,
            (true, false) => Mode::Shared,
            (false, _) => Mode::Own,
        }
    }

    fn parse_type(&mut self) -> Result<TypeExpr> {
        // `fn(i32, &String) -> bool`: the type of a function value.
        if self.peek() == &Tok::Fn {
            let start = self.bump().span;
            self.expect(Tok::LParen)?;
            let mut params = Vec::new();
            while self.peek() != &Tok::RParen {
                let mode = self.parse_mode();
                params.push((mode, self.parse_type()?));
                if !self.eat(&Tok::Comma) {
                    break;
                }
            }
            let mut end = self.expect(Tok::RParen)?;
            let ret = if self.eat(&Tok::Arrow) {
                if self.peek() == &Tok::Amp {
                    return err(self.span(), "a function value cannot return a borrow");
                }
                let ret = self.parse_type()?;
                end = ret.span();
                Some(Box::new(ret))
            } else {
                None
            };
            return Ok(TypeExpr::Fn(params, ret, start.to(end)));
        }
        if self.peek() == &Tok::LParen {
            let start = self.bump().span;
            let end = self.expect(Tok::RParen)?;
            return Ok(TypeExpr::Unit(start.to(end)));
        }
        let (mut name, span) = self.ident("a type")?;
        let mut args = Vec::new();
        let mut end = span;
        // `module.Type`
        if self.eat(&Tok::Dot) {
            let (part, part_span) = self.ident("a type name")?;
            name = format!("{name}.{part}");
            end = part_span;
        }
        if self.eat(&Tok::Lt) {
            loop {
                args.push(self.parse_type()?);
                if !self.eat(&Tok::Comma) {
                    break;
                }
            }
            end = self.expect(Tok::Gt)?;
        }
        Ok(TypeExpr::Named(name, args, span.to(end)))
    }

    /// Type parameters after the name of a declaration: `<T, U>`.
    fn parse_generics(&mut self) -> Result<Vec<String>> {
        self.parse_bounded_generics(None)
    }

    /// Type parameters. Those of a function may name the traits they
    /// need, as in `<T: Show + Order, U>`.
    fn parse_bounded_generics(&mut self, mut bounds: Option<&mut Vec<Bound>>) -> Result<Vec<String>> {
        let mut generics = Vec::new();
        if self.eat(&Tok::Lt) {
            loop {
                let (name, span) = self.ident("a type parameter name")?;
                if generics.contains(&name) {
                    return err(span, format!("type parameter `{name}` is defined more than once"));
                }
                if self.peek() == &Tok::Colon {
                    let Some(bounds) = bounds.as_deref_mut() else {
                        return err(self.span(), "only the type parameters of a function can have bounds");
                    };
                    self.bump();
                    loop {
                        let (mut trait_name, mut span) = self.ident("a trait name")?;
                        while self.eat(&Tok::Dot) {
                            let (part, end) = self.ident("a trait name")?;
                            trait_name = format!("{trait_name}.{part}");
                            span = span.to(end);
                        }
                        bounds.push(Bound { param: name.clone(), trait_name, span });
                        if !self.eat(&Tok::Plus) {
                            break;
                        }
                    }
                }
                generics.push(name);
                if !self.eat(&Tok::Comma) {
                    break;
                }
            }
            self.expect(Tok::Gt)?;
        }
        Ok(generics)
    }

    /// `extern fn name(...) -> ...`, with an optional C file or library
    /// name in quotes after `extern`.
    fn parse_extern(&mut self) -> Result<ExternDecl> {
        self.bump();
        let mut links = Vec::new();
        while let Tok::Str(text) = self.peek() {
            links.push(text.clone());
            self.bump();
        }
        let (decl, variadic) = self.parse_signature_with()?;
        if !decl.generics.is_empty() {
            return err(decl.name_span, "a C function cannot have type parameters");
        }
        if decl.ret_mode != Mode::Own {
            return err(decl.name_span, "a C function cannot return a borrow; it returns a `Ptr`");
        }
        if self.peek() == &Tok::LBrace {
            return err(self.span(), "a C function has no body here; it is written in C");
        }
        let symbol = decl.name.clone();
        // `= "C expression"`: what to compute, in place of a call.
        let expr = if self.eat(&Tok::Eq) {
            match self.peek().clone() {
                Tok::Str(text) => {
                    self.bump();
                    Some(text)
                }
                other => return err(self.span(), format!("expected a C expression in quotes, found {}", other.describe())),
            }
        } else {
            None
        };
        if let (Some(span), Some(_)) = (variadic, &expr) {
            return err(span, "a declaration with a C expression cannot take `...`");
        }
        let variadic = variadic.is_some();
        Ok(ExternDecl { name: decl.name, symbol, name_span: decl.name_span, module: 0, public: false, links, variadic, expr, params: decl.params, ret: decl.ret })
    }

    /// `trait Name { fn method(...) -> ... }`: signatures without bodies.
    fn parse_trait(&mut self) -> Result<TraitDecl> {
        self.bump();
        let (name, name_span) = self.ident("a trait name")?;
        self.expect(Tok::LBrace)?;
        let mut methods = Vec::new();
        loop {
            self.skip_terminators();
            if self.eat(&Tok::RBrace) {
                break;
            }
            let decl = self.parse_signature()?;
            if !decl.generics.is_empty() {
                return err(decl.name_span, "a method of a trait cannot have type parameters");
            }
            if decl.ret_mode != Mode::Own {
                return err(decl.name_span, "a method of a trait cannot return a borrow");
            }
            if self.peek() == &Tok::LBrace {
                return err(self.span(), "a method of a trait has no body; the body is written in each `impl`");
            }
            methods.push(TraitMethod { name: decl.name, name_span: decl.name_span, params: decl.params, ret: decl.ret });
        }
        Ok(TraitDecl { name, name_span, module: 0, public: false, methods })
    }

    /// `impl Trait for Type { fn method(...) { ... } }`.
    fn parse_impl(&mut self) -> Result<ImplDecl> {
        self.bump();
        let (mut trait_name, mut trait_span) = self.ident("a trait name")?;
        while self.eat(&Tok::Dot) {
            let (part, span) = self.ident("a trait name")?;
            trait_name = format!("{trait_name}.{part}");
            trait_span = trait_span.to(span);
        }
        match self.peek() {
            Tok::Ident(word) if word == "for" => self.bump(),
            other => return err(self.span(), format!("expected `for` and the type that implements the trait, found {}", other.describe())),
        };
        let ty = self.parse_type()?;
        self.expect(Tok::LBrace)?;
        let mut methods = Vec::new();
        loop {
            self.skip_terminators();
            if self.eat(&Tok::RBrace) {
                break;
            }
            let decl = self.parse_fn()?;
            if !decl.generics.is_empty() {
                return err(decl.name_span, "a method of a trait cannot have type parameters");
            }
            if decl.ret_mode != Mode::Own {
                return err(decl.name_span, "a method of a trait cannot return a borrow");
            }
            methods.push(decl);
        }
        Ok(ImplDecl { trait_name, trait_span, ty, module: 0, methods })
    }

    fn parse_fn(&mut self) -> Result<FnDecl> {
        let mut decl = self.parse_signature()?;
        decl.body = self.parse_block()?;
        Ok(decl)
    }

    /// A function up to its body: name, type parameters with their
    /// bounds, parameters and result type.
    fn parse_signature(&mut self) -> Result<FnDecl> {
        match self.parse_signature_with()? {
            (_, Some(span)) => err(span, "only a C function, declared with `extern fn`, can take `...`"),
            (decl, None) => Ok(decl),
        }
    }

    /// A signature, and the place of the `...` that ends its parameters,
    /// if it is there.
    fn parse_signature_with(&mut self) -> Result<(FnDecl, Option<Span>)> {
        self.expect(Tok::Fn)?;
        let (name, name_span) = self.ident("a function name")?;
        let mut bounds = Vec::new();
        let generics = self.parse_bounded_generics(Some(&mut bounds))?;
        self.expect(Tok::LParen)?;
        let mut params = Vec::new();
        let mut variadic = None;
        while self.peek() != &Tok::RParen {
            if self.peek() == &Tok::Dot {
                let start = self.span();
                self.expect(Tok::Dot)?;
                self.expect(Tok::Dot)?;
                variadic = Some(start.to(self.span()));
                self.expect(Tok::Dot)?;
                break;
            }
            let (pname, span) = self.ident("a parameter name")?;
            self.expect(Tok::Colon)?;
            let mode = self.parse_mode();
            let ty = self.parse_type()?;
            params.push(Param { name: pname, ty, mode, span });
            if !self.eat(&Tok::Comma) {
                break;
            }
        }
        self.expect(Tok::RParen)?;
        let mut ret_optional = false;
        let (ret_mode, ret) = if self.eat(&Tok::Arrow) {
            // `Option<&T>`: a borrow that may not be there.
            let option = matches!(self.peek(), Tok::Ident(word) if word == "Option");
            if option && self.peek_at(1) == &Tok::Lt && self.peek_at(2) == &Tok::Amp {
                self.bump();
                self.bump();
                ret_optional = true;
                let mode = self.parse_mode();
                let ty = self.parse_type()?;
                self.expect(Tok::Gt)?;
                (mode, Some(ty))
            } else {
                let mode = self.parse_mode();
                (mode, Some(self.parse_type()?))
            }
        } else {
            (Mode::Own, None)
        };
        let body = Block { stmts: Vec::new(), tail: None, span: name_span };
        Ok((FnDecl { name, name_span, module: 0, public: false, generics, bounds, params, ret, ret_mode, ret_optional, body }, variadic))
    }

    fn parse_struct(&mut self) -> Result<StructDecl> {
        self.expect(Tok::Struct)?;
        let (name, name_span) = self.ident("a struct name")?;
        let generics = self.parse_generics()?;
        self.expect(Tok::LBrace)?;
        let mut fields = Vec::new();
        loop {
            self.skip_newlines();
            if self.eat(&Tok::RBrace) {
                break;
            }
            let (mut fname, mut span) = self.ident("a field name")?;
            // `private name: T`. `private` alone is still a field name.
            let private = fname == "private" && matches!(self.peek(), Tok::Ident(_));
            if private {
                (fname, span) = self.ident("a field name")?;
            }
            self.expect(Tok::Colon)?;
            let ty = self.parse_type()?;
            fields.push(FieldDecl { name: fname, private, ty, span });
            self.list_separator()?;
        }
        Ok(StructDecl { name, name_span, module: 0, public: false, generics, fields })
    }

    fn parse_enum(&mut self) -> Result<EnumDecl> {
        self.expect(Tok::Enum)?;
        let (name, name_span) = self.ident("an enum name")?;
        let generics = self.parse_generics()?;
        self.expect(Tok::LBrace)?;
        let mut variants = Vec::new();
        loop {
            self.skip_newlines();
            if self.eat(&Tok::RBrace) {
                break;
            }
            let (vname, span) = self.ident("a variant name")?;
            let mut payload = Vec::new();
            if self.eat(&Tok::LParen) {
                while self.peek() != &Tok::RParen {
                    payload.push(self.parse_type()?);
                    if !self.eat(&Tok::Comma) {
                        break;
                    }
                }
                self.expect(Tok::RParen)?;
            }
            variants.push(VariantDecl { name: vname, payload, span });
            self.list_separator()?;
        }
        Ok(EnumDecl { name, name_span, module: 0, public: false, generics, variants })
    }

    // ---- statements ----

    fn parse_block(&mut self) -> Result<Block> {
        let saved = std::mem::replace(&mut self.no_struct, false);
        let result = self.parse_block_inner();
        self.no_struct = saved;
        result
    }

    fn parse_block_inner(&mut self) -> Result<Block> {
        let start = self.expect(Tok::LBrace)?;
        let mut stmts = Vec::new();
        let mut last_has_semi = true;
        loop {
            self.skip_terminators();
            if self.peek() == &Tok::RBrace {
                break;
            }
            if self.peek() == &Tok::Eof {
                return err(start, "this `{` is never closed");
            }
            stmts.push(self.parse_stmt()?);
            last_has_semi = match self.peek() {
                Tok::Semi => true,
                Tok::Newline | Tok::RBrace => false,
                other => {
                    return err(self.span(), format!("expected a new line or `;`, found {}", other.describe()))
                }
            };
        }
        let end = self.expect(Tok::RBrace)?;
        let tail = match stmts.last() {
            Some(Stmt::Expr(_)) if !last_has_semi => match stmts.pop() {
                Some(Stmt::Expr(expr)) => Some(Box::new(expr)),
                _ => unreachable!(),
            },
            _ => None,
        };
        Ok(Block { stmts, tail, span: start.to(end) })
    }

    fn parse_stmt(&mut self) -> Result<Stmt> {
        if matches!(self.peek(), Tok::Ident(word) if word == "const") && matches!(self.peek_at(1), Tok::Ident(_)) {
            return err(self.span(), "a constant is declared outside functions; inside one, write `let`");
        }
        if self.peek() != &Tok::Let {
            return Ok(Stmt::Expr(self.parse_expr_or_assign()?));
        }
        let start = self.bump().span;
        let mutable = self.eat(&Tok::Mut);
        let (name, _) = self.ident("a variable name")?;
        let ty = if self.eat(&Tok::Colon) { Some(self.parse_type()?) } else { None };
        self.expect(Tok::Eq)?;
        let init = self.parse_expr()?;
        let span = start.to(init.span);
        Ok(Stmt::Let { name, mutable, ty, init, span, var_ty: Ty::Unknown })
    }

    /// `for x in &list { ... }`, `for i, x in &mut list { ... }`, and
    /// `for i in start..end { ... }`.
    ///
    /// There is no value that walks a list. The loop is written out here
    /// as the `while` with an index that it stands for, in which the
    /// name of the element is a `let` that borrows `list[index]`, so the
    /// rules of a borrow in a `let` are the rules of the loop:
    ///
    /// ```text
    /// {
    ///     let $list = &list
    ///     let $len = list_len($list)
    ///     let mut $next = 0
    ///     while $next < $len {
    ///         let i = $next
    ///         $next += 1
    ///         let x = &$list[i]
    ///         { ... }
    ///     }
    /// }
    /// ```
    ///
    /// The index goes up before the body, so that `continue` goes on to
    /// the next element. The names with `$` cannot be written in a
    /// program.
    fn parse_for(&mut self) -> Result<Expr> {
        let start = self.bump().span;
        let (first, first_span) = self.ident("a name for the element")?;
        let second = match self.eat(&Tok::Comma) {
            true => Some(self.ident("a name for the element")?),
            false => None,
        };
        match self.peek() {
            Tok::Ident(word) if word == "in" => self.bump(),
            other => return err(self.span(), format!("expected `in`, found {}", other.describe())),
        };
        let id = start.start;
        let hidden = |word: &str| format!("${word}{id}");
        let name = |name: &str, span: Span| Expr::new(ExprKind::Ident(name.to_string()), span);
        let bind = |name: String, mutable: bool, init: Expr| {
            let span = init.span;
            Stmt::Let { name, mutable, ty: None, init, span, var_ty: Ty::Unknown }
        };

        let iter = self.parse_head()?;
        let at = iter.span;
        let mut stmts = Vec::new();
        // The element: the index itself for a range, or a borrow of
        // `list[index]`.
        let element: Option<(String, bool)>;
        let (index, index_span, lower) = if self.at_range() {
            if let Some((_, span)) = second {
                return err(span, "a loop over a range of numbers has one name: `for i in start..end`");
            }
            self.bump();
            self.bump();
            if self.peek() == &Tok::Eq {
                return err(self.span(), "a range ends before its second number; write `start..end + 1` to include it");
            }
            let end = self.parse_head()?;
            // A number written out takes its type from the other end:
            // it is assigned to a variable that starts as the other.
            let literal = |expr: &Expr| matches!(expr.kind, ExprKind::Int(_) | ExprKind::Bits(_));
            let set = |target: &str, value: Expr| {
                let span = value.span;
                let kind = ExprKind::Assign { op: None, target: Box::new(name(target, span)), value: Box::new(value) };
                Stmt::Expr(Expr::new(kind, span))
            };
            match (literal(&iter), literal(&end)) {
                (true, false) => {
                    let span = end.span;
                    stmts.push(bind(hidden("len"), false, end));
                    stmts.push(bind(hidden("next"), true, name(&hidden("len"), span)));
                    stmts.push(set(&hidden("next"), iter));
                }
                (false, true) => {
                    let span = iter.span;
                    stmts.push(bind(hidden("next"), true, iter));
                    stmts.push(bind(hidden("len"), true, name(&hidden("next"), span)));
                    stmts.push(set(&hidden("len"), end));
                }
                _ => {
                    stmts.push(bind(hidden("next"), true, iter));
                    stmts.push(bind(hidden("len"), false, end));
                }
            }
            element = None;
            (first, first_span, None)
        } else {
            let ExprKind::Borrow { mutable, expr: inner } = iter.kind else {
                let message = "a `for` loop borrows the list that it walks; write `&` or `&mut` before it, or `start..end` for a range of numbers";
                return err(at, message);
            };
            // What a call returns gets a name first: its value, or the
            // borrow that it returned.
            let place = match inner.kind {
                ExprKind::Call { .. } => {
                    stmts.push(bind(hidden("value"), false, *inner));
                    Box::new(name(&hidden("value"), at))
                }
                _ => inner,
            };
            stmts.push(bind(hidden("list"), false, Expr::new(ExprKind::Borrow { mutable, expr: place }, at)));
            let len = ExprKind::Call {
                callee: Box::new(name("list_len", at)),
                type_args: Vec::new(),
                args: vec![name(&hidden("list"), at)],
            };
            stmts.push(bind(hidden("len"), false, Expr::new(len, at)));
            let zero = Some(Expr::new(ExprKind::Int(0), at));
            match second {
                // `for i, x in`: the first name is the index.
                Some((second, _)) => {
                    element = Some((second, mutable));
                    (first, first_span, zero)
                }
                None => {
                    element = Some((first, mutable));
                    (hidden("index"), first_span, zero)
                }
            }
        };
        self.finish_for(start, at, stmts, (index, index_span, lower), element, id)
    }

    fn finish_for(
        &mut self,
        start: Span,
        at: Span,
        mut stmts: Vec<Stmt>,
        (index, index_span, lower): (String, Span, Option<Expr>),
        element: Option<(String, bool)>,
        id: usize,
    ) -> Result<Expr> {
        let hidden = |word: &str| format!("${word}{id}");
        let name = |name: &str, span: Span| Expr::new(ExprKind::Ident(name.to_string()), span);
        let bind = |name: String, mutable: bool, init: Expr| {
            let span = init.span;
            Stmt::Let { name, mutable, ty: None, init, span, var_ty: Ty::Unknown }
        };
        if let Some(lower) = lower {
            stmts.push(bind(hidden("next"), true, lower));
        }
        let body = self.parse_block()?;
        let span = start.to(body.span);

        let mut inner = vec![bind(index.clone(), false, name(&hidden("next"), index_span))];
        let step = ExprKind::Assign {
            op: Some(BinOp::Add),
            target: Box::new(name(&hidden("next"), at)),
            value: Box::new(Expr::new(ExprKind::Int(1), at)),
        };
        inner.push(Stmt::Expr(Expr::new(step, at)));
        if let Some((element, mutable)) = element {
            let place = ExprKind::Index(Box::new(name(&hidden("list"), at)), Box::new(name(&index, at)));
            let borrow = ExprKind::Borrow { mutable, expr: Box::new(Expr::new(place, at)) };
            inner.push(bind(element, false, Expr::new(borrow, at)));
        }
        let body_span = body.span;
        let turn = Block { stmts: inner, tail: Some(Box::new(Expr::new(ExprKind::Block(body), body_span))), span: body_span };
        let cond = ExprKind::Binary(BinOp::Lt, Box::new(name(&hidden("next"), at)), Box::new(name(&hidden("len"), at)));
        let walk = ExprKind::While { cond: Box::new(Expr::new(cond, at)), body: turn };
        stmts.push(Stmt::Expr(Expr::new(walk, span)));
        Ok(Expr::new(ExprKind::Block(Block { stmts, tail: None, span }), span))
    }

    fn parse_expr_or_assign(&mut self) -> Result<Expr> {
        let target = self.parse_expr()?;
        let op = match self.peek() {
            Tok::Eq => None,
            Tok::PlusEq => Some(BinOp::Add),
            Tok::MinusEq => Some(BinOp::Sub),
            Tok::StarEq => Some(BinOp::Mul),
            Tok::SlashEq => Some(BinOp::Div),
            Tok::PercentEq => Some(BinOp::Rem),
            Tok::AmpEq => Some(BinOp::BitAnd),
            Tok::PipeEq => Some(BinOp::BitOr),
            Tok::CaretEq => Some(BinOp::BitXor),
            _ => return Ok(target),
        };
        self.bump();
        let value = self.parse_expr()?;
        let span = target.span.to(value.span);
        Ok(Expr::new(ExprKind::Assign { op, target: Box::new(target), value: Box::new(value) }, span))
    }

    // ---- expressions ----

    fn parse_expr(&mut self) -> Result<Expr> {
        self.parse_binary(1)
    }

    /// Parses an expression where a struct literal is allowed again, for
    /// example inside parentheses in an `if` head.
    fn parse_expr_free(&mut self, assign: bool) -> Result<Expr> {
        let saved = std::mem::replace(&mut self.no_struct, false);
        let result = if assign { self.parse_expr_or_assign() } else { self.parse_expr() };
        self.no_struct = saved;
        result
    }

    /// Parses the head of `if`, `while` or `match`.
    fn parse_head(&mut self) -> Result<Expr> {
        let saved = std::mem::replace(&mut self.no_struct, true);
        let result = self.parse_expr();
        self.no_struct = saved;
        result
    }

    /// The operator at this place, how tightly it binds, and how many
    /// tokens it is: `<<`, `>>` and `>>>` are signs that touch, so that
    /// `List<List<i32>>` stays two ends of a type.
    fn binary_op(&self) -> Option<(BinOp, u8, usize)> {
        let touches = |offset: usize, tok: &Tok| {
            let at = self.pos + offset;
            at < self.toks.len() && &self.toks[at].tok == tok && self.toks[at - 1].span.end == self.toks[at].span.start
        };
        match self.peek() {
            Tok::Lt if touches(1, &Tok::Lt) => return Some((BinOp::Shl, 5, 2)),
            Tok::Gt if touches(1, &Tok::Gt) && touches(2, &Tok::Gt) => return Some((BinOp::Ushr, 5, 3)),
            Tok::Gt if touches(1, &Tok::Gt) => return Some((BinOp::Shr, 5, 2)),
            _ => {}
        }
        let (op, prec) = self.simple_op()?;
        Some((op, prec, 1))
    }

    // As in Go: `&` binds like `*`, and `|` and `^` like `+`, so that
    // `a & mask == 0` compares the masked value.
    fn simple_op(&self) -> Option<(BinOp, u8)> {
        Some(match self.peek() {
            Tok::Amp => (BinOp::BitAnd, 5),
            Tok::Pipe => (BinOp::BitOr, 4),
            Tok::Caret => (BinOp::BitXor, 4),
            Tok::PlusPercent => (BinOp::WrapAdd, 4),
            Tok::MinusPercent => (BinOp::WrapSub, 4),
            Tok::StarPercent => (BinOp::WrapMul, 5),
            Tok::OrOr => (BinOp::Or, 1),
            Tok::AndAnd => (BinOp::And, 2),
            Tok::EqEq => (BinOp::Eq, 3),
            Tok::NotEq => (BinOp::Ne, 3),
            Tok::Lt => (BinOp::Lt, 3),
            Tok::Le => (BinOp::Le, 3),
            Tok::Gt => (BinOp::Gt, 3),
            Tok::Ge => (BinOp::Ge, 3),
            Tok::Plus => (BinOp::Add, 4),
            Tok::Minus => (BinOp::Sub, 4),
            Tok::Star => (BinOp::Mul, 5),
            Tok::Slash => (BinOp::Div, 5),
            Tok::Percent => (BinOp::Rem, 5),
            _ => return None,
        })
    }

    fn parse_binary(&mut self, min_prec: u8) -> Result<Expr> {
        let mut lhs = self.parse_cast()?;
        while let Some((op, prec, tokens)) = self.binary_op() {
            if prec < min_prec {
                break;
            }
            for _ in 0..tokens {
                self.bump();
            }
            let rhs = self.parse_binary(prec + 1)?;
            let span = lhs.span.to(rhs.span);
            lhs = Expr::new(ExprKind::Binary(op, Box::new(lhs), Box::new(rhs)), span);
        }
        Ok(lhs)
    }

    fn parse_cast(&mut self) -> Result<Expr> {
        let mut expr = self.parse_unary()?;
        while self.eat(&Tok::As) {
            // A cast target is a plain type name, so that `a as i32 < b` stays a comparison.
            let (name, name_span) = self.ident("a type")?;
            let ty = TypeExpr::Named(name, Vec::new(), name_span);
            let span = expr.span.to(ty.span());
            expr = Expr::new(ExprKind::Cast(Box::new(expr), ty), span);
        }
        Ok(expr)
    }

    fn parse_unary(&mut self) -> Result<Expr> {
        let start = self.span();
        if matches!(self.peek(), Tok::Ident(word) if word == "unsafe") && self.peek_at(1) == &Tok::LBrace {
            self.bump();
            let block = self.parse_block()?;
            let span = start.to(block.span);
            return Ok(Expr::new(ExprKind::Unsafe(block), span));
        }
        match self.peek() {
            Tok::Minus => {
                self.bump();
                // Fold the sign into a literal so that the most negative
                // value of each integer type can be written directly.
                if let Tok::Int(value) = self.peek() {
                    let value = *value as i128;
                    let end = self.bump().span;
                    return Ok(Expr::new(ExprKind::Int(-value), start.to(end)));
                }
                let operand = self.parse_unary()?;
                let span = start.to(operand.span);
                Ok(Expr::new(ExprKind::Unary(UnOp::Neg, Box::new(operand)), span))
            }
            Tok::Bang => {
                self.bump();
                let operand = self.parse_unary()?;
                let span = start.to(operand.span);
                Ok(Expr::new(ExprKind::Unary(UnOp::Not, Box::new(operand)), span))
            }
            Tok::Star => {
                self.bump();
                let operand = self.parse_unary()?;
                let span = start.to(operand.span);
                Ok(Expr::new(ExprKind::Deref(Box::new(operand)), span))
            }
            Tok::Amp => {
                self.bump();
                let mutable = self.eat(&Tok::Mut);
                let operand = self.parse_unary()?;
                let span = start.to(operand.span);
                Ok(Expr::new(ExprKind::Borrow { mutable, expr: Box::new(operand) }, span))
            }
            _ => self.parse_postfix(),
        }
    }

    fn parse_postfix(&mut self) -> Result<Expr> {
        let mut expr = self.parse_primary()?;
        loop {
            match self.peek() {
                Tok::LParen => expr = self.parse_call(expr, Vec::new())?,
                // `name<i32>(...)`: type arguments, if the text up to the
                // closing `>` is a list of types and a `(` follows it.
                // Otherwise `<` is the comparison operator.
                Tok::Lt if matches!(expr.kind, ExprKind::Ident(_) | ExprKind::Field(..)) => {
                    let saved = self.pos;
                    self.bump();
                    let mut type_args = Vec::new();
                    let mut is_call = false;
                    while let Ok(ty) = self.parse_type() {
                        type_args.push(ty);
                        if !self.eat(&Tok::Comma) {
                            is_call = self.eat(&Tok::Gt) && self.peek() == &Tok::LParen;
                            break;
                        }
                    }
                    if !is_call {
                        self.pos = saved;
                        return Ok(expr);
                    }
                    expr = self.parse_call(expr, type_args)?;
                }
                Tok::LBracket => {
                    self.bump();
                    let first = if self.at_range() { None } else { Some(Box::new(self.parse_expr_free(false)?)) };
                    if self.at_range() {
                        // `text[start..end]`: a part of a string.
                        self.bump();
                        self.bump();
                        let last = if self.peek() == &Tok::RBracket { None } else { Some(Box::new(self.parse_expr_free(false)?)) };
                        let end = self.expect(Tok::RBracket)?;
                        let span = expr.span.to(end);
                        expr = Expr::new(ExprKind::Slice { base: Box::new(expr), start: first, end: last }, span);
                        continue;
                    }
                    let end = self.expect(Tok::RBracket)?;
                    let span = expr.span.to(end);
                    let index = first.expect("an index is read when no `..` comes first");
                    expr = Expr::new(ExprKind::Index(Box::new(expr), index), span);
                }
                Tok::Question => {
                    let end = self.bump().span;
                    let span = expr.span.to(end);
                    expr = Expr::new(ExprKind::Try(Box::new(expr)), span);
                }
                // `..` ends the first index of `text[start..end]`.
                Tok::Dot if self.at_range() => return Ok(expr),
                Tok::Dot => {
                    self.bump();
                    let (name, end) = self.ident("a field or variant name")?;
                    let span = expr.span.to(end);
                    // `module.Struct { ... }`
                    if let (ExprKind::Ident(module), Tok::LBrace, false) = (&expr.kind, self.peek(), self.no_struct) {
                        expr = self.parse_struct_literal(format!("{module}.{name}"), expr.span)?;
                        continue;
                    }
                    expr = Expr::new(ExprKind::Field(Box::new(expr), name), span);
                }
                _ => return Ok(expr),
            }
        }
    }

    /// The arguments of a call, from the `(` on.
    fn parse_call(&mut self, callee: Expr, type_args: Vec<TypeExpr>) -> Result<Expr> {
        self.expect(Tok::LParen)?;
        let mut args = Vec::new();
        while self.peek() != &Tok::RParen {
            args.push(self.parse_expr_free(false)?);
            if !self.eat(&Tok::Comma) {
                break;
            }
        }
        let end = self.expect(Tok::RParen)?;
        let span = callee.span.to(end);
        Ok(Expr::new(ExprKind::Call { callee: Box::new(callee), type_args, args }, span))
    }

    fn parse_primary(&mut self) -> Result<Expr> {
        let start = self.span();
        match self.peek().clone() {
            Tok::Int(value) => {
                self.bump();
                Ok(Expr::new(ExprKind::Int(value as i128), start))
            }
            Tok::Bits(value) => {
                self.bump();
                Ok(Expr::new(ExprKind::Bits(value.min(i128::MAX as u128) as i128), start))
            }
            Tok::Float(value) => {
                self.bump();
                Ok(Expr::new(ExprKind::Float(value), start))
            }
            Tok::Str(text) => {
                self.bump();
                Ok(Expr::new(ExprKind::Str(text), start))
            }
            Tok::True | Tok::False => {
                let value = self.bump().tok == Tok::True;
                Ok(Expr::new(ExprKind::Bool(value), start))
            }
            Tok::Ident(word)
                if word == "for"
                    && matches!(self.peek_at(1), Tok::Ident(_))
                    && matches!(self.peek_at(2), Tok::Comma | Tok::Ident(_)) =>
            {
                self.parse_for()
            }
            Tok::Ident(name) => {
                self.bump();
                if self.peek() == &Tok::LBrace && !self.no_struct {
                    return self.parse_struct_literal(name, start);
                }
                Ok(Expr::new(ExprKind::Ident(name), start))
            }
            Tok::LParen => {
                self.bump();
                let inner = self.parse_expr_free(false)?;
                self.expect(Tok::RParen)?;
                Ok(inner)
            }
            Tok::LBrace => {
                let block = self.parse_block()?;
                let span = block.span;
                Ok(Expr::new(ExprKind::Block(block), span))
            }
            Tok::If => self.parse_if(),
            Tok::While => {
                self.bump();
                let cond = self.parse_head()?;
                let body = self.parse_block()?;
                let span = start.to(body.span);
                Ok(Expr::new(ExprKind::While { cond: Box::new(cond), body }, span))
            }
            Tok::Loop => {
                self.bump();
                let body = self.parse_block()?;
                let span = start.to(body.span);
                Ok(Expr::new(ExprKind::Loop { body }, span))
            }
            Tok::Match => self.parse_match(),
            Tok::Break => {
                self.bump();
                Ok(Expr::new(ExprKind::Break, start))
            }
            Tok::Continue => {
                self.bump();
                Ok(Expr::new(ExprKind::Continue, start))
            }
            Tok::Return => {
                self.bump();
                let ends = matches!(self.peek(), Tok::Newline | Tok::Semi | Tok::RBrace | Tok::Comma | Tok::Eof);
                let value = if ends { None } else { Some(Box::new(self.parse_expr()?)) };
                let span = value.as_ref().map_or(start, |v| start.to(v.span));
                Ok(Expr::new(ExprKind::Return(value), span))
            }
            other => err(start, format!("expected an expression, found {}", other.describe())),
        }
    }

    fn parse_struct_literal(&mut self, name: String, start: Span) -> Result<Expr> {
        self.expect(Tok::LBrace)?;
        let mut fields = Vec::new();
        loop {
            self.skip_newlines();
            if self.peek() == &Tok::RBrace {
                break;
            }
            let (fname, fspan) = self.ident("a field name")?;
            self.expect(Tok::Colon)?;
            let value = self.parse_expr_free(false)?;
            fields.push((fname, value, fspan));
            self.list_separator()?;
        }
        let end = self.expect(Tok::RBrace)?;
        Ok(Expr::new(ExprKind::StructLit { name, fields }, start.to(end)))
    }

    fn parse_if(&mut self) -> Result<Expr> {
        let start = self.expect(Tok::If)?;
        let cond = self.parse_head()?;
        let then = self.parse_block()?;
        let mut span = start.to(then.span);

        // `else` may start on the line after the closing brace.
        let saved = self.pos;
        self.skip_newlines();
        let els = if self.eat(&Tok::Else) {
            let branch = if self.peek() == &Tok::If {
                self.parse_if()?
            } else {
                let block = self.parse_block()?;
                let block_span = block.span;
                Expr::new(ExprKind::Block(block), block_span)
            };
            span = span.to(branch.span);
            Some(Box::new(branch))
        } else {
            self.pos = saved;
            None
        };
        Ok(Expr::new(ExprKind::If { cond: Box::new(cond), then, els }, span))
    }

    fn parse_match(&mut self) -> Result<Expr> {
        let start = self.expect(Tok::Match)?;
        let scrutinee = self.parse_head()?;
        self.expect(Tok::LBrace)?;
        let mut rows: Vec<Row> = Vec::new();
        loop {
            self.skip_newlines();
            if self.peek() == &Tok::RBrace {
                break;
            }
            let pat_start = self.span();
            let pat = self.parse_pattern()?;
            let pat_span = pat_start.to(self.prev_span());
            self.expect(Tok::FatArrow)?;
            let body = self.parse_expr_free(true)?;
            rows.push(Row { pats: vec![pat], body, span: pat_span });
            if !self.eat(&Tok::Comma) && !matches!(self.peek(), Tok::Newline | Tok::RBrace) {
                return err(self.span(), format!("expected `,` after match arm, found {}", self.peek().describe()));
            }
        }
        let end = self.expect(Tok::RBrace)?;
        let span = start.to(end);
        let plain: Option<Vec<Pattern>> = rows.iter().map(|row| row.pats[0].plain()).collect();
        if let Some(plain) = plain {
            let arms = rows.into_iter().zip(plain).map(|(row, pat)| Arm { pat, body: row.body, span: row.span }).collect();
            return Ok(Expr::new(ExprKind::Match { scrutinee: Box::new(scrutinee), arms }, span));
        }
        // An arm that names the whole value reads the matched expression
        // again, which is only the same value if it is a variable or field.
        fn is_path(expr: &Expr) -> bool {
            match &expr.kind {
                ExprKind::Ident(_) => true,
                ExprKind::Field(base, _) => is_path(base),
                _ => false,
            }
        }
        if let Some(row) = rows.iter().find(|row| matches!(row.pats[0], Pat::Bind(_))) {
            if !is_path(&scrutinee) {
                return err(row.span, "this `match` has patterns inside patterns, so an arm cannot name the whole value unless a variable or a field is matched; use `_`");
            }
        }
        Ok(self.nest(vec![scrutinee], rows, span))
    }

    /// Turns a `match` whose patterns contain other patterns into nested
    /// `match` expressions with plain patterns, which is what the rest of
    /// the compiler knows. `occurrences` are the values still to be
    /// matched, one per column of patterns; each row is an arm.
    fn nest(&mut self, occurrences: Vec<Expr>, rows: Vec<Row>, span: Span) -> Expr {
        let irrefutable = |pat: &Pat| matches!(pat, Pat::Wild | Pat::Bind(_));
        let first = &rows[0];
        let Some(column) = first.pats.iter().position(|pat| !irrefutable(pat)) else {
            // The first arm matches whatever is left. Its names are bound
            // by a `match` with one arm each.
            let mut body = first.body.clone();
            for (pat, occurrence) in first.pats.iter().zip(&occurrences).rev() {
                if let Pat::Bind(name) = pat {
                    let arm = Arm { pat: Pattern::Binding(name.clone()), body, span: first.span };
                    body = Expr::new(ExprKind::Match { scrutinee: Box::new(occurrence.clone()), arms: vec![arm] }, span);
                }
            }
            return body;
        };

        // The different things the column is compared with, in order.
        let mut heads: Vec<&Pat> = Vec::new();
        for row in &rows {
            let pat = &row.pats[column];
            let same = |other: &&Pat| match (pat, other) {
                (Pat::Variant { enum_name: a, variant: b, parts: c }, Pat::Variant { enum_name: d, variant: e, parts: f }) => {
                    a == d && b == e && c.len() == f.len()
                }
                (Pat::Int(a), Pat::Int(b)) => a == b,
                (Pat::Bool(a), Pat::Bool(b)) => a == b,
                _ => false,
            };
            if !irrefutable(pat) && !heads.iter().any(same) {
                heads.push(pat);
            }
        }

        // A row that names the whole value of this column binds it first.
        let bind_whole = |row: &Row| match &row.pats[column] {
            Pat::Bind(name) => {
                let arm = Arm { pat: Pattern::Binding(name.clone()), body: row.body.clone(), span: row.span };
                Expr::new(ExprKind::Match { scrutinee: Box::new(occurrences[column].clone()), arms: vec![arm] }, span)
            }
            _ => row.body.clone(),
        };
        let (before, after) = (&occurrences[..column], &occurrences[column + 1..]);
        let mut arms = Vec::new();
        for head in heads.clone() {
            let (count, pattern_of) = match head {
                Pat::Variant { parts, .. } => (parts.len(), None),
                Pat::Int(value) => (0, Some(Pattern::Int(*value))),
                Pat::Bool(value) => (0, Some(Pattern::Bool(*value))),
                _ => unreachable!("a head is refutable"),
            };
            let mut inner: Vec<Row> = Vec::new();
            for row in &rows {
                let parts = match (&row.pats[column], head) {
                    (Pat::Variant { enum_name: a, variant: b, parts: c }, Pat::Variant { enum_name: d, variant: e, parts: f })
                        if a == d && b == e && c.len() == f.len() =>
                    {
                        c.clone()
                    }
                    (Pat::Int(a), Pat::Int(b)) if a == b => Vec::new(),
                    (Pat::Bool(a), Pat::Bool(b)) if a == b => Vec::new(),
                    (pat, _) if irrefutable(pat) => vec![Pat::Wild; count],
                    _ => continue,
                };
                let pats = [&row.pats[..column], &parts[..], &row.pats[column + 1..]].concat();
                inner.push(Row { pats, body: bind_whole(row), span: row.span });
            }
            // A part that no arm looks at stays `_`; the others get names.
            let mut bindings = Vec::new();
            let mut parts = Vec::new();
            for index in 0..count {
                if inner.iter().all(|row| row.pats[column + index] == Pat::Wild) {
                    bindings.push(None);
                    parts.push(Expr::new(ExprKind::Ident("_".into()), span));
                } else {
                    self.fresh += 1;
                    let name = format!("${}", self.fresh);
                    parts.push(Expr::new(ExprKind::Ident(name.clone()), span));
                    bindings.push(Some(name));
                }
            }
            let pat = match (pattern_of, head) {
                (Some(pattern), _) => pattern,
                (None, Pat::Variant { enum_name, variant, .. }) => {
                    Pattern::Variant { enum_name: enum_name.clone(), variant: variant.clone(), bindings, index: 0 }
                }
                _ => unreachable!(),
            };
            let arm_span = inner[0].span;
            let body = self.nest([before, &parts[..], after].concat(), inner, span);
            arms.push(Arm { pat, body, span: arm_span });
        }
        let rest: Vec<Row> = rows.iter().filter(|row| irrefutable(&row.pats[column])).cloned().collect();
        if !rest.is_empty() {
            let arm_span = rest[0].span;
            let body = self.nest(occurrences.clone(), rest, span);
            arms.push(Arm { pat: Pattern::Wildcard, body, span: arm_span });
        }
        Expr::new(ExprKind::Match { scrutinee: Box::new(occurrences[column].clone()), arms }, span)
    }

    fn parse_pattern(&mut self) -> Result<Pat> {
        match self.peek().clone() {
            Tok::True | Tok::False => Ok(Pat::Bool(self.bump().tok == Tok::True)),
            Tok::Int(value) | Tok::Bits(value) => {
                self.bump();
                Ok(Pat::Int(value.min(i128::MAX as u128) as i128))
            }
            Tok::Minus if matches!(self.peek_at(1), Tok::Int(_)) => {
                self.bump();
                match self.bump().tok {
                    Tok::Int(value) => Ok(Pat::Int(-(value as i128))),
                    _ => unreachable!(),
                }
            }
            Tok::Ident(name) => {
                self.bump();
                if !self.eat(&Tok::Dot) {
                    return Ok(if name == "_" { Pat::Wild } else { Pat::Bind(name) });
                }
                let (mut name, mut variant) = (name, self.ident("a variant name")?.0);
                // `module.Enum.Variant`
                if self.eat(&Tok::Dot) {
                    name = format!("{name}.{variant}");
                    variant = self.ident("a variant name")?.0;
                }
                let mut parts = Vec::new();
                if self.eat(&Tok::LParen) {
                    while self.peek() != &Tok::RParen {
                        parts.push(self.parse_pattern()?);
                        if !self.eat(&Tok::Comma) {
                            break;
                        }
                    }
                    self.expect(Tok::RParen)?;
                }
                Ok(Pat::Variant { enum_name: name, variant, parts })
            }
            other => err(self.span(), format!("expected a pattern, found {}", other.describe())),
        }
    }
}

/// A pattern as it is written, which may contain other patterns.
#[derive(Clone, PartialEq)]
enum Pat {
    Wild,
    Bind(String),
    Int(i128),
    Bool(bool),
    Variant { enum_name: String, variant: String, parts: Vec<Pat> },
}

impl Pat {
    /// The pattern as the rest of the compiler knows it, if it contains
    /// no pattern other than names and `_`.
    fn plain(&self) -> Option<Pattern> {
        Some(match self {
            Pat::Wild => Pattern::Wildcard,
            Pat::Bind(name) => Pattern::Binding(name.clone()),
            Pat::Int(value) => Pattern::Int(*value),
            Pat::Bool(value) => Pattern::Bool(*value),
            Pat::Variant { enum_name, variant, parts } => {
                let mut bindings = Vec::new();
                for part in parts {
                    bindings.push(match part {
                        Pat::Wild => None,
                        Pat::Bind(name) => Some(name.clone()),
                        _ => return None,
                    });
                }
                Pattern::Variant { enum_name: enum_name.clone(), variant: variant.clone(), bindings, index: 0 }
            }
        })
    }
}

/// One arm of a `match` while nested patterns are taken apart: a pattern
/// for each value still to be matched, and the arm's code.
#[derive(Clone)]
struct Row {
    pats: Vec<Pat>,
    body: Expr,
    span: Span,
}

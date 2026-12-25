//! Recursive-descent parser.

use crate::ast::*;
use crate::diag::{err, Result, Span};
use crate::lexer::{Tok, Token};

pub fn parse(tokens: Vec<Token>) -> Result<Program> {
    let mut parser = Parser { toks: tokens, pos: 0, no_struct: false };
    let mut items = Vec::new();
    let mut imports = Vec::new();
    loop {
        parser.skip_terminators();
        if parser.peek() == &Tok::Import {
            let start = parser.bump().span;
            let (mut path, mut end) = parser.ident("a module name")?;
            while parser.eat(&Tok::Dot) {
                let (part, span) = parser.ident("a module name")?;
                path = format!("{path}.{part}");
                end = span;
            }
            imports.push(Import { path, span: start.to(end) });
            continue;
        }
        let public = parser.eat(&Tok::Pub);
        match parser.peek() {
            Tok::Eof if !public => break,
            Tok::Fn => items.push(Item::Fn(FnDecl { public, ..parser.parse_fn()? })),
            Tok::Struct => items.push(Item::Struct(StructDecl { public, ..parser.parse_struct()? })),
            Tok::Enum => items.push(Item::Enum(EnumDecl { public, ..parser.parse_enum()? })),
            other => {
                return err(parser.span(), format!("expected `fn`, `struct` or `enum`, found {}", other.describe()))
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

    fn parse_type(&mut self) -> Result<TypeExpr> {
        if self.peek() == &Tok::LParen {
            let start = self.bump().span;
            let end = self.expect(Tok::RParen)?;
            return Ok(TypeExpr::Unit(start.to(end)));
        }
        let (name, span) = self.ident("a type")?;
        let mut args = Vec::new();
        let mut end = span;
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
        let mut generics = Vec::new();
        if self.eat(&Tok::Lt) {
            loop {
                let (name, span) = self.ident("a type parameter name")?;
                if generics.contains(&name) {
                    return err(span, format!("type parameter `{name}` is defined more than once"));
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

    fn parse_fn(&mut self) -> Result<FnDecl> {
        self.expect(Tok::Fn)?;
        let (name, name_span) = self.ident("a function name")?;
        let generics = self.parse_generics()?;
        self.expect(Tok::LParen)?;
        let mut params = Vec::new();
        while self.peek() != &Tok::RParen {
            let (pname, span) = self.ident("a parameter name")?;
            self.expect(Tok::Colon)?;
            let mode = match (self.eat(&Tok::Amp), self.eat(&Tok::Mut)) {
                (true, true) => Mode::Mut,
                (true, false) => Mode::Shared,
                (false, _) => Mode::Own,
            };
            let ty = self.parse_type()?;
            params.push(Param { name: pname, ty, mode, span });
            if !self.eat(&Tok::Comma) {
                break;
            }
        }
        self.expect(Tok::RParen)?;
        let ret = if self.eat(&Tok::Arrow) { Some(self.parse_type()?) } else { None };
        let body = self.parse_block()?;
        Ok(FnDecl { name, name_span, module: 0, public: false, generics, params, ret, body })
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
            let (fname, span) = self.ident("a field name")?;
            self.expect(Tok::Colon)?;
            let ty = self.parse_type()?;
            fields.push(FieldDecl { name: fname, ty, span });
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

    fn parse_expr_or_assign(&mut self) -> Result<Expr> {
        let target = self.parse_expr()?;
        let op = match self.peek() {
            Tok::Eq => None,
            Tok::PlusEq => Some(BinOp::Add),
            Tok::MinusEq => Some(BinOp::Sub),
            Tok::StarEq => Some(BinOp::Mul),
            Tok::SlashEq => Some(BinOp::Div),
            Tok::PercentEq => Some(BinOp::Rem),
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

    fn binary_op(&self) -> Option<(BinOp, u8)> {
        Some(match self.peek() {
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
        while let Some((op, prec)) = self.binary_op() {
            if prec < min_prec {
                break;
            }
            self.bump();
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
                Tok::LParen => {
                    self.bump();
                    let mut args = Vec::new();
                    while self.peek() != &Tok::RParen {
                        args.push(self.parse_expr_free(false)?);
                        if !self.eat(&Tok::Comma) {
                            break;
                        }
                    }
                    let end = self.expect(Tok::RParen)?;
                    let span = expr.span.to(end);
                    expr = Expr::new(ExprKind::Call { callee: Box::new(expr), args }, span);
                }
                Tok::LBracket => {
                    self.bump();
                    let index = self.parse_expr_free(false)?;
                    let end = self.expect(Tok::RBracket)?;
                    let span = expr.span.to(end);
                    expr = Expr::new(ExprKind::Index(Box::new(expr), Box::new(index)), span);
                }
                Tok::Question => {
                    let end = self.bump().span;
                    let span = expr.span.to(end);
                    expr = Expr::new(ExprKind::Try(Box::new(expr)), span);
                }
                Tok::Dot => {
                    self.bump();
                    let (name, end) = self.ident("a field or variant name")?;
                    let span = expr.span.to(end);
                    expr = Expr::new(ExprKind::Field(Box::new(expr), name), span);
                }
                _ => return Ok(expr),
            }
        }
    }

    fn parse_primary(&mut self) -> Result<Expr> {
        let start = self.span();
        match self.peek().clone() {
            Tok::Int(value) => {
                self.bump();
                Ok(Expr::new(ExprKind::Int(value as i128), start))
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
        let mut arms = Vec::new();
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
            arms.push(Arm { pat, body, span: pat_span });
            if !self.eat(&Tok::Comma) && !matches!(self.peek(), Tok::Newline | Tok::RBrace) {
                return err(self.span(), format!("expected `,` after match arm, found {}", self.peek().describe()));
            }
        }
        let end = self.expect(Tok::RBrace)?;
        Ok(Expr::new(ExprKind::Match { scrutinee: Box::new(scrutinee), arms }, start.to(end)))
    }

    fn parse_pattern(&mut self) -> Result<Pattern> {
        match self.peek().clone() {
            Tok::True | Tok::False => Ok(Pattern::Bool(self.bump().tok == Tok::True)),
            Tok::Int(value) => {
                self.bump();
                Ok(Pattern::Int(value as i128))
            }
            Tok::Minus if matches!(self.peek_at(1), Tok::Int(_)) => {
                self.bump();
                match self.bump().tok {
                    Tok::Int(value) => Ok(Pattern::Int(-(value as i128))),
                    _ => unreachable!(),
                }
            }
            Tok::Ident(name) => {
                self.bump();
                if !self.eat(&Tok::Dot) {
                    return Ok(if name == "_" { Pattern::Wildcard } else { Pattern::Binding(name) });
                }
                let (variant, _) = self.ident("a variant name")?;
                let mut bindings = Vec::new();
                if self.eat(&Tok::LParen) {
                    while self.peek() != &Tok::RParen {
                        let (binding, _) = self.ident("a name or `_`")?;
                        bindings.push(if binding == "_" { None } else { Some(binding) });
                        if !self.eat(&Tok::Comma) {
                            break;
                        }
                    }
                    self.expect(Tok::RParen)?;
                }
                Ok(Pattern::Variant { enum_name: name, variant, bindings, index: 0 })
            }
            other => err(self.span(), format!("expected a pattern, found {}", other.describe())),
        }
    }
}

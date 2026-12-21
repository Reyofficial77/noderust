//! Recursive-descent parser for Node Script (`.ns`) supporting exact
//! `import <file> from <format> to <target.nodest>` syntax, indented `:` pipelines,
//! inline `->`/`|>` pipes, functions, loops, conditionals, and `on_start`/`on_update(dt)`.

use crate::ast::{BinOp, Expr, Program, Stmt, UnaryOp};
use crate::token::{Span, Token, TokenKind};

pub fn parse(tokens: &[Token]) -> Result<Program, String> {
    let mut p = Parser { tokens, pos: 0 };
    let mut stmts = Vec::new();
    p.skip_trivia();
    while !p.is_eof() {
        stmts.push(p.parse_stmt()?);
        p.skip_trivia();
    }
    Ok(Program { stmts })
}

type CallArgs = (Vec<Expr>, Vec<(String, Expr)>);

struct Parser<'a> {
    tokens: &'a [Token],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> &Token {
        self.tokens
            .get(self.pos)
            .unwrap_or_else(|| self.tokens.last().unwrap())
    }

    fn peek_at(&self, offset: usize) -> &Token {
        self.tokens
            .get(self.pos + offset)
            .unwrap_or_else(|| self.tokens.last().unwrap())
    }

    fn advance(&mut self) -> &Token {
        let idx = self.pos;
        if self.pos + 1 < self.tokens.len() {
            self.pos += 1;
        }
        self.tokens
            .get(idx)
            .unwrap_or_else(|| self.tokens.last().unwrap())
    }

    fn is_eof(&self) -> bool {
        matches!(self.peek().kind, TokenKind::Eof)
    }

    fn skip_trivia(&mut self) {
        while matches!(self.peek().kind, TokenKind::Newline) {
            self.advance();
        }
    }

    fn expect(&mut self, expected: TokenKind, label: &str) -> Result<Span, String> {
        let tok = self.peek().clone();
        if tok.kind == expected {
            self.advance();
            Ok(tok.span)
        } else {
            Err(format!(
                "Line {}, Col {}: Expected {}, got {:?}",
                tok.span.line, tok.span.col, label, tok.kind
            ))
        }
    }

    fn expect_ident(&mut self, label: &str) -> Result<(String, Span), String> {
        let tok = self.peek().clone();
        match tok.kind {
            TokenKind::Ident(name) => {
                self.advance();
                Ok((name, tok.span))
            }
            _ => Err(format!(
                "Line {}, Col {}: Expected {}, got {:?}",
                tok.span.line, tok.span.col, label, tok.kind
            )),
        }
    }

    /// Reads either a quoted string or a bare path/format token sequence (e.g. `kotak.obj`, `../dir/cube.node`).
    fn parse_path_or_ident(&mut self, stop_on: &[TokenKind]) -> Result<String, String> {
        if let TokenKind::Str(s) = self.peek().kind.clone() {
            self.advance();
            return Ok(s);
        }
        let mut out = String::new();
        let start_line = self.peek().span.line;
        while !self.is_eof() {
            let tok = self.peek();
            if tok.span.line != start_line {
                break;
            }
            if stop_on.contains(&tok.kind) {
                break;
            }
            match &tok.kind {
                TokenKind::Newline | TokenKind::Indent | TokenKind::Dedent | TokenKind::RBrace | TokenKind::Colon | TokenKind::Pipe => break,
                TokenKind::Ident(s) => out.push_str(s),
                TokenKind::Int(n) => out.push_str(&n.to_string()),
                TokenKind::Float(f) => out.push_str(&f.to_string()),
                TokenKind::Dot => out.push('.'),
                TokenKind::DotDot => out.push_str(".."),
                TokenKind::Slash => out.push('/'),
                TokenKind::Minus => out.push('-'),
                // Allow keywords as path segments (e.g., `to` or `node`)
                TokenKind::From => out.push_str("from"),
                TokenKind::To => out.push_str("to"),
                TokenKind::In => out.push_str("in"),
                TokenKind::True => out.push_str("true"),
                TokenKind::False => out.push_str("false"),
                _ => break,
            }
            self.advance();
        }
        if out.is_empty() {
            let t = self.peek();
            return Err(format!(
                "Line {}, Col {}: Expected file path or format name, got {:?}",
                t.span.line, t.span.col, t.kind
            ));
        }
        Ok(out)
    }

    fn parse_import_spec(&mut self) -> Result<(String, String, String, Span), String> {
        let span = self.expect(TokenKind::Import, "'import'")?;
        let source = self.parse_path_or_ident(&[TokenKind::From])?;
        self.expect(TokenKind::From, "'from'")?;
        let from_format = self.parse_path_or_ident(&[TokenKind::To])?;
        self.expect(TokenKind::To, "'to'")?;
        let target = self.parse_path_or_ident(&[])?;
        Ok((source, from_format, target, span))
    }

    fn parse_block(&mut self) -> Result<Vec<Stmt>, String> {
        self.expect(TokenKind::LBrace, "'{'")?;
        let mut stmts = Vec::new();
        loop {
            while matches!(
                self.peek().kind,
                TokenKind::Newline | TokenKind::Indent | TokenKind::Dedent
            ) {
                self.advance();
            }
            if matches!(self.peek().kind, TokenKind::RBrace | TokenKind::Eof) {
                break;
            }
            stmts.push(self.parse_stmt()?);
        }
        self.expect(TokenKind::RBrace, "'}'")?;
        Ok(stmts)
    }

    fn parse_stmt(&mut self) -> Result<Stmt, String> {
        while matches!(self.peek().kind, TokenKind::Newline) {
            self.advance();
        }
        let tok = self.peek().clone();
        match tok.kind {
            TokenKind::Create | TokenKind::Let => {
                self.advance();
                let (name, _) = self.expect_ident("variable name")?;
                self.expect(TokenKind::Eq, "'='")?;
                let value = self.parse_expr()?;
                Ok(Stmt::Let {
                    name,
                    value,
                    span: tok.span,
                })
            }
            TokenKind::Import => {
                let (source, from_format, target, span) = self.parse_import_spec()?;
                Ok(Stmt::Import {
                    source,
                    from_format,
                    target,
                    span,
                })
            }
            TokenKind::Fn => {
                self.advance();
                let (name, _) = self.expect_ident("function name")?;
                self.expect(TokenKind::LParen, "'('")?;
                let mut params = Vec::new();
                while !matches!(self.peek().kind, TokenKind::RParen | TokenKind::Eof) {
                    let (pname, _) = self.expect_ident("parameter name")?;
                    let default = if matches!(self.peek().kind, TokenKind::Eq) {
                        self.advance();
                        Some(self.parse_expr()?)
                    } else {
                        None
                    };
                    params.push((pname, default));
                    if matches!(self.peek().kind, TokenKind::Comma) {
                        self.advance();
                    } else {
                        break;
                    }
                }
                self.expect(TokenKind::RParen, "')'")?;
                let body = self.parse_block()?;
                Ok(Stmt::Fn {
                    name,
                    params,
                    body,
                    span: tok.span,
                })
            }
            TokenKind::OnStart => {
                self.advance();
                let body = self.parse_block()?;
                Ok(Stmt::OnStart {
                    body,
                    span: tok.span,
                })
            }
            TokenKind::OnUpdate => {
                self.advance();
                let dt_param = if matches!(self.peek().kind, TokenKind::LParen) {
                    self.advance();
                    let (p, _) = self.expect_ident("dt parameter name")?;
                    self.expect(TokenKind::RParen, "')'")?;
                    p
                } else {
                    "dt".to_string()
                };
                let body = self.parse_block()?;
                Ok(Stmt::OnUpdate {
                    dt_param,
                    body,
                    span: tok.span,
                })
            }
            TokenKind::If => {
                self.advance();
                let cond = self.parse_expr()?;
                let body = self.parse_block()?;
                let mut branches = vec![(cond, body)];
                let mut else_body = None;
                while matches!(self.peek().kind, TokenKind::Else) {
                    self.advance();
                    if matches!(self.peek().kind, TokenKind::If) {
                        self.advance();
                        let c = self.parse_expr()?;
                        let b = self.parse_block()?;
                        branches.push((c, b));
                    } else {
                        else_body = Some(self.parse_block()?);
                        break;
                    }
                }
                Ok(Stmt::If {
                    branches,
                    else_body,
                    span: tok.span,
                })
            }
            TokenKind::For => {
                self.advance();
                let (var, _) = self.expect_ident("loop variable")?;
                self.expect(TokenKind::In, "'in'")?;
                let start = self.parse_expr()?;
                if matches!(self.peek().kind, TokenKind::DotDot | TokenKind::DotDotEq) {
                    let inclusive = matches!(self.peek().kind, TokenKind::DotDotEq);
                    self.advance();
                    let end = self.parse_expr()?;
                    let body = self.parse_block()?;
                    Ok(Stmt::ForRange {
                        var,
                        start,
                        end,
                        inclusive,
                        body,
                        span: tok.span,
                    })
                } else {
                    let body = self.parse_block()?;
                    Ok(Stmt::ForEach {
                        var,
                        iterable: start,
                        body,
                        span: tok.span,
                    })
                }
            }
            TokenKind::Return => {
                self.advance();
                let value = if matches!(
                    self.peek().kind,
                    TokenKind::Newline | TokenKind::RBrace | TokenKind::Eof | TokenKind::Dedent
                ) {
                    None
                } else {
                    Some(self.parse_expr()?)
                };
                Ok(Stmt::Return {
                    value,
                    span: tok.span,
                })
            }
            TokenKind::Ident(name) if matches!(self.peek_at(1).kind, TokenKind::Eq) => {
                self.advance();
                self.advance();
                let value = self.parse_expr()?;
                Ok(Stmt::Assign {
                    name,
                    value,
                    span: tok.span,
                })
            }
            _ => {
                let expr = self.parse_expr()?;
                Ok(Stmt::Expr {
                    expr,
                    span: tok.span,
                })
            }
        }
    }

    fn parse_expr(&mut self) -> Result<Expr, String> {
        let mut expr = self.parse_or()?;

        // Inline pipes: `expr -> func(...)` or `expr |> func(...)`
        while matches!(self.peek().kind, TokenKind::Pipe) {
            let span = self.advance().span;
            let (callee, _) = self.expect_ident("pipeline function name")?;
            let (pos_args, named_args) = self.parse_call_args()?;
            expr = Expr::Pipe {
                input: Box::new(expr),
                callee,
                pos_args,
                named_args,
                span,
            };
        }

        // Indented Python-style pipeline block:
        // create kotak = cube(2):
        //     move(0, 1, 0)
        //     color("#F5CD30")
        if matches!(self.peek().kind, TokenKind::Colon) {
            let span = self.advance().span;
            if matches!(self.peek().kind, TokenKind::Newline) {
                self.skip_trivia();
            }
            if matches!(self.peek().kind, TokenKind::Indent) {
                self.advance();
                let mut steps = 0usize;
                loop {
                    self.skip_trivia();
                    if matches!(self.peek().kind, TokenKind::Dedent | TokenKind::Eof) {
                        break;
                    }
                    let (callee, cspan) = self.expect_ident("indented pipeline step")?;
                    let (pos_args, named_args) = self.parse_call_args()?;
                    expr = Expr::Pipe {
                        input: Box::new(expr),
                        callee,
                        pos_args,
                        named_args,
                        span: cspan,
                    };
                    steps += 1;
                    self.skip_trivia();
                }
                if matches!(self.peek().kind, TokenKind::Dedent) {
                    self.advance();
                }
                if steps == 0 {
                    return Err(format!("Line {}: Empty indented pipeline block", span.line));
                }
            } else {
                return Err(format!(
                    "Line {}: Expected indented pipeline step after ':'",
                    span.line
                ));
            }
        }

        Ok(expr)
    }

    fn parse_or(&mut self) -> Result<Expr, String> {
        let mut lhs = self.parse_and()?;
        while matches!(self.peek().kind, TokenKind::OrOr) {
            let span = self.advance().span;
            let rhs = self.parse_and()?;
            lhs = Expr::Binary {
                op: BinOp::Or,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
                span,
            };
        }
        Ok(lhs)
    }

    fn parse_and(&mut self) -> Result<Expr, String> {
        let mut lhs = self.parse_eq()?;
        while matches!(self.peek().kind, TokenKind::AndAnd) {
            let span = self.advance().span;
            let rhs = self.parse_eq()?;
            lhs = Expr::Binary {
                op: BinOp::And,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
                span,
            };
        }
        Ok(lhs)
    }

    fn parse_eq(&mut self) -> Result<Expr, String> {
        let mut lhs = self.parse_cmp()?;
        loop {
            let op = match self.peek().kind {
                TokenKind::EqEq => BinOp::Eq,
                TokenKind::BangEq => BinOp::Ne,
                _ => break,
            };
            let span = self.advance().span;
            let rhs = self.parse_cmp()?;
            lhs = Expr::Binary {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
                span,
            };
        }
        Ok(lhs)
    }

    fn parse_cmp(&mut self) -> Result<Expr, String> {
        let mut lhs = self.parse_add()?;
        loop {
            let op = match self.peek().kind {
                TokenKind::Lt => BinOp::Lt,
                TokenKind::LtEq => BinOp::Le,
                TokenKind::Gt => BinOp::Gt,
                TokenKind::GtEq => BinOp::Ge,
                _ => break,
            };
            let span = self.advance().span;
            let rhs = self.parse_add()?;
            lhs = Expr::Binary {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
                span,
            };
        }
        Ok(lhs)
    }

    fn parse_add(&mut self) -> Result<Expr, String> {
        let mut lhs = self.parse_mul()?;
        loop {
            let op = match self.peek().kind {
                TokenKind::Plus => BinOp::Add,
                TokenKind::Minus => BinOp::Sub,
                _ => break,
            };
            let span = self.advance().span;
            let rhs = self.parse_mul()?;
            lhs = Expr::Binary {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
                span,
            };
        }
        Ok(lhs)
    }

    fn parse_mul(&mut self) -> Result<Expr, String> {
        let mut lhs = self.parse_unary()?;
        loop {
            let op = match self.peek().kind {
                TokenKind::Star => BinOp::Mul,
                TokenKind::Slash => BinOp::Div,
                TokenKind::Percent => BinOp::Mod,
                _ => break,
            };
            let span = self.advance().span;
            let rhs = self.parse_unary()?;
            lhs = Expr::Binary {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
                span,
            };
        }
        Ok(lhs)
    }

    fn parse_unary(&mut self) -> Result<Expr, String> {
        match self.peek().kind {
            TokenKind::Minus => {
                let span = self.advance().span;
                let expr = self.parse_unary()?;
                Ok(Expr::Unary {
                    op: UnaryOp::Neg,
                    expr: Box::new(expr),
                    span,
                })
            }
            TokenKind::Bang => {
                let span = self.advance().span;
                let expr = self.parse_unary()?;
                Ok(Expr::Unary {
                    op: UnaryOp::Not,
                    expr: Box::new(expr),
                    span,
                })
            }
            _ => self.parse_postfix(),
        }
    }

    fn parse_postfix(&mut self) -> Result<Expr, String> {
        let mut expr = self.parse_primary()?;
        while matches!(self.peek().kind, TokenKind::LBracket) {
            let span = self.advance().span;
            let index = self.parse_expr()?;
            self.expect(TokenKind::RBracket, "']'")?;
            expr = Expr::Index {
                target: Box::new(expr),
                index: Box::new(index),
                span,
            };
        }
        Ok(expr)
    }

    fn parse_primary(&mut self) -> Result<Expr, String> {
        let tok = self.peek().clone();
        match tok.kind {
            TokenKind::Int(v) => {
                self.advance();
                Ok(Expr::Int(v))
            }
            TokenKind::Float(v) => {
                self.advance();
                Ok(Expr::Float(v))
            }
            TokenKind::Str(s) => {
                self.advance();
                Ok(Expr::Str(s))
            }
            TokenKind::True => {
                self.advance();
                Ok(Expr::Bool(true))
            }
            TokenKind::False => {
                self.advance();
                Ok(Expr::Bool(false))
            }
            TokenKind::Null => {
                self.advance();
                Ok(Expr::Null)
            }
            TokenKind::Import => {
                let (source, from_format, target, span) = self.parse_import_spec()?;
                Ok(Expr::Import {
                    source,
                    from_format,
                    target,
                    span,
                })
            }
            TokenKind::Ident(name) => {
                self.advance();
                if matches!(self.peek().kind, TokenKind::LParen) {
                    let (pos_args, named_args) = self.parse_call_args()?;
                    Ok(Expr::Call {
                        callee: name,
                        pos_args,
                        named_args,
                        span: tok.span,
                    })
                } else {
                    Ok(Expr::Ident(name, tok.span))
                }
            }
            TokenKind::LParen => {
                self.advance();
                let inner = self.parse_expr()?;
                self.expect(TokenKind::RParen, "')'")?;
                Ok(inner)
            }
            TokenKind::LBracket => {
                self.advance();
                let mut items = Vec::new();
                while !matches!(self.peek().kind, TokenKind::RBracket | TokenKind::Eof) {
                    items.push(self.parse_expr()?);
                    if matches!(self.peek().kind, TokenKind::Comma) {
                        self.advance();
                    } else {
                        break;
                    }
                }
                self.expect(TokenKind::RBracket, "']'")?;
                Ok(Expr::List(items))
            }
            _ => Err(format!(
                "Line {}, Col {}: Unexpected token in expression: {:?}",
                tok.span.line, tok.span.col, tok.kind
            )),
        }
    }

    fn parse_call_args(&mut self) -> Result<CallArgs, String> {
        self.expect(TokenKind::LParen, "'('")?;
        let mut pos_args = Vec::new();
        let mut named_args = Vec::new();
        while !matches!(self.peek().kind, TokenKind::RParen | TokenKind::Eof) {
            if let TokenKind::Ident(key) = self.peek().kind.clone() {
                if matches!(self.peek_at(1).kind, TokenKind::Colon | TokenKind::Eq) {
                    self.advance();
                    self.advance();
                    let val = self.parse_expr()?;
                    named_args.push((key, val));
                } else {
                    if !named_args.is_empty() {
                        return Err("Positional argument cannot follow named argument".to_string());
                    }
                    pos_args.push(self.parse_expr()?);
                }
            } else {
                if !named_args.is_empty() {
                    return Err("Positional argument cannot follow named argument".to_string());
                }
                pos_args.push(self.parse_expr()?);
            }
            if matches!(self.peek().kind, TokenKind::Comma) {
                self.advance();
            } else {
                break;
            }
        }
        self.expect(TokenKind::RParen, "')'")?;
        Ok((pos_args, named_args))
    }
}

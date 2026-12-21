//! Indentation-aware lexer for Node Script (`.ns`) supporting `:` pipelines, `->`/`|>`, and `//`/`#`/`/* */` comments.

use crate::token::{Span, Token, TokenKind};

pub fn tokenize(source: &str) -> Result<Vec<Token>, String> {
    let chars: Vec<char> = source.chars().collect();
    let n = chars.len();
    let mut tokens: Vec<Token> = Vec::new();
    let mut indent_stack: Vec<usize> = vec![0];
    let mut i = 0usize;
    let mut line = 1usize;
    let mut col = 1usize;
    let mut at_line_start = true;
    let mut paren_depth = 0usize;
    let mut bracket_depth = 0usize;

    while i < n {
        if at_line_start && paren_depth == 0 && bracket_depth == 0 {
            let mut spaces = 0usize;
            let mut j = i;
            let mut c = col;
            while j < n {
                match chars[j] {
                    ' ' => {
                        spaces += 1;
                        j += 1;
                        c += 1;
                    }
                    '\t' => {
                        spaces += 4;
                        j += 1;
                        c += 1;
                    }
                    '\r' => {
                        j += 1;
                    }
                    _ => break,
                }
            }
            if j >= n || chars[j] == '\n' {
                i = j;
                if i < n && chars[i] == '\n' {
                    i += 1;
                    line += 1;
                    col = 1;
                }
                continue;
            }
            // Skip blank comment-only lines without changing indentation stack
            if chars[j] == '#'
                || (chars[j] == '/' && j + 1 < n && (chars[j + 1] == '/' || chars[j + 1] == '*'))
            {
                i = j;
                col = c;
                at_line_start = false;
                if chars[j] == '#' || chars[j + 1] == '/' {
                    while i < n && chars[i] != '\n' {
                        i += 1;
                    }
                    if i < n {
                        i += 1;
                        line += 1;
                        col = 1;
                        at_line_start = true;
                    }
                    continue;
                }
            } else {
                let top = *indent_stack.last().unwrap();
                if spaces > top {
                    indent_stack.push(spaces);
                    tokens.push(Token {
                        kind: TokenKind::Indent,
                        span: Span { line, col: 1 },
                    });
                } else {
                    while spaces < *indent_stack.last().unwrap() {
                        indent_stack.pop();
                        tokens.push(Token {
                            kind: TokenKind::Dedent,
                            span: Span { line, col: 1 },
                        });
                    }
                }
                i = j;
                col = c;
                at_line_start = false;
            }
        }

        if i >= n {
            break;
        }
        let ch = chars[i];
        let span = Span { line, col };

        match ch {
            ' ' | '\t' | '\r' => {
                i += 1;
                col += 1;
            }
            '\n' => {
                i += 1;
                line += 1;
                col = 1;
                if paren_depth == 0 && bracket_depth == 0 {
                    if !matches!(
                        tokens.last().map(|t| &t.kind),
                        None | Some(TokenKind::Newline | TokenKind::Indent | TokenKind::Dedent)
                    ) {
                        tokens.push(Token {
                            kind: TokenKind::Newline,
                            span,
                        });
                    }
                    at_line_start = true;
                }
            }
            '#' => {
                while i < n && chars[i] != '\n' {
                    i += 1;
                    col += 1;
                }
            }
            '/' if i + 1 < n && chars[i + 1] == '/' => {
                while i < n && chars[i] != '\n' {
                    i += 1;
                    col += 1;
                }
            }
            '/' if i + 1 < n && chars[i + 1] == '*' => {
                i += 2;
                col += 2;
                let mut depth = 1usize;
                while i < n && depth > 0 {
                    if chars[i] == '/' && i + 1 < n && chars[i + 1] == '*' {
                        depth += 1;
                        i += 2;
                        col += 2;
                    } else if chars[i] == '*' && i + 1 < n && chars[i + 1] == '/' {
                        depth -= 1;
                        i += 2;
                        col += 2;
                    } else if chars[i] == '\n' {
                        i += 1;
                        line += 1;
                        col = 1;
                    } else {
                        i += 1;
                        col += 1;
                    }
                }
                if depth > 0 {
                    return Err(format!("Line {}: Unterminated block comment", span.line));
                }
            }
            '"' => {
                i += 1;
                col += 1;
                let mut s = String::new();
                let mut closed = false;
                while i < n {
                    let c = chars[i];
                    if c == '\\' && i + 1 < n {
                        let next = chars[i + 1];
                        match next {
                            'n' => s.push('\n'),
                            't' => s.push('\t'),
                            'r' => s.push('\r'),
                            '"' => s.push('"'),
                            '\\' => s.push('\\'),
                            other => s.push(other),
                        }
                        i += 2;
                        col += 2;
                    } else if c == '"' {
                        i += 1;
                        col += 1;
                        closed = true;
                        break;
                    } else {
                        if c == '\n' {
                            line += 1;
                            col = 1;
                        } else {
                            col += 1;
                        }
                        s.push(c);
                        i += 1;
                    }
                }
                if !closed {
                    return Err(format!("Line {}: Unterminated string literal", span.line));
                }
                tokens.push(Token {
                    kind: TokenKind::Str(s),
                    span,
                });
            }
            '(' => {
                paren_depth += 1;
                i += 1;
                col += 1;
                tokens.push(Token { kind: TokenKind::LParen, span });
            }
            ')' => {
                paren_depth = paren_depth.saturating_sub(1);
                i += 1;
                col += 1;
                tokens.push(Token { kind: TokenKind::RParen, span });
            }
            '{' => {
                i += 1;
                col += 1;
                tokens.push(Token { kind: TokenKind::LBrace, span });
            }
            '}' => {
                i += 1;
                col += 1;
                tokens.push(Token { kind: TokenKind::RBrace, span });
            }
            '[' => {
                bracket_depth += 1;
                i += 1;
                col += 1;
                tokens.push(Token { kind: TokenKind::LBracket, span });
            }
            ']' => {
                bracket_depth = bracket_depth.saturating_sub(1);
                i += 1;
                col += 1;
                tokens.push(Token { kind: TokenKind::RBracket, span });
            }
            ',' => {
                i += 1;
                col += 1;
                tokens.push(Token { kind: TokenKind::Comma, span });
            }
            ':' => {
                i += 1;
                col += 1;
                tokens.push(Token { kind: TokenKind::Colon, span });
            }
            '.' => {
                if i + 2 < n && chars[i + 1] == '.' && chars[i + 2] == '=' {
                    i += 3;
                    col += 3;
                    tokens.push(Token { kind: TokenKind::DotDotEq, span });
                } else if i + 1 < n && chars[i + 1] == '.' {
                    i += 2;
                    col += 2;
                    tokens.push(Token { kind: TokenKind::DotDot, span });
                } else {
                    i += 1;
                    col += 1;
                    tokens.push(Token { kind: TokenKind::Dot, span });
                }
            }
            '-' if i + 1 < n && chars[i + 1] == '>' => {
                i += 2;
                col += 2;
                tokens.push(Token { kind: TokenKind::Pipe, span });
            }
            '|' if i + 1 < n && chars[i + 1] == '>' => {
                i += 2;
                col += 2;
                tokens.push(Token { kind: TokenKind::Pipe, span });
            }
            '|' if i + 1 < n && chars[i + 1] == '|' => {
                i += 2;
                col += 2;
                tokens.push(Token { kind: TokenKind::OrOr, span });
            }
            '&' if i + 1 < n && chars[i + 1] == '&' => {
                i += 2;
                col += 2;
                tokens.push(Token { kind: TokenKind::AndAnd, span });
            }
            '=' => {
                if i + 1 < n && chars[i + 1] == '=' {
                    i += 2;
                    col += 2;
                    tokens.push(Token { kind: TokenKind::EqEq, span });
                } else {
                    i += 1;
                    col += 1;
                    tokens.push(Token { kind: TokenKind::Eq, span });
                }
            }
            '!' => {
                if i + 1 < n && chars[i + 1] == '=' {
                    i += 2;
                    col += 2;
                    tokens.push(Token { kind: TokenKind::BangEq, span });
                } else {
                    i += 1;
                    col += 1;
                    tokens.push(Token { kind: TokenKind::Bang, span });
                }
            }
            '<' => {
                if i + 1 < n && chars[i + 1] == '=' {
                    i += 2;
                    col += 2;
                    tokens.push(Token { kind: TokenKind::LtEq, span });
                } else {
                    i += 1;
                    col += 1;
                    tokens.push(Token { kind: TokenKind::Lt, span });
                }
            }
            '>' => {
                if i + 1 < n && chars[i + 1] == '=' {
                    i += 2;
                    col += 2;
                    tokens.push(Token { kind: TokenKind::GtEq, span });
                } else {
                    i += 1;
                    col += 1;
                    tokens.push(Token { kind: TokenKind::Gt, span });
                }
            }
            '+' => {
                i += 1;
                col += 1;
                tokens.push(Token { kind: TokenKind::Plus, span });
            }
            '-' => {
                i += 1;
                col += 1;
                tokens.push(Token { kind: TokenKind::Minus, span });
            }
            '*' => {
                i += 1;
                col += 1;
                tokens.push(Token { kind: TokenKind::Star, span });
            }
            '/' => {
                i += 1;
                col += 1;
                tokens.push(Token { kind: TokenKind::Slash, span });
            }
            '%' => {
                i += 1;
                col += 1;
                tokens.push(Token { kind: TokenKind::Percent, span });
            }
            c if c.is_ascii_digit() => {
                let start = i;
                let mut is_float = false;
                while i < n && chars[i].is_ascii_digit() {
                    i += 1;
                    col += 1;
                }
                if i < n && chars[i] == '.' && !(i + 1 < n && chars[i + 1] == '.') {
                    is_float = true;
                    i += 1;
                    col += 1;
                    while i < n && chars[i].is_ascii_digit() {
                        i += 1;
                        col += 1;
                    }
                }
                let raw: String = chars[start..i].iter().collect();
                if is_float {
                    let val: f64 = raw
                        .parse()
                        .map_err(|_| format!("Line {}: Invalid float '{}'", span.line, raw))?;
                    tokens.push(Token { kind: TokenKind::Float(val), span });
                } else {
                    let val: i64 = raw
                        .parse()
                        .map_err(|_| format!("Line {}: Invalid int '{}'", span.line, raw))?;
                    tokens.push(Token { kind: TokenKind::Int(val), span });
                }
            }
            c if c.is_ascii_alphabetic() || c == '_' => {
                let start = i;
                while i < n && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                    i += 1;
                    col += 1;
                }
                let word: String = chars[start..i].iter().collect();
                let kind = match word.as_str() {
                    "create" => TokenKind::Create,
                    "let" => TokenKind::Let,
                    "fn" => TokenKind::Fn,
                    "return" => TokenKind::Return,
                    "if" => TokenKind::If,
                    "else" => TokenKind::Else,
                    "for" => TokenKind::For,
                    "in" => TokenKind::In,
                    "true" => TokenKind::True,
                    "false" => TokenKind::False,
                    "null" => TokenKind::Null,
                    "import" => TokenKind::Import,
                    "from" => TokenKind::From,
                    "to" => TokenKind::To,
                    "on_start" => TokenKind::OnStart,
                    "on_update" => TokenKind::OnUpdate,
                    _ => TokenKind::Ident(word),
                };
                tokens.push(Token { kind, span });
            }
            other => {
                return Err(format!(
                    "Line {}, Col {}: Unexpected character '{}'",
                    span.line, span.col, other
                ));
            }
        }
    }

    while indent_stack.len() > 1 {
        indent_stack.pop();
        tokens.push(Token {
            kind: TokenKind::Dedent,
            span: Span { line, col },
        });
    }
    tokens.push(Token {
        kind: TokenKind::Eof,
        span: Span { line, col },
    });
    Ok(tokens)
}

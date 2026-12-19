use polars::prelude::*;

use crate::error::CoreError;
use crate::schema::DatasetMeta;

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Number(f64),
    Ident(String),
    Plus,
    Minus,
    Star,
    Slash,
    LParen,
    RParen,
    Comma,
    Eof,
}

fn tokenize(input: &str) -> Result<Vec<Token>, CoreError> {
    let mut tokens = Vec::new();
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        let ch = chars[i];
        if ch.is_whitespace() {
            i += 1;
            continue;
        }
        match ch {
            '+' => {
                tokens.push(Token::Plus);
                i += 1;
            }
            '-' => {
                tokens.push(Token::Minus);
                i += 1;
            }
            '*' => {
                tokens.push(Token::Star);
                i += 1;
            }
            '/' => {
                tokens.push(Token::Slash);
                i += 1;
            }
            '(' => {
                tokens.push(Token::LParen);
                i += 1;
            }
            ')' => {
                tokens.push(Token::RParen);
                i += 1;
            }
            ',' => {
                tokens.push(Token::Comma);
                i += 1;
            }
            '[' => {
                i += 1;
                let start = i;
                while i < chars.len() && chars[i] != ']' {
                    i += 1;
                }
                if i >= chars.len() {
                    return Err(CoreError::validation("Kurung siku '[' tidak ditutup."));
                }
                let name: String = chars[start..i].iter().collect();
                i += 1;
                tokens.push(Token::Ident(name));
            }
            '0'..='9' | '.' => {
                let start = i;
                while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                    i += 1;
                }
                let s: String = chars[start..i].iter().collect();
                let n = s
                    .parse::<f64>()
                    .map_err(|_| CoreError::validation(format!("Angka tidak valid: '{s}'")))?;
                tokens.push(Token::Number(n));
            }
            c if c.is_alphabetic() || c == '_' => {
                let start = i;
                while i < chars.len()
                    && (chars[i].is_alphanumeric() || chars[i] == '_' || chars[i] == '.')
                {
                    i += 1;
                }
                let ident: String = chars[start..i].iter().collect();
                tokens.push(Token::Ident(ident));
            }
            other => {
                return Err(CoreError::validation(format!(
                    "Karakter tidak dikenali dalam ekspresi: '{other}'"
                )));
            }
        }
    }

    tokens.push(Token::Eof);
    Ok(tokens)
}

struct Parser<'a> {
    tokens: Vec<Token>,
    pos: usize,
    meta: &'a DatasetMeta,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> &Token {
        self.tokens.get(self.pos).unwrap_or(&Token::Eof)
    }

    fn bump(&mut self) -> Token {
        let tok = self.peek().clone();
        if self.pos < self.tokens.len() {
            self.pos += 1;
        }
        tok
    }

    fn parse_expr(&mut self) -> Result<Expr, CoreError> {
        let mut left = self.parse_term()?;
        loop {
            match self.peek() {
                Token::Plus => {
                    self.bump();
                    let right = self.parse_term()?;
                    left = left + right;
                }
                Token::Minus => {
                    self.bump();
                    let right = self.parse_term()?;
                    left = left - right;
                }
                _ => break,
            }
        }
        Ok(left)
    }

    fn parse_term(&mut self) -> Result<Expr, CoreError> {
        let mut left = self.parse_unary()?;
        loop {
            match self.peek() {
                Token::Star => {
                    self.bump();
                    let right = self.parse_unary()?;
                    left = left * right;
                }
                Token::Slash => {
                    self.bump();
                    let right = self.parse_unary()?;
                    left = left / right;
                }
                _ => break,
            }
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expr, CoreError> {
        if matches!(self.peek(), Token::Minus) {
            self.bump();
            let inner = self.parse_unary()?;
            return Ok(lit(0.0) - inner);
        }
        if matches!(self.peek(), Token::Plus) {
            self.bump();
            return self.parse_unary();
        }
        self.parse_primary()
    }

    fn parse_primary(&mut self) -> Result<Expr, CoreError> {
        match self.bump() {
            Token::Number(n) => Ok(lit(n)),
            Token::LParen => {
                let inner = self.parse_expr()?;
                if !matches!(self.bump(), Token::RParen) {
                    return Err(CoreError::validation("Kurung '(' tidak ditutup dengan ')'."));
                }
                Ok(inner)
            }
            Token::Ident(name) => {
                if matches!(self.peek(), Token::LParen) {
                    self.bump();
                    let mut args = Vec::new();
                    if !matches!(self.peek(), Token::RParen) {
                        loop {
                            args.push(self.parse_expr()?);
                            if matches!(self.peek(), Token::Comma) {
                                self.bump();
                            } else {
                                break;
                            }
                        }
                    }
                    if !matches!(self.bump(), Token::RParen) {
                        return Err(CoreError::validation(format!(
                            "Kurung tutup ')' hilang pada fungsi '{name}'."
                        )));
                    }
                    self.build_func(&name, args)
                } else {
                    if !self.meta.fields.iter().any(|f| f.name == name) {
                        return Err(CoreError::validation(format!(
                            "Kolom '{name}' tidak ditemukan pada dataset '{}'.",
                            self.meta.name
                        )));
                    }
                    Ok(col(&name))
                }
            }
            other => Err(CoreError::validation(format!(
                "Token tidak terduga: {other:?}"
            ))),
        }
    }

    fn build_func(&self, name: &str, mut args: Vec<Expr>) -> Result<Expr, CoreError> {
        match name.to_lowercase().as_str() {
            "abs" => {
                if args.len() != 1 {
                    return Err(CoreError::validation("abs(x) membutuhkan 1 argumen."));
                }
                Ok(args.remove(0).abs())
            }
            "round" => {
                if args.len() == 1 {
                    Ok(args.remove(0).round(0))
                } else if args.len() == 2 {
                    let expr = args.remove(0);
                    Ok(expr.round(2))
                } else {
                    Err(CoreError::validation("round(x) membutuhkan 1 atau 2 argumen."))
                }
            }
            "lower" => {
                if args.len() != 1 {
                    return Err(CoreError::validation("lower(s) membutuhkan 1 argumen."));
                }
                Ok(args.remove(0).str().to_lowercase())
            }
            "upper" => {
                if args.len() != 1 {
                    return Err(CoreError::validation("upper(s) membutuhkan 1 argumen."));
                }
                Ok(args.remove(0).str().to_uppercase())
            }
            "coalesce" => {
                if args.len() < 2 {
                    return Err(CoreError::validation("coalesce(a, b, ...) membutuhkan minimal 2 argumen."));
                }
                Ok(coalesce(&args))
            }
            other => Err(CoreError::validation(format!(
                "Fungsi '{other}' tidak didukung. Gunakan: abs, round, lower, upper, coalesce."
            ))),
        }
    }
}

/// Parse & compile a safe arithmetic/string calculated field expression into a Polars `Expr`.
pub fn compile_calc_expr(
    expression: &str,
    alias: &str,
    meta: &DatasetMeta,
) -> Result<Expr, CoreError> {
    let trimmed = expression.trim();
    if trimmed.is_empty() {
        return Err(CoreError::validation("Ekspresi tidak boleh kosong."));
    }
    let name = alias.trim();
    if name.is_empty() {
        return Err(CoreError::validation("Nama calculated field tidak boleh kosong."));
    }
    let tokens = tokenize(trimmed)?;
    let mut parser = Parser {
        tokens,
        pos: 0,
        meta,
    };
    let expr = parser.parse_expr()?;
    if !matches!(parser.peek(), Token::Eof) {
        return Err(CoreError::validation("Ada sintaks ekstra di akhir ekspresi."));
    }
    Ok(expr.alias(name))
}

/// Validate a calculated field expression against dataset schema.
pub fn validate_calc_field(
    name: &str,
    expression: &str,
    meta: &DatasetMeta,
) -> Result<(), CoreError> {
    let _ = compile_calc_expr(expression, name, meta)?;
    Ok(())
}

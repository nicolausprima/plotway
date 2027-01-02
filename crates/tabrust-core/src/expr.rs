use polars::prelude::*;

use crate::error::CoreError;
use crate::schema::DatasetMeta;

const MAX_EXPR_CHARS: usize = 4096;
const MAX_EXPR_TOKENS: usize = 512;
const MAX_EXPR_DEPTH: usize = 64;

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
                    return Err(CoreError::validation("Unclosed '[' bracket."));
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
                    .map_err(|_| CoreError::validation(format!("Invalid number: '{s}'")))?;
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
                    "Unrecognized character in expression: '{other}'"
                )));
            }
        }
        if tokens.len() > MAX_EXPR_TOKENS {
            return Err(CoreError::validation(format!(
                "Expression exceeds maximum token limit ({MAX_EXPR_TOKENS})."
            )));
        }
    }

    tokens.push(Token::Eof);
    Ok(tokens)
}

struct Parser<'a> {
    tokens: Vec<Token>,
    pos: usize,
    depth: usize,
    meta: &'a DatasetMeta,
}

impl<'a> Parser<'a> {
    fn enter_depth(&mut self) -> Result<(), CoreError> {
        self.depth += 1;
        if self.depth > MAX_EXPR_DEPTH {
            return Err(CoreError::validation(format!(
                "Expression nesting exceeds maximum depth ({MAX_EXPR_DEPTH})."
            )));
        }
        Ok(())
    }

    fn exit_depth(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }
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
            self.enter_depth()?;
            let res = self.parse_unary();
            self.exit_depth();
            return Ok(lit(0.0) - res?);
        }
        if matches!(self.peek(), Token::Plus) {
            self.bump();
            self.enter_depth()?;
            let res = self.parse_unary();
            self.exit_depth();
            return res;
        }
        self.parse_primary()
    }

    fn parse_primary(&mut self) -> Result<Expr, CoreError> {
        match self.bump() {
            Token::Number(n) => Ok(lit(n)),
            Token::LParen => {
                self.enter_depth()?;
                let inner = self.parse_expr();
                self.exit_depth();
                let inner = inner?;
                if !matches!(self.bump(), Token::RParen) {
                    return Err(CoreError::validation("Unclosed '(' parenthesis."));
                }
                Ok(inner)
            }
            Token::Ident(name) => {
                if matches!(self.peek(), Token::LParen) {
                    self.bump();
                    let mut args = Vec::new();
                    let mut arg_spans = Vec::new();
                    if !matches!(self.peek(), Token::RParen) {
                        loop {
                            let start = self.pos;
                            self.enter_depth()?;
                            let arg = self.parse_expr();
                            self.exit_depth();
                            args.push(arg?);
                            let end = self.pos;
                            arg_spans.push((start, end));
                            if matches!(self.peek(), Token::Comma) {
                                self.bump();
                            } else {
                                break;
                            }
                        }
                    }
                    if !matches!(self.bump(), Token::RParen) {
                        return Err(CoreError::validation(format!(
                            "Missing closing ')' for function '{name}'."
                        )));
                    }
                    self.build_func(&name, args, &arg_spans)
                } else {
                    if !self.meta.fields.iter().any(|f| f.name == name) {
                        return Err(CoreError::validation(format!(
                            "Column '{name}' not found in dataset '{}'.",
                            self.meta.name
                        )));
                    }
                    Ok(col(&name))
                }
            }
            other => Err(CoreError::validation(format!(
                "Unexpected token: {other:?}"
            ))),
        }
    }

    fn build_func(
        &self,
        name: &str,
        mut args: Vec<Expr>,
        arg_spans: &[(usize, usize)],
    ) -> Result<Expr, CoreError> {
        match name.to_lowercase().as_str() {
            "abs" => {
                if args.len() != 1 {
                    return Err(CoreError::validation("abs(x) requires 1 argument."));
                }
                Ok(args.remove(0).abs())
            }
            "round" => {
                if args.len() == 1 {
                    Ok(args.remove(0).round(0))
                } else if args.len() == 2 {
                    let (start, end) = arg_spans[1];
                    let decimals = match self.tokens.get(start..end) {
                        Some([Token::Number(n)])
                            if n.is_finite()
                                && n.fract() == 0.0
                                && *n >= 0.0
                                && *n <= 15.0 =>
                        {
                            *n as u32
                        }
                        _ => {
                            return Err(CoreError::validation(
                                "round(x, n) requires n to be a non-negative integer literal between 0 and 15.",
                            ));
                        }
                    };
                    let expr = args.remove(0);
                    Ok(expr.round(decimals))
                } else {
                    Err(CoreError::validation("round(x) requires 1 or 2 arguments."))
                }
            }
            "lower" => {
                if args.len() != 1 {
                    return Err(CoreError::validation("lower(s) requires 1 argument."));
                }
                Ok(args.remove(0).str().to_lowercase())
            }
            "upper" => {
                if args.len() != 1 {
                    return Err(CoreError::validation("upper(s) requires 1 argument."));
                }
                Ok(args.remove(0).str().to_uppercase())
            }
            "coalesce" => {
                if args.len() < 2 {
                    return Err(CoreError::validation("coalesce(a, b, ...) requires at least 2 arguments."));
                }
                Ok(coalesce(&args))
            }
            other => Err(CoreError::validation(format!(
                "Unsupported function '{other}'. Use: abs, round, lower, upper, coalesce."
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
        return Err(CoreError::validation("Expression cannot be empty."));
    }
    if trimmed.chars().count() > MAX_EXPR_CHARS {
        return Err(CoreError::validation(format!(
            "Expression exceeds maximum length ({MAX_EXPR_CHARS} characters)."
        )));
    }
    let name = alias.trim();
    if name.is_empty() {
        return Err(CoreError::validation("Calculated field name cannot be empty."));
    }
    let tokens = tokenize(trimmed)?;
    let mut parser = Parser {
        tokens,
        pos: 0,
        depth: 0,
        meta,
    };
    let expr = parser.parse_expr()?;
    if !matches!(parser.peek(), Token::Eof) {
        return Err(CoreError::validation("Unexpected extra syntax at the end of expression."));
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::{FieldRole, FieldSchema, LogicalType};

    fn test_meta() -> DatasetMeta {
        DatasetMeta {
            id: "d1".into(),
            name: "test".into(),
            path: "test.csv".into(),
            source_format: "csv".into(),
            row_count: 1,
            fields: vec![FieldSchema {
                name: "val".into(),
                logical_type: LogicalType::Float,
                role: FieldRole::Measure,
                nullable: false,
            }],
        }
    }

    fn eval_round(expr: &str) -> f64 {
        let meta = test_meta();
        let compiled = compile_calc_expr(expr, "out", &meta).expect("should compile");
        let df = DataFrame::new(vec![Column::new("val".into(), vec![1.23456_f64])])
            .expect("df");
        let out = df.lazy().select([compiled]).collect().expect("collect");
        out.column("out").expect("col").f64().expect("f64").get(0).expect("val")
    }

    #[test]
    fn round_uses_explicit_decimal_places() {
        assert!((eval_round("round(val)") - 1.0).abs() < 1e-12);
        assert!((eval_round("round(val, 0)") - 1.0).abs() < 1e-12);
        assert!((eval_round("round(val, 1)") - 1.2).abs() < 1e-12);
        assert!((eval_round("round(val, 3)") - 1.235).abs() < 1e-12);
        assert!((eval_round("round(val, 15)") - 1.23456).abs() < 1e-12);
    }

    #[test]
    fn round_rejects_invalid_second_arg() {
        let meta = test_meta();
        for bad in [
            "round(val, -1)",
            "round(val, 16)",
            "round(val, 2.5)",
            "round(val, 1 + 1)",
            "round(val, val)",
        ] {
            let err = compile_calc_expr(bad, "out", &meta)
                .expect_err(&format!("{bad} should fail"));
            let msg = err.to_string();
            assert!(
                msg.contains("between 0 and 15"),
                "unexpected message for {bad}: {msg}"
            );
        }
    }

    #[test]
    fn expr_enforces_length_token_and_depth_limits() {
        let meta = test_meta();
        let long_expr = format!("val{}", " + 1".repeat(1100));
        assert!(compile_calc_expr(&long_expr, "out", &meta).is_err());

        let many_tokens = format!("1{}", "+1".repeat(300));
        assert!(compile_calc_expr(&many_tokens, "out", &meta).is_err());

        let deep_parens = format!("{}val{}", "(".repeat(80), ")".repeat(80));
        let err = compile_calc_expr(&deep_parens, "out", &meta).expect_err("deep nesting should fail");
        assert!(err.to_string().contains("maximum depth"));
    }
}

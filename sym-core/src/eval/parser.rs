//! Full Maxima statement & expression parser for `sym-core::eval`.
//!
//! Reference: `References/maxima-5.50.0/src/nparse.lisp` (operator precedence,
//! quoting, `if/then/elseif/else`, `for/thru/step/in/while/do`, `block`,
//! `lambda`, `:=`, `:`, lists `[...]`, sets `{...}`, strings `"..."`).

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::One;

use crate::eval::env::{BinOp, Stmt, UnOp};
use crate::eval::value::{BoolOp, RelOp};
use crate::expr::Expr;
use crate::parser::ParseError;

/// Parse a top-level Maxima statement (allowing `expr, flag, k: v` `ev` modifiers).
pub fn parse_stmt(input: &str) -> Result<Stmt, ParseError> {
    parse_stmt_with_ibase(input, 10)
}

/// Parse a top-level Maxima statement with an explicit input radix (`ibase`).
pub fn parse_stmt_with_ibase(input: &str, ibase: u32) -> Result<Stmt, ParseError> {
    if crate::cancel::is_cancelled() {
        return Err(ParseError::Syntax {
            message: "evaluation cancelled".into(),
            remaining: String::new(),
        });
    }
    let trimmed = input.trim().trim_end_matches([';', '$']).trim();
    if trimmed.is_empty() {
        return Err(ParseError::EmptyInput);
    }
    crate::parser::check_nesting_limit(trimmed, 256)?;
    let mut p = Parser::new(trimmed, ibase);
    let first = p.parse_expr()?;
    p.skip_ws();
    if p.starts_with(",") {
        let mut mods = Vec::new();
        while p.eat(",") {
            mods.push(p.parse_expr()?);
            p.skip_ws();
        }
        p.expect_eof()?;
        return Ok(Stmt::EvMod(Box::new(first), mods));
    }
    p.expect_eof()?;
    Ok(first)
}

struct Parser<'a> {
    src: &'a str,
    pos: usize,
    ibase: u32,
    depth: usize,
}

const MAX_PARSE_DEPTH: usize = 256;

impl<'a> Parser<'a> {
    fn new(src: &'a str, ibase: u32) -> Self {
        Self {
            src,
            pos: 0,
            ibase: ibase.clamp(2, 36),
            depth: 0,
        }
    }

    fn rest(&self) -> &'a str {
        &self.src[self.pos..]
    }

    fn skip_ws(&mut self) {
        let bytes = self.src.as_bytes();
        while self.pos < bytes.len() {
            let b = bytes[self.pos];
            if b.is_ascii_whitespace() {
                self.pos += 1;
            } else if self.rest().starts_with("/*") {
                self.pos += 2;
                let mut depth = 1usize;
                while self.pos < bytes.len() && depth > 0 {
                    if self.rest().starts_with("/*") {
                        depth += 1;
                        self.pos += 2;
                    } else if self.rest().starts_with("*/") {
                        depth -= 1;
                        self.pos += 2;
                    } else {
                        self.pos += 1;
                    }
                }
            } else {
                break;
            }
        }
    }

    fn starts_with(&self, s: &str) -> bool {
        self.rest().starts_with(s)
    }

    fn eat(&mut self, s: &str) -> bool {
        self.skip_ws();
        if self.rest().starts_with(s) {
            self.pos += s.len();
            true
        } else {
            false
        }
    }

    fn peek_keyword(&self, kw: &str) -> bool {
        let r = self.rest();
        if !r.starts_with(kw) {
            return false;
        }
        let after = r.as_bytes().get(kw.len()).copied();
        !matches!(after, Some(b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_'))
    }

    fn eat_keyword(&mut self, kw: &str) -> bool {
        self.skip_ws();
        if self.peek_keyword(kw) {
            self.pos += kw.len();
            true
        } else {
            false
        }
    }

    fn enter(&mut self) -> Result<(), ParseError> {
        self.depth += 1;
        if self.depth > MAX_PARSE_DEPTH {
            return Err(ParseError::RecursionLimitExceeded);
        }
        Ok(())
    }

    fn leave(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }

    fn expect_eof(&mut self) -> Result<(), ParseError> {
        self.skip_ws();
        if self.pos < self.src.len() {
            return Err(ParseError::Syntax {
                message: "Unexpected remaining input".to_string(),
                remaining: self.rest().to_string(),
            });
        }
        Ok(())
    }

    fn syntax_err(&self, msg: &str) -> ParseError {
        ParseError::Syntax {
            message: msg.to_string(),
            remaining: self.rest().to_string(),
        }
    }

    fn parse_expr(&mut self) -> Result<Stmt, ParseError> {
        self.enter()?;
        let res = self.parse_assign();
        self.leave();
        res
    }

    fn parse_assign(&mut self) -> Result<Stmt, ParseError> {
        self.skip_ws();
        // Control flow forms can appear at expression level
        if self.peek_keyword("if") {
            return self.parse_if();
        }
        if self.peek_keyword("for")
            || self.peek_keyword("thru")
            || self.peek_keyword("while")
            || self.peek_keyword("unless")
            || self.peek_keyword("do")
        {
            return self.parse_for();
        }

        let lhs = self.parse_or()?;
        self.skip_ws();
        if self.starts_with(":=") {
            self.pos += 2;
            let rhs = self.parse_expr()?;
            return Ok(match lhs {
                Stmt::Call(callee, args) => match *callee {
                    Stmt::Var(name) => {
                        let params = extract_param_names(&args)?;
                        Stmt::FuncDef(name, params, Box::new(rhs))
                    }
                    Stmt::Subscript(base, subs) => {
                        if let Stmt::Var(name) = *base {
                            let sub_names = subs.iter().map(Stmt::to_maxima_string).collect();
                            let params = extract_param_names(&args)?;
                            Stmt::ArrayFuncDef(name, sub_names, params, Box::new(rhs))
                        } else {
                            Stmt::Assign(
                                Box::new(Stmt::Call(Box::new(Stmt::Subscript(base, subs)), args)),
                                Box::new(rhs),
                            )
                        }
                    }
                    _ => {
                        return Err(self.syntax_err("Invalid function definition target"));
                    }
                },
                Stmt::Subscript(base, subs) => {
                    if let Stmt::Var(name) = *base {
                        let sub_names = subs.iter().map(Stmt::to_maxima_string).collect();
                        Stmt::ArrayDef(name, sub_names, Box::new(rhs))
                    } else {
                        return Err(self.syntax_err("Invalid array definition target"));
                    }
                }
                _ => return Err(self.syntax_err("Invalid := target")),
            });
        }
        if self.starts_with("::") && !self.starts_with("::=") {
            self.pos += 2;
            let rhs = self.parse_expr()?;
            return Ok(Stmt::Call(Box::new(Stmt::Var("::".into())), vec![lhs, rhs]));
        }
        if self.starts_with(":") && !self.starts_with("::") {
            self.pos += 1;
            let rhs = self.parse_expr()?;
            return Ok(Stmt::Assign(Box::new(lhs), Box::new(rhs)));
        }
        Ok(lhs)
    }

    fn parse_if(&mut self) -> Result<Stmt, ParseError> {
        self.eat_keyword("if");
        let mut branches = Vec::new();
        let cond = self.parse_expr()?;
        if !self.eat_keyword("then") {
            return Err(self.syntax_err("Expected 'then'"));
        }
        let body = self.parse_expr()?;
        branches.push((cond, body));

        while self.eat_keyword("elseif") {
            let c = self.parse_expr()?;
            if !self.eat_keyword("then") {
                return Err(self.syntax_err("Expected 'then' after 'elseif'"));
            }
            let b = self.parse_expr()?;
            branches.push((c, b));
        }

        let else_br = if self.eat_keyword("else") {
            Some(Box::new(self.parse_expr()?))
        } else {
            None
        };
        Ok(Stmt::If(branches, else_br))
    }

    fn parse_for(&mut self) -> Result<Stmt, ParseError> {
        self.skip_ws();
        let mut var: Option<String> = None;
        let mut start: Option<Box<Stmt>> = None;
        let mut step: Option<Box<Stmt>> = None;
        let mut next: Option<Box<Stmt>> = None;
        let mut thru: Option<Box<Stmt>> = None;
        let mut while_cond: Option<Box<Stmt>> = None;
        let mut unless_cond: Option<Box<Stmt>> = None;
        let mut in_coll: Option<Box<Stmt>> = None;

        if self.eat_keyword("for") {
            self.skip_ws();
            if let Some(id) = self.take_ident() {
                var = Some(id.to_string());
            } else {
                return Err(self.syntax_err("Expected loop variable after 'for'"));
            }
            self.skip_ws();
            if self.eat_keyword("in") {
                in_coll = Some(Box::new(self.parse_or()?));
            } else if self.eat(":") || self.eat_keyword("from") {
                start = Some(Box::new(self.parse_or()?));
            }
        }

        loop {
            self.skip_ws();
            if self.eat_keyword("step") {
                step = Some(Box::new(self.parse_or()?));
            } else if self.eat_keyword("next") {
                next = Some(Box::new(self.parse_or()?));
            } else if self.eat_keyword("thru") {
                thru = Some(Box::new(self.parse_or()?));
            } else if self.eat_keyword("while") {
                while_cond = Some(Box::new(self.parse_or()?));
            } else if self.eat_keyword("unless") {
                unless_cond = Some(Box::new(self.parse_or()?));
            } else if self.eat_keyword("do") {
                let body = self.parse_expr()?;
                if let Some(coll) = in_coll {
                    return Ok(Stmt::ForIn {
                        var: var.unwrap_or_default(),
                        collection: coll,
                        while_cond,
                        unless_cond,
                        body: Box::new(body),
                    });
                }
                return Ok(Stmt::ForRange {
                    var,
                    start,
                    step,
                    next,
                    thru,
                    while_cond,
                    unless_cond,
                    body: Box::new(body),
                });
            } else {
                return Err(self.syntax_err("Expected 'do' in loop expression"));
            }
        }
    }

    fn parse_or(&mut self) -> Result<Stmt, ParseError> {
        let mut items = vec![self.parse_and()?];
        while self.eat_keyword("or") {
            items.push(self.parse_and()?);
        }
        if items.len() == 1 {
            items
                .pop()
                .ok_or_else(|| self.syntax_err("Expected operand"))
        } else {
            Ok(Stmt::BoolOp(BoolOp::Or, items))
        }
    }

    fn parse_and(&mut self) -> Result<Stmt, ParseError> {
        let mut items = vec![self.parse_not()?];
        while self.eat_keyword("and") {
            items.push(self.parse_not()?);
        }
        if items.len() == 1 {
            items
                .pop()
                .ok_or_else(|| self.syntax_err("Expected operand"))
        } else {
            Ok(Stmt::BoolOp(BoolOp::And, items))
        }
    }

    fn parse_not(&mut self) -> Result<Stmt, ParseError> {
        self.skip_ws();
        if self.eat_keyword("not") {
            let inner = self.parse_not()?;
            return Ok(Stmt::BoolOp(BoolOp::Not, vec![inner]));
        }
        self.parse_rel()
    }

    fn parse_rel(&mut self) -> Result<Stmt, ParseError> {
        let left = self.parse_add()?;
        self.skip_ws();
        let op = if self.starts_with("<=") {
            self.pos += 2;
            Some(RelOp::Le)
        } else if self.starts_with(">=") {
            self.pos += 2;
            Some(RelOp::Ge)
        } else if self.starts_with("<") {
            self.pos += 1;
            Some(RelOp::Lt)
        } else if self.starts_with(">") {
            self.pos += 1;
            Some(RelOp::Gt)
        } else if self.starts_with("#") {
            self.pos += 1;
            Some(RelOp::Ne)
        } else if self.starts_with("=") && !self.starts_with("==") {
            self.pos += 1;
            Some(RelOp::Eq)
        } else {
            None
        };
        if let Some(op) = op {
            let right = self.parse_add()?;
            Ok(Stmt::Rel(op, Box::new(left), Box::new(right)))
        } else {
            Ok(left)
        }
    }

    fn parse_add(&mut self) -> Result<Stmt, ParseError> {
        let mut left = self.parse_mul()?;
        loop {
            self.skip_ws();
            if self.starts_with("+") {
                self.pos += 1;
                let right = self.parse_mul()?;
                left = Stmt::Binary(BinOp::Add, Box::new(left), Box::new(right));
            } else if self.starts_with("-") {
                self.pos += 1;
                let right = self.parse_mul()?;
                left = Stmt::Binary(BinOp::Sub, Box::new(left), Box::new(right));
            } else {
                break;
            }
        }
        Ok(left)
    }

    fn parse_mul(&mut self) -> Result<Stmt, ParseError> {
        let mut left = self.parse_dot()?;
        loop {
            self.skip_ws();
            if self.starts_with("*") && !self.starts_with("**") {
                self.pos += 1;
                let right = self.parse_dot()?;
                left = Stmt::Binary(BinOp::Mul, Box::new(left), Box::new(right));
            } else if self.starts_with("/") && !self.starts_with("/*") {
                self.pos += 1;
                let right = self.parse_dot()?;
                left = Stmt::Binary(BinOp::Div, Box::new(left), Box::new(right));
            } else {
                break;
            }
        }
        Ok(left)
    }

    fn parse_dot(&mut self) -> Result<Stmt, ParseError> {
        let mut left = self.parse_unary()?;
        loop {
            self.skip_ws();
            if self.starts_with(".")
                && !self
                    .rest()
                    .as_bytes()
                    .get(1)
                    .is_some_and(u8::is_ascii_digit)
            {
                self.pos += 1;
                let right = self.parse_unary()?;
                left = Stmt::Binary(BinOp::Dot, Box::new(left), Box::new(right));
            } else {
                break;
            }
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Stmt, ParseError> {
        self.skip_ws();
        if self.starts_with("-") {
            self.pos += 1;
            let inner = self.parse_unary()?;
            Ok(Stmt::Unary(UnOp::Neg, Box::new(inner)))
        } else if self.starts_with("+") {
            self.pos += 1;
            let inner = self.parse_unary()?;
            Ok(Stmt::Unary(UnOp::Pos, Box::new(inner)))
        } else {
            self.parse_power()
        }
    }

    fn parse_power(&mut self) -> Result<Stmt, ParseError> {
        let left = self.parse_postfix()?;
        self.skip_ws();
        if self.starts_with("^^") {
            self.pos += 2;
            let right = self.parse_unary()?;
            Ok(Stmt::Binary(BinOp::NCExpt, Box::new(left), Box::new(right)))
        } else if self.starts_with("**") {
            self.pos += 2;
            let right = self.parse_unary()?;
            Ok(Stmt::Binary(BinOp::Pow, Box::new(left), Box::new(right)))
        } else if self.starts_with("^") {
            self.pos += 1;
            let right = self.parse_unary()?;
            Ok(Stmt::Binary(BinOp::Pow, Box::new(left), Box::new(right)))
        } else {
            Ok(left)
        }
    }

    fn parse_postfix(&mut self) -> Result<Stmt, ParseError> {
        let mut node = self.parse_primary()?;
        loop {
            self.skip_ws();
            if self.starts_with("!!") {
                self.pos += 2;
                node = Stmt::Factorial(Box::new(node), true);
            } else if self.starts_with("!") {
                self.pos += 1;
                node = Stmt::Factorial(Box::new(node), false);
            } else if self.starts_with("[") {
                self.pos += 1;
                let subs = self.parse_delimited_list("]")?;
                node = Stmt::Subscript(Box::new(node), subs);
            } else if self.starts_with("(") {
                self.pos += 1;
                let args = self.parse_delimited_list(")")?;
                node = Stmt::Call(Box::new(node), args);
            } else {
                break;
            }
        }
        Ok(node)
    }

    fn parse_delimited_list(&mut self, close: &str) -> Result<Vec<Stmt>, ParseError> {
        let mut items = Vec::new();
        self.skip_ws();
        if self.eat(close) {
            return Ok(items);
        }
        loop {
            items.push(self.parse_expr()?);
            self.skip_ws();
            if self.eat(",") {
                continue;
            }
            if self.eat(close) {
                return Ok(items);
            }
            return Err(self.syntax_err(&format!("Expected ',' or '{close}'")));
        }
    }

    fn parse_primary(&mut self) -> Result<Stmt, ParseError> {
        self.skip_ws();

        // Double-quote evaluation operator ''expr
        if self.starts_with("''") {
            self.pos += 2;
            let inner = self.parse_postfix()?;
            return Ok(Stmt::EvalQuote(Box::new(inner)));
        }

        // Single-quote noun/suppression operator 'expr
        if self.starts_with("'") {
            self.pos += 1;
            let inner = self.parse_postfix()?;
            return Ok(Stmt::Quote(Box::new(inner)));
        }

        // String literal (or operator-as-function `"and"()`, `"+"(a, b)`)
        if self.starts_with("\"") {
            let s = self.take_string()?;
            self.skip_ws();
            if self.starts_with("(") {
                // Treat `"and"(...)` as Call(Var("and"), args)
                return Ok(Stmt::Var(s));
            }
            return Ok(Stmt::Str(s));
        }

        // List literal [...]
        if self.starts_with("[") {
            self.pos += 1;
            let items = self.parse_delimited_list("]")?;
            return Ok(Stmt::List(items));
        }

        // Set literal {...}
        if self.starts_with("{") {
            self.pos += 1;
            let items = self.parse_delimited_list("}")?;
            return Ok(Stmt::Set(items));
        }

        // Parenthesized expression or compound (s1, s2, ...)
        if self.starts_with("(") {
            self.pos += 1;
            let mut items = Vec::new();
            self.skip_ws();
            if self.eat(")") {
                return Ok(Stmt::Compound(items));
            }
            loop {
                items.push(self.parse_expr()?);
                self.skip_ws();
                if self.eat(",") {
                    continue;
                }
                if self.eat(")") {
                    break;
                }
                return Err(self.syntax_err("Expected ',' or ')'"));
            }
            if items.len() == 1 {
                return items
                    .pop()
                    .ok_or_else(|| self.syntax_err("Expected expression"));
            }
            return Ok(Stmt::Compound(items));
        }

        // Control flow nested inside primary
        if self.peek_keyword("if") {
            return self.parse_if();
        }
        if self.peek_keyword("for")
            || self.peek_keyword("thru")
            || self.peek_keyword("while")
            || self.peek_keyword("unless")
            || self.peek_keyword("do")
        {
            return self.parse_for();
        }

        // Lisp symbol `?foo`
        if self.starts_with("?") {
            self.pos += 1;
            let name = self.take_ident().unwrap_or("");
            return Ok(Stmt::LispVar(format!("?{name}")));
        }

        // Maxima % constants & previous results (%, %%, %pi, %e, %i, %rnum, ...)
        if self.starts_with("%") {
            self.pos += 1;
            if self.starts_with("%") {
                self.pos += 1;
                return Ok(Stmt::Var("%%".to_string()));
            }
            if let Some(name) = self.take_ident() {
                return match name {
                    "pi" => Ok(Stmt::Number(Expr::pi())),
                    "e" => Ok(Stmt::Number(Expr::e())),
                    #[cfg(feature = "complex")]
                    "i" => Ok(Stmt::Number(Expr::i())),
                    other => Ok(Stmt::Var(format!("%{other}"))),
                };
            }
            return Ok(Stmt::Var("%".to_string()));
        }

        // Number literals (supports `ibase`, trailing dot `2.` for base-10 integer,
        // decimals `1.5`, scientific `1e-3`, bfloat `1.5b0`).
        if let Some(num_stmt) = self.try_take_number() {
            return Ok(num_stmt);
        }

        // Backslash-escaped symbol `\10432`
        if self.starts_with("\\") {
            self.pos += 1;
            let start = self.pos;
            while self.pos < self.src.len() {
                let b = self.src.as_bytes()[self.pos];
                if b.is_ascii_alphanumeric() || b == b'_' || b == b'%' {
                    self.pos += 1;
                } else {
                    break;
                }
            }
            return Ok(Stmt::Var(self.src[start..self.pos].to_string()));
        }

        // Identifiers, keywords (`block`, `lambda`, `return`, `true`, `false`)
        if let Some(id) = self.take_ident() {
            let name = id.to_string();
            match name.as_str() {
                "true" => return Ok(Stmt::Bool(true)),
                "false" => return Ok(Stmt::Bool(false)),
                "block" => {
                    self.skip_ws();
                    if self.eat("(") {
                        return self.parse_block_body();
                    }
                }
                "lambda" => {
                    self.skip_ws();
                    if self.eat("(") {
                        return self.parse_lambda_body();
                    }
                }
                "return" => {
                    self.skip_ws();
                    if self.eat("(") {
                        self.skip_ws();
                        if self.eat(")") {
                            return Ok(Stmt::Return(Box::new(Stmt::Bool(false))));
                        }
                        let val = self.parse_expr()?;
                        if !self.eat(")") {
                            return Err(self.syntax_err("Expected ')' after return value"));
                        }
                        return Ok(Stmt::Return(Box::new(val)));
                    }
                }
                _ => {}
            }
            return Ok(Stmt::Var(name));
        }

        Err(self.syntax_err("Unexpected token"))
    }

    fn parse_block_body(&mut self) -> Result<Stmt, ParseError> {
        let mut binds = Vec::new();
        self.skip_ws();
        if self.eat("[") {
            let raw_binds = self.parse_delimited_list("]")?;
            for b in raw_binds {
                match b {
                    Stmt::Var(v) => binds.push((v, None)),
                    Stmt::Assign(lhs, rhs) => {
                        if let Stmt::Var(v) = *lhs {
                            binds.push((v, Some(*rhs)));
                        } else {
                            binds.push((lhs.to_maxima_string(), Some(*rhs)));
                        }
                    }
                    other => binds.push((other.to_maxima_string(), None)),
                }
            }
            self.skip_ws();
            let _ = self.eat(",");
        }
        let body = self.parse_delimited_list(")")?;
        Ok(Stmt::Block(binds, body))
    }

    fn parse_lambda_body(&mut self) -> Result<Stmt, ParseError> {
        self.skip_ws();
        if !self.eat("[") {
            return Err(self.syntax_err("Expected '[' for lambda parameter list"));
        }
        let raw_params = self.parse_delimited_list("]")?;
        let params = extract_param_names(&raw_params)?;
        if !self.eat(",") {
            return Err(self.syntax_err("Expected ',' after lambda parameter list"));
        }
        let body_items = self.parse_delimited_list(")")?;
        let body = if body_items.len() == 1 {
            body_items
                .into_iter()
                .next()
                .ok_or_else(|| self.syntax_err("Expected lambda body"))?
        } else {
            Stmt::Compound(body_items)
        };
        Ok(Stmt::Lambda(params, Box::new(body)))
    }

    fn take_string(&mut self) -> Result<String, ParseError> {
        self.pos += 1; // skip opening '"'
        let mut out = String::new();
        let bytes = self.src.as_bytes();
        while self.pos < bytes.len() {
            if crate::cancel::is_cancelled() {
                return Err(self.syntax_err("evaluation cancelled"));
            }
            let Some(ch) = self.rest().chars().next() else {
                break;
            };
            self.pos += ch.len_utf8();
            if ch == '\\' && self.pos < bytes.len() {
                let Some(next) = self.rest().chars().next() else {
                    break;
                };
                self.pos += next.len_utf8();
                match next {
                    'n' => out.push('\n'),
                    't' => out.push('\t'),
                    'r' => out.push('\r'),
                    other => out.push(other),
                }
            } else if ch == '\r' && self.rest().starts_with('\n') {
                // Normalize CRLF in multi-line Maxima string literals to LF (CLHS read-char).
                continue;
            } else if ch == '"' {
                return Ok(out);
            } else {
                out.push(ch);
            }
        }
        Err(self.syntax_err("Unterminated string literal"))
    }

    fn take_ident(&mut self) -> Option<&'a str> {
        let bytes = self.src.as_bytes();
        if self.pos >= bytes.len() {
            return None;
        }
        let first = bytes[self.pos];
        if !first.is_ascii_alphabetic() && first != b'_' {
            return None;
        }
        let start = self.pos;
        self.pos += 1;
        while self.pos < bytes.len() {
            let b = bytes[self.pos];
            if b.is_ascii_alphanumeric() || b == b'_' || b == b'%' {
                self.pos += 1;
            } else {
                break;
            }
        }
        Some(&self.src[start..self.pos])
    }

    fn try_take_number(&mut self) -> Option<Stmt> {
        let bytes = self.src.as_bytes();
        if self.pos >= bytes.len() || !bytes[self.pos].is_ascii_digit() {
            return None;
        }
        let start = self.pos;
        let mut n = self.pos;
        while n < bytes.len() && bytes[n].is_ascii_digit() {
            n += 1;
        }
        // Check trailing dot: `2.` in Maxima means base-10 integer 2!
        let mut has_dot = false;
        let mut has_frac = false;
        if n < bytes.len() && bytes[n] == b'.' {
            if n + 1 < bytes.len() && bytes[n + 1].is_ascii_digit() {
                has_dot = true;
                has_frac = true;
                n += 2;
                while n < bytes.len() && bytes[n].is_ascii_digit() {
                    n += 1;
                }
            } else {
                // Trailing dot `2.` -> base-10 integer
                has_dot = true;
                n += 1;
            }
        }
        // Exponent `e`/`E`/`b`/`B`/`d`/`D`/`f`/`F`/`s`/`S` (Maxima float exponents)
        let mut has_exp = false;
        let mut is_bfloat = false;
        if n < bytes.len()
            && matches!(
                bytes[n],
                b'e' | b'E' | b'b' | b'B' | b'd' | b'D' | b'f' | b'F' | b's' | b'S'
            )
        {
            is_bfloat = matches!(bytes[n], b'b' | b'B');
            let mut ep = n + 1;
            if ep < bytes.len() && matches!(bytes[ep], b'+' | b'-') {
                ep += 1;
            }
            if ep < bytes.len() && bytes[ep].is_ascii_digit() {
                has_exp = true;
                n = ep + 1;
                while n < bytes.len() && bytes[n].is_ascii_digit() {
                    n += 1;
                }
            }
        }
        let raw = &self.src[start..n];
        self.pos = n;

        if has_exp && is_bfloat {
            return Some(Stmt::BfloatLit(raw.to_string()));
        }

        // If `ibase != 10` and it's a plain integer without trailing dot or exponent:
        if !has_dot && !has_frac && !has_exp && self.ibase != 10 {
            if let Some(val) = BigInt::parse_bytes(raw.as_bytes(), self.ibase) {
                return Some(Stmt::Number(Expr::Const(BigRational::from_integer(val))));
            }
            // In Maxima with ibase=2, invalid digits become a symbol!
            return Some(Stmt::Var(raw.to_string()));
        }

        if has_dot && !has_frac && !has_exp {
            let digits = raw.trim_end_matches('.');
            if let Ok(val) = digits.parse::<BigInt>() {
                return Some(Stmt::Number(Expr::Const(BigRational::from_integer(val))));
            }
        }

        let normalized = raw.replace(['b', 'B', 'd', 'D', 'f', 'F', 's', 'S'], "e");
        if let Some(r) = crate::parser::parse_exact_rational(&normalized) {
            return Some(Stmt::Number(Expr::Const(r)));
        }
        if let Ok(i) = raw.parse::<i64>() {
            return Some(Stmt::Number(Expr::Const(BigRational::new(
                BigInt::from(i),
                BigInt::one(),
            ))));
        }
        Some(Stmt::Var(raw.to_string()))
    }
}

fn extract_param_names(items: &[Stmt]) -> Result<Vec<String>, ParseError> {
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        match item {
            Stmt::Var(s) => out.push(s.clone()),
            // Variadic rest parameter `[p]` (e.g. `f([p]) := ...`)
            Stmt::List(inner) if inner.len() == 1 => {
                if let Stmt::Var(s) = &inner[0] {
                    out.push(format!("[{s}]"));
                } else {
                    return Err(ParseError::Syntax {
                        message: "Expected parameter identifier".to_string(),
                        remaining: item.to_maxima_string(),
                    });
                }
            }
            _ => {
                return Err(ParseError::Syntax {
                    message: "Expected parameter identifier".to_string(),
                    remaining: item.to_maxima_string(),
                });
            }
        }
    }
    Ok(out)
}

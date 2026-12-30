//! Runtime value representation for the pure-Rust Maxima evaluator.
//!
//! Reference: `References/maxima-5.50.0/src/mlisp.lisp`, `src/nset.lisp` (`$orderlessp`).

use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::fmt;
use std::hash::{Hash, Hasher};

use crate::expr::Expr;
use crate::rational::Rat;

/// Relational / equality operators.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum RelOp {
    Eq,    // =
    Ne,    // #
    Lt,    // <
    Le,    // <=
    Gt,    // >
    Ge,    // >=
    Equal, // equal(a, b)
    NotEq, // notequal(a, b)
}

impl RelOp {
    pub fn as_str(self) -> &'static str {
        match self {
            RelOp::Eq => "=",
            RelOp::Ne => "#",
            RelOp::Lt => "<",
            RelOp::Le => "<=",
            RelOp::Gt => ">",
            RelOp::Ge => ">=",
            RelOp::Equal => "equal",
            RelOp::NotEq => "notequal",
        }
    }
}

/// Core runtime value for the Maxima language evaluator.
#[derive(Debug, Clone)]
pub enum Value {
    /// Symbolic mathematical expression (constants, symbols in math context, ops).
    Expr(Expr),
    /// Maxima list `[e1, e2, ...]`.
    List(Vec<Value>),
    /// Maxima finite set `{e1, e2, ...}` (canonically ordered, deduplicated).
    Set(BTreeSet<Value>),
    /// Maxima matrix `matrix([r1...], [r2...])`.
    Matrix(Vec<Vec<Value>>),
    /// Equation `lhs = rhs`.
    Eq(Box<Value>, Box<Value>),
    /// Relational expression `lhs <op> rhs` (unevaluated comparison).
    Rel(RelOp, Box<Value>, Box<Value>),
    /// Boolean value (`true` / `false`).
    Bool(bool),
    /// String literal `"..."`.
    Str(String),
    /// Unevaluated symbol / noun / quoted identifier.
    Symbol(String),
    /// Anonymous function `lambda([p1, p2], body)`.
    Lambda(Vec<String>, Box<crate::eval::env::Stmt>),
    /// Subscripted lambda or function reference, e.g. `f[1]` or `f[q]`.
    SubscriptedFn(String, Vec<Value>),
    /// Quoted / unevaluated AST form (`'expr`).
    Quoted(Box<crate::eval::env::Stmt>),
    /// General symbolic call `op(arg1, arg2, ...)` when op isn't an `Expr` builtin.
    Call(String, Vec<Value>),
    /// Boolean symbolic expression (`and`, `or`, `not`).
    BoolExpr(BoolOp, Vec<Value>),
    /// Structure / record value (`defstruct`).
    Struct(String, Vec<(String, Value)>),
    /// Truncated Taylor/Laurent/Puiseux expansion preserving `taylorinfo` metadata (boxed to keep `Value` compact).
    Taylor(Box<Expr>, Box<Vec<Value>>),
    /// Maxima `done` sentinel.
    Done,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum BoolOp {
    And,
    Or,
    Not,
}

impl BoolOp {
    pub fn as_str(self) -> &'static str {
        match self {
            BoolOp::And => "and",
            BoolOp::Or => "or",
            BoolOp::Not => "not",
        }
    }
}

impl Value {
    pub fn int(n: i64) -> Self {
        Value::Expr(Expr::int(n))
    }

    pub fn symbol(s: impl Into<String>) -> Self {
        Value::Symbol(s.into())
    }

    pub fn is_false(&self) -> bool {
        matches!(self, Value::Bool(false))
    }

    pub fn is_true(&self) -> bool {
        matches!(self, Value::Bool(true))
    }

    pub fn as_expr(&self) -> Option<Expr> {
        match self {
            Value::Expr(e) => Some(e.clone()),
            Value::Taylor(e, _) => Some((**e).clone()),
            Value::Symbol(s) => match s.as_str() {
                "%pi" => Some(Expr::pi()),
                "%e" => Some(Expr::e()),
                #[cfg(feature = "complex")]
                "%i" => Some(Expr::i()),
                other => Some(Expr::var(other)),
            },
            Value::Bool(true) => Some(Expr::var("true")),
            Value::Bool(false) => Some(Expr::var("false")),
            Value::Eq(l, r) => Some(Expr::sub(l.as_expr()?, r.as_expr()?)),
            Value::Call(name, args) => {
                let expr_args: Option<Vec<Expr>> = args.iter().map(Value::as_expr).collect();
                let ea = expr_args?;
                match (name.as_str(), ea.as_slice()) {
                    ("+", [a, b]) => Some(Expr::add(a.clone(), b.clone())),
                    ("-", [a, b]) => Some(Expr::sub(a.clone(), b.clone())),
                    ("-", [a]) => Some(Expr::neg(a.clone())),
                    ("*", [a, b]) => Some(Expr::mul(a.clone(), b.clone())),
                    ("/", [a, b]) => Some(Expr::div(a.clone(), b.clone())),
                    ("^", [a, b]) => Some(Expr::pow(a.clone(), b.clone())),
                    _ => Some(Expr::Call(name.clone(), ea)),
                }
            }
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        use num_traits::ToPrimitive;
        match self {
            Value::Expr(Expr::Const(r)) if Rat::is_integer(r) => r.numer().to_i64(),
            Value::Expr(Expr::Neg(inner)) => match inner.as_ref() {
                Expr::Const(r) if Rat::is_integer(r) => r.numer().to_i64().map(|n| -n),
                _ => None,
            },
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Expr(e) => {
                let env = std::collections::HashMap::new();
                e.eval(&env)
            }
            _ => None,
        }
    }

    pub fn as_symbol_name(&self) -> Option<&str> {
        match self {
            Value::Symbol(s) => Some(s.as_str()),
            Value::Expr(Expr::Var(s)) => Some(s.as_str()),
            Value::Str(s) => Some(s.as_str()),
            Value::Bool(true) => Some("true"),
            Value::Bool(false) => Some("false"),
            _ => None,
        }
    }

    /// Normalize a `Value` for Maxima canonical set/equality comparison:
    /// `Expr::Var("x")` and `Symbol("x")` compare equal, `Expr::Var("true")` == `Bool(true)`, etc.
    pub fn canonical_tag(&self) -> u8 {
        match self {
            Value::Bool(_) => 0,
            Value::Expr(Expr::Const(_)) => 1,
            Value::Symbol(_)
            | Value::Expr(Expr::Var(_))
            | Value::Expr(Expr::Pi)
            | Value::Expr(Expr::E)
            | Value::Expr(Expr::I) => 2,
            Value::Str(_) => 3,
            Value::Expr(_) | Value::Taylor(_, _) => 4,
            Value::List(_) => 5,
            Value::Set(_) => 6,
            Value::Matrix(_) => 7,
            Value::Eq(_, _) => 8,
            Value::Rel(_, _, _) => 9,
            Value::BoolExpr(_, _) => 10,
            Value::Call(_, _) => 11,
            Value::SubscriptedFn(_, _) => 12,
            Value::Lambda(_, _) => 13,
            Value::Quoted(_) => 14,
            Value::Struct(_, _) => 15,
            Value::Done => 16,
        }
    }

    /// Canonical 1-D Maxima string representation (mirrors `string(expr)` in `suprv1.lisp`).
    pub fn to_maxima_string(&self) -> String {
        match self {
            Value::Expr(e) => expr_to_maxima_string(e),
            Value::Taylor(e, _) => expr_to_maxima_string(e),
            Value::List(items) => {
                let inner: Vec<String> = items.iter().map(Value::to_maxima_string).collect();
                format!("[{}]", inner.join(","))
            }
            Value::Set(items) => {
                let inner: Vec<String> = items.iter().map(Value::to_maxima_string).collect();
                format!("{{{}}}", inner.join(","))
            }
            Value::Matrix(rows) => {
                let inner: Vec<String> = rows
                    .iter()
                    .map(|row| {
                        let cols: Vec<String> = row.iter().map(Value::to_maxima_string).collect();
                        format!("[{}]", cols.join(","))
                    })
                    .collect();
                format!("matrix({})", inner.join(","))
            }
            Value::Eq(l, r) => format!("{} = {}", l.to_maxima_string(), r.to_maxima_string()),
            Value::Rel(op, l, r) => match op {
                RelOp::Equal | RelOp::NotEq => {
                    format!(
                        "{}({},{})",
                        op.as_str(),
                        l.to_maxima_string(),
                        r.to_maxima_string()
                    )
                }
                _ => format!(
                    "{} {} {}",
                    l.to_maxima_string(),
                    op.as_str(),
                    r.to_maxima_string()
                ),
            },
            Value::Bool(true) => "true".to_string(),
            Value::Bool(false) => "false".to_string(),
            Value::Str(s) => s.clone(),
            Value::Symbol(s) => s.clone(),
            Value::Lambda(params, body) => {
                format!("lambda([{}],{})", params.join(","), body.to_maxima_string())
            }
            Value::SubscriptedFn(name, subs) => {
                let inner: Vec<String> = subs.iter().map(Value::to_maxima_string).collect();
                format!("{name}[{}]", inner.join(","))
            }
            Value::Quoted(s) => s.to_maxima_string(),
            Value::Call(op, args) => match (op.as_str(), args.as_slice()) {
                ("+", [a, b]) => format!("({}+{})", a.to_maxima_string(), b.to_maxima_string()),
                ("-", [a]) => format!("-{}", a.to_maxima_string()),
                ("-", [a, b]) => format!("({}-{})", a.to_maxima_string(), b.to_maxima_string()),
                ("*", [a, b]) => format!("({}*{})", a.to_maxima_string(), b.to_maxima_string()),
                ("/", [a, b]) => format!("({}/{})", a.to_maxima_string(), b.to_maxima_string()),
                ("^", [a, b]) => format!("({}^{})", a.to_maxima_string(), b.to_maxima_string()),
                (".", [a, b]) => format!("({}.{})", a.to_maxima_string(), b.to_maxima_string()),
                ("^^", [a, b]) => format!("({}^^{})", a.to_maxima_string(), b.to_maxima_string()),
                ("if", [c, t, e]) => format!(
                    "if {} then {} else {}",
                    c.to_maxima_string(),
                    t.to_maxima_string(),
                    e.to_maxima_string()
                ),
                _ => {
                    let inner: Vec<String> = args.iter().map(Value::to_maxima_string).collect();
                    format!("{op}({})", inner.join(","))
                }
            },
            Value::BoolExpr(BoolOp::Not, args) => {
                if let Some(a) = args.first() {
                    format!("not {}", a.to_maxima_string())
                } else {
                    "not".to_string()
                }
            }
            Value::BoolExpr(op, args) => {
                let sep = format!(" {} ", op.as_str());
                let inner: Vec<String> = args.iter().map(Value::to_maxima_string).collect();
                inner.join(&sep)
            }
            Value::Struct(name, fields) => {
                let inner: Vec<String> = fields
                    .iter()
                    .map(|(k, v)| format!("{k}={}", v.to_maxima_string()))
                    .collect();
                format!("{name}({})", inner.join(","))
            }
            Value::Done => "done".to_string(),
        }
    }

    /// Sort key implementing Maxima's `orderlessp` canonical total order.
    fn sort_key(&self) -> (u8, String) {
        let tag = self.canonical_tag();
        match self {
            Value::Bool(b) => (tag, if *b { "true" } else { "false" }.to_string()),
            Value::Expr(Expr::Const(r)) => {
                // Sort numbers numerically by using a formatted key prefix won't work well
                // for arbitrary rationals; handled specially in `cmp`.
                (tag, format!("{r}"))
            }
            Value::Symbol(s) | Value::Expr(Expr::Var(s)) => (tag, s.clone()),
            Value::Expr(Expr::Pi) => (tag, "%pi".to_string()),
            Value::Expr(Expr::E) => (tag, "%e".to_string()),
            Value::Expr(Expr::I) => (tag, "%i".to_string()),
            _ => (tag, self.to_maxima_string()),
        }
    }
}

/// Format an `Expr` in compact Maxima-compatible syntax.
pub fn expr_to_maxima_string(e: &Expr) -> String {
    match e {
        Expr::Var(s) => s.clone(),
        Expr::Const(r) => {
            if Rat::is_integer(r) {
                format!("{}", r.numer())
            } else {
                format!("{}/{}", r.numer(), r.denom())
            }
        }
        Expr::Pi => "%pi".to_string(),
        Expr::E => "%e".to_string(),
        Expr::I => "%i".to_string(),
        Expr::Neg(a) => format!("-{}", expr_to_maxima_string(a)),
        Expr::Add(a, b) => match b.as_ref() {
            Expr::Neg(inner) => format!(
                "({}-{})",
                expr_to_maxima_string(a),
                expr_to_maxima_string(inner)
            ),
            Expr::Const(r) if num_traits::Signed::is_negative(r) => format!(
                "({}-{})",
                expr_to_maxima_string(a),
                expr_to_maxima_string(&Expr::Const(-r.clone()))
            ),
            Expr::Mul(c, rest) if matches!(c.as_ref(), Expr::Const(r) if num_traits::Signed::is_negative(r)) => {
                if let Expr::Const(r) = c.as_ref() {
                    let pos = -r.clone();
                    if num_traits::One::is_one(&pos) {
                        format!(
                            "({}-{})",
                            expr_to_maxima_string(a),
                            expr_to_maxima_string(rest)
                        )
                    } else {
                        format!(
                            "({}-{}*{})",
                            expr_to_maxima_string(a),
                            expr_to_maxima_string(&Expr::Const(pos)),
                            expr_to_maxima_string(rest)
                        )
                    }
                } else {
                    format!(
                        "({}+{})",
                        expr_to_maxima_string(a),
                        expr_to_maxima_string(b)
                    )
                }
            }
            _ => format!(
                "({}+{})",
                expr_to_maxima_string(a),
                expr_to_maxima_string(b)
            ),
        },
        Expr::Sub(a, b) => format!(
            "({}-{})",
            expr_to_maxima_string(a),
            expr_to_maxima_string(b)
        ),
        Expr::Mul(a, b) => format!(
            "({}*{})",
            expr_to_maxima_string(a),
            expr_to_maxima_string(b)
        ),
        Expr::Div(a, b) => format!(
            "({}/{})",
            expr_to_maxima_string(a),
            expr_to_maxima_string(b)
        ),
        Expr::Pow(a, b) => format!(
            "({}^{})",
            expr_to_maxima_string(a),
            expr_to_maxima_string(b)
        ),
        Expr::Call(op, args) if op == "=" && args.len() == 2 => format!(
            "{} = {}",
            expr_to_maxima_string(&args[0]),
            expr_to_maxima_string(&args[1])
        ),
        Expr::Call(op, args) => {
            let inner: Vec<String> = args.iter().map(expr_to_maxima_string).collect();
            format!("{op}({})", inner.join(","))
        }
        #[cfg(feature = "specfn")]
        Expr::SpecialFn(kind, args) => {
            let inner: Vec<String> = args.iter().map(expr_to_maxima_string).collect();
            format!("{}({})", kind.as_str(), inner.join(","))
        }
        _ => format!("{e}"),
    }
}

impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Value {}

impl PartialOrd for Value {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Value {
    fn cmp(&self, other: &Self) -> Ordering {
        // Normalize constant Exprs vs Bool/Symbol tags
        match (self, other) {
            (Value::Bool(a), Value::Bool(b)) => return a.cmp(b),
            (Value::Bool(a), Value::Symbol(s)) | (Value::Bool(a), Value::Expr(Expr::Var(s)))
                if (*a && s == "true") || (!*a && s == "false") =>
            {
                return Ordering::Equal;
            }
            (Value::Symbol(s), Value::Bool(b)) | (Value::Expr(Expr::Var(s)), Value::Bool(b))
                if (*b && s == "true") || (!*b && s == "false") =>
            {
                return Ordering::Equal;
            }
            (Value::Expr(Expr::Const(a)), Value::Expr(Expr::Const(b))) => return a.cmp(b),
            (Value::List(a), Value::List(b)) => return a.cmp(b),
            (Value::Set(a), Value::Set(b)) => return a.cmp(b),
            (Value::Matrix(a), Value::Matrix(b)) => return a.cmp(b),
            (Value::Eq(a1, a2), Value::Eq(b1, b2)) => return a1.cmp(b1).then_with(|| a2.cmp(b2)),
            (Value::Rel(op1, a1, a2), Value::Rel(op2, b1, b2)) => {
                return op1
                    .cmp(op2)
                    .then_with(|| a1.cmp(b1))
                    .then_with(|| a2.cmp(b2));
            }
            (Value::BoolExpr(op1, a), Value::BoolExpr(op2, b)) => {
                return op1.cmp(op2).then_with(|| a.cmp(b));
            }
            (Value::Call(n1, a1), Value::Call(n2, a2)) => {
                return n1.cmp(n2).then_with(|| a1.cmp(a2));
            }
            (Value::SubscriptedFn(n1, a1), Value::SubscriptedFn(n2, a2)) => {
                return n1.cmp(n2).then_with(|| a1.cmp(a2));
            }
            (Value::Taylor(a, _), Value::Taylor(b, _)) => {
                return crate::simp::great::cmp_great(a, b);
            }
            (Value::Taylor(a, _), Value::Expr(b)) => return crate::simp::great::cmp_great(a, b),
            (Value::Expr(a), Value::Taylor(b, _)) => return crate::simp::great::cmp_great(a, b),
            (Value::Done, Value::Done) => return Ordering::Equal,
            (Value::Str(a), Value::Str(b)) => return a.cmp(b),
            _ => {}
        }

        // Cross-comparison of Expr::Var vs Symbol
        if let (Some(a), Some(b)) = (as_pure_symbol(self), as_pure_symbol(other)) {
            return a.cmp(b);
        }

        let ka = self.sort_key();
        let kb = other.sort_key();
        ka.0.cmp(&kb.0).then_with(|| ka.1.cmp(&kb.1))
    }
}

fn as_pure_symbol(v: &Value) -> Option<&str> {
    match v {
        Value::Symbol(s) => Some(s.as_str()),
        Value::Expr(Expr::Var(s)) => Some(s.as_str()),
        Value::Expr(Expr::Pi) => Some("%pi"),
        Value::Expr(Expr::E) => Some("%e"),
        Value::Expr(Expr::I) => Some("%i"),
        _ => None,
    }
}

impl Hash for Value {
    fn hash<H: Hasher>(&self, state: &mut H) {
        let (t, s) = self.sort_key();
        t.hash(state);
        s.hash(state);
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_maxima_string())
    }
}

/// Compare two runtime `Value`s using Maxima's canonical `great` ordering.
pub fn cmp_great_value(a: &Value, b: &Value) -> Ordering {
    if let (Some(ea), Some(eb)) = (a.as_expr(), b.as_expr()) {
        return crate::simp::great::cmp_great(&ea, &eb);
    }
    a.cmp(b)
}

/// Maxima `orderlessp(a, b)` comparison.
pub fn orderlessp(a: &Value, b: &Value) -> bool {
    cmp_great_value(a, b) == Ordering::Less
}

/// Maxima `ordergreatp(a, b)` comparison.
pub fn ordergreatp(a: &Value, b: &Value) -> bool {
    cmp_great_value(a, b) == Ordering::Greater
}

//! Pure-Rust Maxima language runtime & evaluator (`sym-core::eval`).
//!
//! Promotes the ad-hoc test evaluator into a first-class, feature-gated
//! library runtime supporting user-defined functions (`:=`), dynamic scoping
//! (`block`, `local`, `kill`, `reset`, `errcatch`), control flow
//! (`if/elseif/else`, `for/thru/step/in/while/do`), quoting (`'`, `''`),
//! boolean simplification, list/map/apply builtins, and `nset` finite sets.

pub mod builtins;
pub mod control;
pub mod display2d;
pub mod env;
pub mod nset;
pub mod parser;
pub mod value;

pub use control::{EvalError, EvalResult, eval_quoted, eval_stmt, simplify_bool_expr};
pub use env::{ArrayFuncDef, BinOp, Env, FuncDef, ScopeFrame, Stmt, UnOp};
pub use parser::{parse_stmt, parse_stmt_with_ibase};
pub use value::{BoolOp, RelOp, Value, ordergreatp, orderlessp};

/// Stateful Maxima evaluation session wrapping [`Env`].
#[derive(Debug, Clone, Default)]
pub struct Session {
    pub env: Env,
}

impl Session {
    /// Create a fresh Maxima session with default flags and contexts.
    pub fn new() -> Self {
        Self { env: Env::new() }
    }

    /// Parse and evaluate a Maxima statement string in this session.
    pub fn eval_str(&mut self, input: &str) -> EvalResult {
        let stmt = parse_stmt_with_ibase(input, self.env.ibase)
            .map_err(|e| EvalError::Parse(e.to_string()))?;
        let val = eval_stmt(&mut self.env, &stmt)?;
        self.env.last_result = Some(val.clone());
        Ok(val)
    }

    /// Parse a Maxima expression/statement string using the session's active `ibase`.
    pub fn parse(&self, input: &str) -> Result<Stmt, EvalError> {
        parse_stmt_with_ibase(input, self.env.ibase).map_err(|e| EvalError::Parse(e.to_string()))
    }

    /// Evaluate a parsed [`Stmt`] directly.
    pub fn eval(&mut self, stmt: &Stmt) -> EvalResult {
        let val = eval_stmt(&mut self.env, stmt)?;
        self.env.last_result = Some(val.clone());
        Ok(val)
    }

    /// Reset all session state (`kill(all)`).
    pub fn reset(&mut self) {
        self.env.kill_all();
    }
}

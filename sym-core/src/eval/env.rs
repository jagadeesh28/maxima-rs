//! Environment, AST (`Stmt`), scoping frames, and definitions for the Maxima evaluator.
//!
//! Implements Maxima's dynamic scoping (`block`, `local`, `kill`, `reset`) per
//! `References/maxima-5.50.0/src/mlisp.lisp` and `src/suprv1.lisp`.

use std::collections::{BTreeMap, HashMap};

use crate::assume::Assumptions;
use crate::eval::value::{BoolOp, RelOp, Value};
use crate::expr::Expr;

/// Statement / expression AST for the Maxima language runtime.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stmt {
    /// Numeric literal (exact rational via `Expr::Const`).
    Number(Expr),
    /// BigFloat literal (`1.0b0`, `5.0b-1`, etc.).
    BfloatLit(String),
    /// String literal.
    Str(String),
    /// Boolean literal (`true` / `false`).
    Bool(bool),
    /// Variable or symbol name.
    Var(String),
    /// List literal `[a, b, ...]`.
    List(Vec<Stmt>),
    /// Set literal `{a, b, ...}`.
    Set(Vec<Stmt>),
    /// Quote `'expr` (suppress evaluation, still simplify boolean/etc.).
    Quote(Box<Stmt>),
    /// Double-quote `''expr` (evaluate immediately).
    EvalQuote(Box<Stmt>),
    /// Assignment `name : expr` or `lhs[i] : expr`.
    Assign(Box<Stmt>, Box<Stmt>),
    /// Function definition `f(p1, p2) := body`.
    FuncDef(String, Vec<String>, Box<Stmt>),
    /// Array function definition `f[k1](p1) := body`.
    ArrayFuncDef(String, Vec<String>, Vec<String>, Box<Stmt>),
    /// Memoized array element definition `a[k] := body`.
    ArrayDef(String, Vec<String>, Box<Stmt>),
    /// Subscript reference `a[i, j]`.
    Subscript(Box<Stmt>, Vec<Stmt>),
    /// Anonymous lambda `lambda([p1, p2], body)`.
    Lambda(Vec<String>, Box<Stmt>),
    /// Binary arithmetic (`+`, `-`, `*`, `/`, `^`).
    Binary(BinOp, Box<Stmt>, Box<Stmt>),
    /// Unary arithmetic (`-`, `+`).
    Unary(UnOp, Box<Stmt>),
    /// Postfix factorial `!` or double factorial `!!`.
    Factorial(Box<Stmt>, bool),
    /// Relational comparison (`=`, `#`, `<`, `<=`, `>`, `>=`).
    Rel(RelOp, Box<Stmt>, Box<Stmt>),
    /// Boolean operator (`and`, `or`, `not`).
    BoolOp(BoolOp, Vec<Stmt>),
    /// Function call `callee(arg1, arg2, ...)`.
    Call(Box<Stmt>, Vec<Stmt>),
    /// Compound expression `(s1, s2, ..., sn)`.
    Compound(Vec<Stmt>),
    /// `block([x, y: 1], s1, s2, ...)`.
    Block(Vec<(String, Option<Stmt>)>, Vec<Stmt>),
    /// `if cond1 then e1 elseif cond2 then e2 else e3`.
    If(Vec<(Stmt, Stmt)>, Option<Box<Stmt>>),
    /// `for var: start thru end step s do body` (or `while`/`unless`).
    ForRange {
        var: Option<String>,
        start: Option<Box<Stmt>>,
        step: Option<Box<Stmt>>,
        next: Option<Box<Stmt>>,
        thru: Option<Box<Stmt>>,
        while_cond: Option<Box<Stmt>>,
        unless_cond: Option<Box<Stmt>>,
        body: Box<Stmt>,
    },
    /// `for var in collection do body`.
    ForIn {
        var: String,
        collection: Box<Stmt>,
        while_cond: Option<Box<Stmt>>,
        unless_cond: Option<Box<Stmt>>,
        body: Box<Stmt>,
    },
    /// `return(expr)`.
    Return(Box<Stmt>),
    /// `ev` modifier syntax: `expr, flag1, k: v`.
    EvMod(Box<Stmt>, Vec<Stmt>),
    /// Lisp symbol call like `?fmakunbound(f)` — recognized gracefully as Unsupported or no-op.
    LispVar(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Pow,
    Dot,    // non-commutative multiplication `.`
    NCExpt, // `^^`
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnOp {
    Neg,
    Pos,
}

impl Stmt {
    pub fn to_maxima_string(&self) -> String {
        match self {
            Stmt::Number(e) => crate::eval::value::expr_to_maxima_string(e),
            Stmt::BfloatLit(s) => s.clone(),
            Stmt::Str(s) => format!("\"{s}\""),
            Stmt::Bool(b) => if *b { "true" } else { "false" }.to_string(),
            Stmt::Var(s) | Stmt::LispVar(s) => s.clone(),
            Stmt::List(items) => {
                let inner: Vec<String> = items.iter().map(Stmt::to_maxima_string).collect();
                format!("[{}]", inner.join(","))
            }
            Stmt::Set(items) => {
                let inner: Vec<String> = items.iter().map(Stmt::to_maxima_string).collect();
                format!("{{{}}}", inner.join(","))
            }
            Stmt::Quote(s) => format!("'{}", s.to_maxima_string()),
            Stmt::EvalQuote(s) => format!("''{}", s.to_maxima_string()),
            Stmt::Assign(l, r) => format!("{}:{}", l.to_maxima_string(), r.to_maxima_string()),
            Stmt::FuncDef(name, params, body) => {
                format!("{name}({}):={}", params.join(","), body.to_maxima_string())
            }
            Stmt::ArrayFuncDef(name, subs, params, body) => {
                format!(
                    "{name}[{}]({}):={}",
                    subs.join(","),
                    params.join(","),
                    body.to_maxima_string()
                )
            }
            Stmt::ArrayDef(name, subs, body) => {
                format!("{name}[{}]:={}", subs.join(","), body.to_maxima_string())
            }
            Stmt::Subscript(base, subs) => {
                let inner: Vec<String> = subs.iter().map(Stmt::to_maxima_string).collect();
                format!("{}[{}]", base.to_maxima_string(), inner.join(","))
            }
            Stmt::Lambda(params, body) => {
                format!("lambda([{}],{})", params.join(","), body.to_maxima_string())
            }
            Stmt::Binary(op, l, r) => {
                let sym = match op {
                    BinOp::Add => "+",
                    BinOp::Sub => "-",
                    BinOp::Mul => "*",
                    BinOp::Div => "/",
                    BinOp::Pow => "^",
                    BinOp::Dot => ".",
                    BinOp::NCExpt => "^^",
                };
                format!("({}{sym}{})", l.to_maxima_string(), r.to_maxima_string())
            }
            Stmt::Unary(UnOp::Neg, a) => format!("-{}", a.to_maxima_string()),
            Stmt::Unary(UnOp::Pos, a) => a.to_maxima_string(),
            Stmt::Factorial(a, double) => {
                if *double {
                    format!("{}!!", a.to_maxima_string())
                } else {
                    format!("{}!", a.to_maxima_string())
                }
            }
            Stmt::Rel(op, l, r) => {
                format!(
                    "{} {} {}",
                    l.to_maxima_string(),
                    op.as_str(),
                    r.to_maxima_string()
                )
            }
            Stmt::BoolOp(BoolOp::Not, args) => {
                if let Some(a) = args.first() {
                    format!("not {}", a.to_maxima_string())
                } else {
                    "not".to_string()
                }
            }
            Stmt::BoolOp(op, args) => {
                let sep = format!(" {} ", op.as_str());
                let inner: Vec<String> = args.iter().map(Stmt::to_maxima_string).collect();
                inner.join(&sep)
            }
            Stmt::Call(callee, args) => {
                let inner: Vec<String> = args.iter().map(Stmt::to_maxima_string).collect();
                format!("{}({})", callee.to_maxima_string(), inner.join(","))
            }
            Stmt::Compound(stmts) => {
                let inner: Vec<String> = stmts.iter().map(Stmt::to_maxima_string).collect();
                format!("({})", inner.join(","))
            }
            Stmt::Block(binds, body) => {
                let bs: Vec<String> = binds
                    .iter()
                    .map(|(k, v)| match v {
                        Some(e) => format!("{k}:{}", e.to_maxima_string()),
                        None => k.clone(),
                    })
                    .collect();
                let stmts: Vec<String> = body.iter().map(Stmt::to_maxima_string).collect();
                format!("block([{}],{})", bs.join(","), stmts.join(","))
            }
            Stmt::If(branches, else_br) => {
                let mut out = String::new();
                for (idx, (c, t)) in branches.iter().enumerate() {
                    if idx == 0 {
                        out.push_str(&format!(
                            "if {} then {}",
                            c.to_maxima_string(),
                            t.to_maxima_string()
                        ));
                    } else {
                        out.push_str(&format!(
                            " elseif {} then {}",
                            c.to_maxima_string(),
                            t.to_maxima_string()
                        ));
                    }
                }
                if let Some(e) = else_br {
                    out.push_str(&format!(" else {}", e.to_maxima_string()));
                }
                out
            }
            Stmt::ForRange { body, .. } | Stmt::ForIn { body, .. } => {
                format!("for ... do {}", body.to_maxima_string())
            }
            Stmt::Return(e) => format!("return({})", e.to_maxima_string()),
            Stmt::EvMod(e, mods) => {
                let ms: Vec<String> = mods.iter().map(Stmt::to_maxima_string).collect();
                format!("{}, {}", e.to_maxima_string(), ms.join(", "))
            }
        }
    }
}

/// User-defined function `f(p1, p2) := body`.
#[derive(Debug, Clone)]
pub struct FuncDef {
    pub name: String,
    pub params: Vec<String>,
    pub body: Stmt,
}

/// Subscripted / memoizing array function `t[n](x) := body` or specialization `t[0](x) := 1`.
#[derive(Debug, Clone)]
pub struct ArrayFuncDef {
    pub name: String,
    pub sub_params: Vec<String>,
    pub params: Vec<String>,
    pub body: Stmt,
}

/// Custom TeX rule registered via `texput(sym, str [, fixity])`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TexPutRule {
    pub text: String,
    pub fixity: Option<String>,
    pub lbp: Option<i32>,
    pub rbp: Option<i32>,
}

/// Dynamic scoping frame pushed for `block`, function calls, and `ev(..., k: v)`.
#[derive(Debug, Clone, Default)]
pub struct ScopeFrame {
    pub vars: HashMap<String, Value>,
    pub saved_funcs: Vec<(String, Option<FuncDef>)>,
}

/// Mutable runtime environment for a Maxima `Session`.
#[derive(Debug, Clone)]
pub struct Env {
    /// Global variable bindings.
    pub globals: HashMap<String, Value>,
    /// Dynamic scoping stack (top = innermost `block` / call).
    pub stack: Vec<ScopeFrame>,
    /// User-defined functions `f(x) := ...`.
    pub funcs: BTreeMap<String, FuncDef>,
    /// Generic subscripted array functions `t[n](x) := ...`.
    pub array_funcs: BTreeMap<String, ArrayFuncDef>,
    /// Specific subscripted array function specializations `t[0](x) := 1`.
    pub array_func_specs: HashMap<(String, Vec<Value>), FuncDef>,
    /// General subscripted array values `a[k] : v`.
    pub arrays: HashMap<(String, Vec<Value>), Value>,
    /// Active merged assumption database (kept in sync with `context_store.merged()`).
    pub assumptions: Assumptions,
    /// Layered named assumption context store (`initial`, `global`, user contexts).
    pub context_store: crate::assume::ContextStore,
    /// Named assumption contexts (`initial`, `global`, ...).
    pub contexts: Vec<String>,
    /// Current active context name.
    pub current_context: String,
    /// Active Galois Field state (ADR-0011, zero global mutable state).
    #[cfg(feature = "numth")]
    pub gf_state: Option<crate::numth::gf::GfState>,
    /// Coefficient limit for Galois Field searches (Maxima `gf_coeff_limit`, default 256).
    #[cfg(feature = "numth")]
    pub gf_coeff_limit: u64,
    /// Previous top-level output (`%`).
    pub last_result: Option<Value>,
    /// Previous compound-expression result (`%%`).
    pub last_compound: Option<Value>,
    /// Flag: `maperror` (default `true`).
    pub maperror: bool,
    /// Flag: `prederror` (default `false`).
    pub prederror: bool,
    /// Flag: `numer` (default `false`).
    pub numer: bool,
    /// Flag: `listarith` (default `true`).
    pub listarith: bool,
    /// Flag: `simp` (default `true`).
    pub simp: bool,
    /// Flag: `negdistrib` (default `true`).
    pub negdistrib: bool,
    /// Flag: `expop` (default `0`).
    pub expop: i64,
    /// Flag: `expon` (default `0`).
    pub expon: i64,
    /// Flag: `ibase` / `obase` (default `10`).
    pub ibase: u32,
    pub obase: u32,
    /// `%rnum` counter for `algsys` / `solve`.
    pub rnum: usize,
    /// Flag: `halfangles` (default `false`).
    pub halfangles: bool,
    /// Flag: `%piargs` (default `true`).
    pub piargs: bool,
    /// Flag: `%iargs` (default `true`).
    pub iargs: bool,
    /// Flag: `trigsign` (default `true`).
    pub trigsign: bool,
    /// Flag: `logarc` (default `false`).
    pub logarc: bool,
    /// Flag: `domain` (default `Real`).
    pub domain: crate::simp::DomainMode,
    /// Flag: `radexpand` (default `True`).
    pub radexpand: crate::simp::RadExpandMode,
    /// Flag: `logexpand` (default `True`).
    pub logexpand: crate::simp::LogExpandMode,
    /// Flag: `triginverses` (default `True`).
    pub triginverses: crate::simp::TrigInversesMode,
    /// Flag: `algebraic` (default `false`) — rationalize radicals/`%i` in denominators.
    pub algebraic: bool,
    /// Flag: `gamma_expand` (default `false`) — expand `gamma_incomplete(n, z)` for small integer `n`.
    pub gamma_expand: bool,
    /// Flag: `erf_representation` (default `None`; accepts `erf`, `erfi`, `erfc`).
    pub erf_representation: Option<String>,
    /// Flag: `gcd` algorithm (`ez`, `subres`, `red`, `spmod`).
    pub gcd_alg: crate::poly::GcdAlgorithm,
    /// Per-session `tellrat` minimal polynomial database (zero global mutable state).
    pub tellrat: crate::poly::TellratDb,
    /// Deterministic per-session PRNG state for `random(n)` (zero global mutable state).
    pub rng_state: u64,
    /// Declared functional dependencies from `depends(f, [x, y])`.
    pub dependencies: BTreeMap<String, Vec<String>>,
    /// Custom derivatives from `gradef(f(x, y), dx, dy)`.
    pub gradefs: BTreeMap<String, (Vec<String>, Vec<Expr>)>,
    /// Stored `atvalue(f(x), x=0, v)` / `atvalue('diff(f(x), x, k), x=0, v)` entries for `desolve`.
    pub atvalues: BTreeMap<(String, usize, String), Expr>,
    /// Non-commutative dot algebra flags (`mdot.lisp`).
    pub dotassoc: bool,
    pub dotdistrib: bool,
    pub dotexptsimp: bool,
    pub dotscrules: bool,
    pub dotconstrules: bool,
    pub dot1simp: bool,
    pub dotident: Expr,
    /// Flag: `rootsconmode` (`false`, `true`, `all`).
    pub rootsconmode: String,
    /// Flag: `fpprec` (default `16`).
    pub fpprec: usize,
    /// Flag: `fpprintprec` (default `0`).
    pub fpprintprec: usize,
    /// Flag: `bftrunc` (default `true`).
    pub bftrunc: bool,
    /// Flag: `linel` (default `79`).
    pub linel: usize,
    /// Flag: `display2d_unicode` (default `true`).
    pub display2d_unicode: bool,
    /// Flag: `powerdisp` (default `false`).
    pub powerdisp: bool,
    /// Flag: `optimprefix` (default `"%"`).
    pub optimprefix: String,
    /// Flag: `fortfloat` (default `false`).
    pub fortfloat: bool,
    /// Custom `texput` overrides.
    pub texput_rules: BTreeMap<String, TexPutRule>,
    /// In-memory string output streams (`make_string_output_stream`).
    pub string_streams: BTreeMap<usize, String>,
    /// Next stream handle ID.
    pub next_stream_id: usize,
    /// Active stdout redirect stream handle (`with_stdout`).
    pub active_stdout_stream: Option<usize>,
    /// Declared index properties (`declare_index_properties`).
    pub index_properties: BTreeMap<String, Vec<String>>,
    /// User pattern matching engine (`matcom.lisp` / `matrun.lisp`).
    pub pattern: crate::pattern::PatternEngine,
    /// Original RHS `Stmt`s for `defrule` so replacements can evaluate (`[aa]`, `concat`, `if`).
    pub rule_rhs_stmts: BTreeMap<String, Stmt>,
    /// Recursion depth tracker (guard at `256`).
    pub depth: usize,
}

impl Default for Env {
    fn default() -> Self {
        Self::new()
    }
}

impl Env {
    pub const MAX_DEPTH: usize = 256;

    pub fn get_fpprec(&self) -> usize {
        for frame in self.stack.iter().rev() {
            if let Some(v) = frame.vars.get("fpprec")
                && let Some(n) = v.as_i64()
                && n >= 1
            {
                return n as usize;
            }
        }
        self.fpprec
    }

    pub fn get_fpprintprec(&self) -> usize {
        for frame in self.stack.iter().rev() {
            if let Some(v) = frame.vars.get("fpprintprec")
                && let Some(n) = v.as_i64()
                && n >= 0
            {
                return n as usize;
            }
        }
        self.fpprintprec
    }

    pub fn get_bftrunc(&self) -> bool {
        for frame in self.stack.iter().rev() {
            if let Some(Value::Bool(b)) = frame.vars.get("bftrunc") {
                return *b;
            }
        }
        self.bftrunc
    }

    pub fn get_linel(&self) -> usize {
        for frame in self.stack.iter().rev() {
            if let Some(v) = frame.vars.get("linel")
                && let Some(n) = v.as_i64()
                && n >= 1
            {
                return n as usize;
            }
        }
        self.linel
    }

    pub fn get_display2d_unicode(&self) -> bool {
        for frame in self.stack.iter().rev() {
            if let Some(Value::Bool(b)) = frame.vars.get("display2d_unicode") {
                return *b;
            }
        }
        self.display2d_unicode
    }

    pub fn get_powerdisp(&self) -> bool {
        for frame in self.stack.iter().rev() {
            if let Some(Value::Bool(b)) = frame.vars.get("powerdisp") {
                return *b;
            }
        }
        self.powerdisp
    }

    pub fn get_optimprefix(&self) -> String {
        for frame in self.stack.iter().rev() {
            if let Some(v) = frame.vars.get("optimprefix") {
                if let Some(s) = v.as_symbol_name() {
                    return s.to_string();
                }
                if let Value::Str(s) = v {
                    return s.clone();
                }
            }
        }
        self.optimprefix.clone()
    }

    pub fn get_fortfloat(&self) -> bool {
        for frame in self.stack.iter().rev() {
            if let Some(Value::Bool(b)) = frame.vars.get("fortfloat") {
                return *b;
            }
        }
        self.fortfloat
    }

    pub fn texput_text_map(&self) -> BTreeMap<String, String> {
        self.texput_rules
            .iter()
            .map(|(k, v)| (k.clone(), v.text.clone()))
            .collect()
    }

    pub fn write_stdout(&mut self, text: &str) {
        if let Some(sid) = self.active_stdout_stream
            && let Some(buf) = self.string_streams.get_mut(&sid)
        {
            buf.push_str(text);
        }
    }

    /// Generate a deterministic pseudo-random `u64` (SplitMix64, per-`Env` state).
    pub fn next_random_u64(&mut self) -> u64 {
        self.rng_state = self.rng_state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.rng_state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    pub fn new() -> Self {
        Self {
            globals: HashMap::new(),
            stack: Vec::new(),
            funcs: BTreeMap::new(),
            array_funcs: BTreeMap::new(),
            array_func_specs: HashMap::new(),
            arrays: HashMap::new(),
            assumptions: Assumptions::new(),
            context_store: crate::assume::ContextStore::new(),
            contexts: vec!["initial".to_string(), "global".to_string()],
            current_context: "initial".to_string(),
            #[cfg(feature = "numth")]
            gf_state: None,
            #[cfg(feature = "numth")]
            gf_coeff_limit: 256,
            last_result: None,
            last_compound: None,
            maperror: true,
            prederror: false,
            numer: false,
            listarith: true,
            simp: true,
            negdistrib: true,
            expop: 0,
            expon: 0,
            ibase: 10,
            obase: 10,
            rnum: 0,
            halfangles: false,
            piargs: true,
            iargs: true,
            trigsign: true,
            logarc: false,
            domain: crate::simp::DomainMode::Real,
            radexpand: crate::simp::RadExpandMode::True,
            logexpand: crate::simp::LogExpandMode::True,
            triginverses: crate::simp::TrigInversesMode::True,
            algebraic: false,
            gamma_expand: false,
            erf_representation: None,
            gcd_alg: crate::poly::GcdAlgorithm::Ez,
            tellrat: crate::poly::TellratDb::new(),
            rng_state: 0x9e37_79b9_7f4a_7c15,
            dependencies: BTreeMap::new(),
            gradefs: BTreeMap::new(),
            atvalues: BTreeMap::new(),
            dotassoc: true,
            dotdistrib: false,
            dotexptsimp: true,
            dotscrules: false,
            dotconstrules: true,
            dot1simp: true,
            dotident: Expr::int(1),
            rootsconmode: "true".to_string(),
            fpprec: 16,
            fpprintprec: 0,
            bftrunc: true,
            linel: 79,
            display2d_unicode: true,
            powerdisp: false,
            optimprefix: "%".to_string(),
            fortfloat: false,
            texput_rules: BTreeMap::new(),
            string_streams: BTreeMap::new(),
            next_stream_id: 1,
            active_stdout_stream: None,
            index_properties: BTreeMap::new(),
            pattern: crate::pattern::PatternEngine::new(),
            rule_rhs_stmts: BTreeMap::new(),
            depth: 0,
        }
    }

    pub fn push_frame(&mut self) {
        self.stack.push(ScopeFrame::default());
    }

    pub fn pop_frame(&mut self) {
        if let Some(frame) = self.stack.pop() {
            for (name, old_fn) in frame.saved_funcs.into_iter().rev() {
                match old_fn {
                    Some(f) => {
                        self.funcs.insert(name, f);
                    }
                    None => {
                        self.funcs.remove(&name);
                    }
                }
            }
        }
    }

    /// Look up a variable using Maxima dynamic scoping (innermost frame -> globals).
    pub fn get_var(&self, name: &str) -> Option<Value> {
        // Built-in dynamic variables
        match name {
            "%" => return self.last_result.clone(),
            "%%" => return self.last_compound.clone(),
            "true" => return Some(Value::Bool(true)),
            "false" => return Some(Value::Bool(false)),
            "done" => return Some(Value::Done),
            "contexts" => {
                return Some(Value::List(
                    self.context_store
                        .contexts()
                        .iter()
                        .cloned()
                        .map(Value::Symbol)
                        .collect(),
                ));
            }
            "context" => return Some(Value::Symbol(self.context_store.current().to_string())),
            "algebraic" => return Some(Value::Bool(self.algebraic)),
            "gcd" => return Some(Value::Symbol(self.gcd_alg.as_name().to_string())),
            "functions" => {
                let fns = self
                    .funcs
                    .values()
                    .map(|f| {
                        let args = f.params.iter().cloned().map(Value::Symbol).collect();
                        Value::Call(f.name.clone(), args)
                    })
                    .collect();
                return Some(Value::List(fns));
            }
            "values" => {
                let mut keys: Vec<String> = self.globals.keys().cloned().collect();
                keys.sort();
                return Some(Value::List(keys.into_iter().map(Value::Symbol).collect()));
            }
            "maperror" => {
                return Some(
                    self.stack
                        .iter()
                        .rev()
                        .find_map(|f| f.vars.get(name))
                        .cloned()
                        .unwrap_or(Value::Bool(self.maperror)),
                );
            }
            "prederror" => {
                return Some(
                    self.stack
                        .iter()
                        .rev()
                        .find_map(|f| f.vars.get(name))
                        .cloned()
                        .unwrap_or(Value::Bool(self.prederror)),
                );
            }
            "numer" => {
                return Some(
                    self.stack
                        .iter()
                        .rev()
                        .find_map(|f| f.vars.get(name))
                        .cloned()
                        .unwrap_or(Value::Bool(self.numer)),
                );
            }
            "ibase" => return Some(Value::int(i64::from(self.ibase))),
            "obase" => return Some(Value::int(i64::from(self.obase))),
            "%rnum" => {
                return Some(
                    self.stack
                        .iter()
                        .rev()
                        .find_map(|f| f.vars.get(name))
                        .cloned()
                        .unwrap_or_else(|| Value::int(self.rnum as i64)),
                );
            }
            _ => {}
        }

        for frame in self.stack.iter().rev() {
            if let Some(v) = frame.vars.get(name) {
                return Some(v.clone());
            }
        }
        self.globals
            .get(name)
            .cloned()
            .or_else(|| Self::defmvar_default(name))
    }

    /// Registry of Maxima `DEFMVAR` default values for `reset(...)`.
    pub fn defmvar_default(name: &str) -> Option<Value> {
        match name {
            "verbose" => Some(Value::Bool(false)),
            "exptsubst" => Some(Value::Bool(false)),
            "partswitch" => Some(Value::Bool(false)),
            "inflag" => Some(Value::Bool(false)),
            "derivsubst" => Some(Value::Bool(false)),
            "opsubst" => Some(Value::Bool(true)),
            "demoivre" => Some(Value::Bool(false)),
            "nointegrate" => Some(Value::Bool(false)),
            "tlimswitch" => Some(Value::Bool(true)),
            "simpsum" => Some(Value::Bool(false)),
            "simpproduct" => Some(Value::Bool(false)),
            "taylor_logexpand" => Some(Value::Bool(true)),
            "gensumnum" => Some(Value::int(0)),
            "genindex" => Some(Value::Symbol("i".into())),
            "limsubst" => Some(Value::Bool(false)),
            "packagefile" => Some(Value::Bool(false)),
            "factlim" => Some(Value::int(100_000)),
            "cflength" => Some(Value::int(1)),
            "taylordepth" => Some(Value::int(3)),
            "maxtaydiff" => Some(Value::int(4)),
            "lhospitallim" => Some(Value::int(4)),
            "linel" => Some(Value::int(79)),
            "radexpand" => Some(Value::Bool(true)),
            "domain" => Some(Value::Symbol("real".into())),
            "display2d" => Some(Value::Bool(true)),
            "display2d_unicode" => Some(Value::Bool(true)),
            "powerdisp" => Some(Value::Bool(false)),
            "optimprefix" => Some(Value::Symbol("%".into())),
            "fortfloat" => Some(Value::Bool(false)),
            "doallmxops" => Some(Value::Bool(true)),
            "doscmxops" => Some(Value::Bool(true)),
            "fpprec" => Some(Value::int(16)),
            "fpprintprec" => Some(Value::int(0)),
            "bftrunc" => Some(Value::Bool(true)),
            "algebraic" => Some(Value::Bool(false)),
            "gamma_expand" => Some(Value::Bool(false)),
            "erf_representation" => Some(Value::Bool(false)),
            "numer" => Some(Value::Bool(false)),
            "triginverses" => Some(Value::Bool(true)),
            "halfangles" => Some(Value::Bool(false)),
            "%piargs" => Some(Value::Bool(true)),
            "%iargs" => Some(Value::Bool(true)),
            "trigsign" => Some(Value::Bool(true)),
            "logarc" => Some(Value::Bool(false)),
            "maperror" => Some(Value::Bool(true)),
            "prederror" => Some(Value::Bool(false)),
            "listarith" => Some(Value::Bool(true)),
            "simp" => Some(Value::Bool(true)),
            "float_approx_equal_tolerance" => Some(Value::Expr(Expr::constant(
                crate::rational::Rat::from_f64(1e-12),
            ))),
            "find_root_abs" => Some(Value::Expr(Expr::constant(crate::rational::Rat::from_f64(
                0.0,
            )))),
            "find_root_rel" => Some(Value::Expr(Expr::constant(crate::rational::Rat::from_f64(
                0.0,
            )))),
            "find_root_error" => Some(Value::Bool(true)),
            "bf_find_root_abs" => Some(Value::Expr(Expr::int(0))),
            "bf_find_root_rel" => Some(Value::Expr(Expr::int(0))),
            "bf_find_root_error" => Some(Value::Bool(true)),
            "polyfactor" => Some(Value::Bool(false)),
            "rootsepsilon" => Some(Value::Expr(Expr::constant(crate::rational::Rat::from_f64(
                1e-7,
            )))),
            "programmode" => Some(Value::Bool(true)),
            "solveradcan" => Some(Value::Bool(false)),
            "realonly" => Some(Value::Bool(false)),
            _ => None,
        }
    }

    /// Bind a variable in the innermost scope if already present there, otherwise global.
    pub fn set_var(&mut self, name: &str, val: Value) {
        // Respect local `block([...])` bindings before mutating global flag fields.
        for frame in self.stack.iter_mut().rev() {
            if frame.vars.contains_key(name) {
                frame.vars.insert(name.to_string(), val);
                return;
            }
        }
        match name {
            "fpprec" => {
                if let Some(n) = val.as_i64()
                    && n >= 1
                {
                    self.fpprec = n as usize;
                    return;
                }
            }
            "fpprintprec" => {
                if let Some(n) = val.as_i64()
                    && n >= 0
                {
                    self.fpprintprec = n as usize;
                    return;
                }
            }
            "bftrunc" => {
                if let Value::Bool(b) = val {
                    self.bftrunc = b;
                    return;
                }
            }
            "linel" => {
                if let Some(n) = val.as_i64()
                    && n >= 1
                {
                    self.linel = n as usize;
                    return;
                }
            }
            "display2d_unicode" => {
                if let Value::Bool(b) = val {
                    self.display2d_unicode = b;
                    return;
                }
            }
            "powerdisp" => {
                if let Value::Bool(b) = val {
                    self.powerdisp = b;
                    return;
                }
            }
            "fortfloat" => {
                if let Value::Bool(b) = val {
                    self.fortfloat = b;
                    return;
                }
            }
            "optimprefix" => {
                if let Some(s) = val.as_symbol_name() {
                    self.optimprefix = s.to_string();
                    return;
                }
                if let Value::Str(s) = val {
                    self.optimprefix = s;
                    return;
                }
            }
            "maperror" => {
                if let Value::Bool(b) = val {
                    self.maperror = b;
                    return;
                }
            }
            "prederror" => {
                if let Value::Bool(b) = val {
                    self.prederror = b;
                    return;
                }
            }
            "numer" => {
                if let Value::Bool(b) = val {
                    self.numer = b;
                    return;
                }
            }
            "listarith" => {
                if let Value::Bool(b) = val {
                    self.listarith = b;
                    return;
                }
            }
            "ibase" => {
                if let Some(n) = val.as_i64()
                    && (2..=36).contains(&n)
                {
                    self.ibase = n as u32;
                    return;
                }
            }
            "obase" => {
                if let Some(n) = val.as_i64()
                    && (2..=36).contains(&n)
                {
                    self.obase = n as u32;
                    return;
                }
            }
            "%rnum" => {
                if let Some(n) = val.as_i64()
                    && n >= 0
                {
                    self.rnum = n as usize;
                }
            }
            "halfangles" => {
                if let Value::Bool(b) = val {
                    self.halfangles = b;
                    return;
                }
            }
            "%piargs" => {
                if let Value::Bool(b) = val {
                    self.piargs = b;
                    return;
                }
            }
            "%iargs" => {
                if let Value::Bool(b) = val {
                    self.iargs = b;
                    return;
                }
            }
            "trigsign" => {
                if let Value::Bool(b) = val {
                    self.trigsign = b;
                    return;
                }
            }
            "logarc" => {
                if let Value::Bool(b) = val {
                    self.logarc = b;
                    return;
                }
            }
            "simp" => {
                if let Value::Bool(b) = val {
                    self.simp = b;
                    return;
                }
            }
            "algebraic" => {
                if let Value::Bool(b) = val {
                    self.algebraic = b;
                    return;
                }
            }
            "gamma_expand" => {
                if let Value::Bool(b) = val {
                    self.gamma_expand = b;
                    return;
                }
            }
            "erf_representation" => match val {
                Value::Bool(false) => {
                    self.erf_representation = None;
                    return;
                }
                Value::Symbol(ref s) if matches!(s.as_str(), "erf" | "erfi" | "erfc") => {
                    self.erf_representation = Some(s.clone());
                    return;
                }
                _ => {}
            },
            "gcd" => {
                if let Value::Symbol(ref s) = val
                    && let Some(alg) = crate::poly::GcdAlgorithm::from_name(s)
                {
                    self.gcd_alg = alg;
                    return;
                }
            }
            "domain" => {
                if let Value::Symbol(ref s) = val {
                    match s.as_str() {
                        "real" => {
                            self.domain = crate::simp::DomainMode::Real;
                            return;
                        }
                        "complex" => {
                            self.domain = crate::simp::DomainMode::Complex;
                            return;
                        }
                        _ => {}
                    }
                }
            }
            "radexpand" => match val {
                Value::Bool(true) => {
                    self.radexpand = crate::simp::RadExpandMode::True;
                    return;
                }
                Value::Bool(false) => {
                    self.radexpand = crate::simp::RadExpandMode::False;
                    return;
                }
                Value::Symbol(ref s) if s == "all" => {
                    self.radexpand = crate::simp::RadExpandMode::All;
                    return;
                }
                _ => {}
            },
            "logexpand" => match val {
                Value::Bool(true) => {
                    self.logexpand = crate::simp::LogExpandMode::True;
                    return;
                }
                Value::Bool(false) => {
                    self.logexpand = crate::simp::LogExpandMode::False;
                    return;
                }
                Value::Symbol(ref s) if s == "all" => {
                    self.logexpand = crate::simp::LogExpandMode::All;
                    return;
                }
                Value::Symbol(ref s) if s == "super" => {
                    self.logexpand = crate::simp::LogExpandMode::Super;
                    return;
                }
                _ => {}
            },
            "triginverses" => match val {
                Value::Bool(true) => {
                    self.triginverses = crate::simp::TrigInversesMode::True;
                    return;
                }
                Value::Bool(false) => {
                    self.triginverses = crate::simp::TrigInversesMode::False;
                    return;
                }
                Value::Symbol(ref s) if s == "all" => {
                    self.triginverses = crate::simp::TrigInversesMode::All;
                    return;
                }
                _ => {}
            },
            _ => {}
        }
        for frame in self.stack.iter_mut().rev() {
            if frame.vars.contains_key(name) {
                frame.vars.insert(name.to_string(), val);
                return;
            }
        }
        self.globals.insert(name.to_string(), val);
    }

    /// Force-bind a variable inside the innermost local frame (used by `block([x])` / calls).
    pub fn bind_local(&mut self, name: &str, val: Value) {
        if let Some(frame) = self.stack.last_mut() {
            frame.vars.insert(name.to_string(), val);
        } else {
            self.globals.insert(name.to_string(), val);
        }
    }

    /// Save a function definition for restoration when the current `block` exits (`local(f)`).
    pub fn save_local_func(&mut self, name: &str) {
        let prev = self.funcs.get(name).cloned();
        if let Some(frame) = self.stack.last_mut() {
            frame.saved_funcs.push((name.to_string(), prev));
        }
    }

    pub fn kill_all(&mut self) {
        self.globals.clear();
        self.stack.clear();
        self.funcs.clear();
        self.array_funcs.clear();
        self.array_func_specs.clear();
        self.arrays.clear();
        self.dependencies.clear();
        self.gradefs.clear();
        self.atvalues.clear();
        self.tellrat.clear();
        self.index_properties.clear();
        self.pattern = crate::pattern::PatternEngine::new();
        self.rule_rhs_stmts.clear();
        self.assumptions = Assumptions::new();
        self.context_store = crate::assume::ContextStore::new();
        self.contexts = vec!["initial".to_string(), "global".to_string()];
        self.current_context = "initial".to_string();
        #[cfg(feature = "numth")]
        {
            self.gf_state = None;
            self.gf_coeff_limit = 256;
        }
        self.last_result = None;
        self.last_compound = None;
        self.reset_flags();
    }

    pub fn sync_assumptions(&mut self) {
        self.assumptions = self.context_store.merged();
        self.contexts = self.context_store.contexts().to_vec();
        self.current_context = self.context_store.current().to_string();
    }

    pub fn kill_name(&mut self, name: &str) {
        match name {
            "all" => self.kill_all(),
            "values" => self.globals.clear(),
            "functions" => {
                self.funcs.clear();
                self.array_funcs.clear();
                self.array_func_specs.clear();
            }
            "arrays" => {
                self.arrays.clear();
                self.dependencies.clear();
                self.gradefs.clear();
                self.tellrat.clear();
                self.index_properties.clear();
                self.pattern = crate::pattern::PatternEngine::new();
                self.rule_rhs_stmts.clear();
                self.array_func_specs.clear();
            }
            "rules" => {
                self.pattern = crate::pattern::PatternEngine::new();
                self.rule_rhs_stmts.clear();
            }
            "labels" | "props" | "myoptions" => {}
            other => {
                self.globals.remove(other);
                self.funcs.remove(other);
                self.array_funcs.remove(other);
                self.array_func_specs.retain(|(n, _), _| n != other);
                self.arrays.retain(|(n, _), _| n != other);
                self.dependencies.remove(other);
                self.gradefs.remove(other);
            }
        }
    }

    pub fn reset_flags(&mut self) {
        self.maperror = true;
        self.prederror = false;
        self.numer = false;
        self.listarith = true;
        self.simp = true;
        self.negdistrib = true;
        self.expop = 0;
        self.expon = 0;
        self.rootsconmode = "true".to_string();
        self.ibase = 10;
        self.obase = 10;
        self.rnum = 0;
        self.halfangles = false;
        self.piargs = true;
        self.iargs = true;
        self.trigsign = true;
        self.logarc = false;
        self.domain = crate::simp::DomainMode::Real;
        self.radexpand = crate::simp::RadExpandMode::True;
        self.logexpand = crate::simp::LogExpandMode::True;
        self.triginverses = crate::simp::TrigInversesMode::True;
        self.algebraic = false;
        self.gamma_expand = false;
        self.erf_representation = None;
        self.gcd_alg = crate::poly::GcdAlgorithm::Ez;
        self.tellrat.clear();
        self.index_properties.clear();
    }

    /// Effective `gamma_expand` flag respecting scoped `ev(...)` / `block(...)` frames.
    pub fn effective_gamma_expand(&self) -> bool {
        let mut val = self.gamma_expand;
        for frame in &self.stack {
            if let Some(Value::Bool(b)) = frame.vars.get("gamma_expand") {
                val = *b;
            }
        }
        val
    }

    /// Effective `erf_representation` flag respecting scoped `ev(...)` / `block(...)` frames.
    pub fn effective_erf_representation(&self) -> Option<String> {
        let mut val = self.erf_representation.clone();
        for frame in &self.stack {
            if let Some(v) = frame.vars.get("erf_representation") {
                match v {
                    Value::Bool(false) => val = None,
                    Value::Symbol(s) if matches!(s.as_str(), "erf" | "erfi" | "erfc") => {
                        val = Some(s.clone());
                    }
                    _ => {}
                }
            }
        }
        val
    }

    /// Build a [`crate::simp::SimpContext`] reflecting the current evaluator flags and assumptions.
    pub fn simp_ctx(&self) -> crate::simp::SimpContext<'_> {
        let mut domain = self.domain;
        let mut radexpand = self.radexpand;
        let mut logexpand = self.logexpand;
        let mut triginverses = self.triginverses;
        let mut halfangles = self.halfangles;
        let mut piargs = self.piargs;
        let mut iargs = self.iargs;
        let mut trigsign = self.trigsign;
        let mut logarc = self.logarc;
        for frame in &self.stack {
            if let Some(Value::Bool(b)) = frame.vars.get("halfangles") {
                halfangles = *b;
            }
            if let Some(Value::Bool(b)) = frame.vars.get("%piargs") {
                piargs = *b;
            }
            if let Some(Value::Bool(b)) = frame.vars.get("%iargs") {
                iargs = *b;
            }
            if let Some(Value::Bool(b)) = frame.vars.get("trigsign") {
                trigsign = *b;
            }
            if let Some(Value::Bool(b)) = frame.vars.get("logarc") {
                logarc = *b;
            }
            if let Some(Value::Symbol(s)) = frame.vars.get("domain") {
                match s.as_str() {
                    "real" => domain = crate::simp::DomainMode::Real,
                    "complex" => domain = crate::simp::DomainMode::Complex,
                    _ => {}
                }
            }
            if let Some(v) = frame.vars.get("radexpand") {
                match v {
                    Value::Bool(true) => radexpand = crate::simp::RadExpandMode::True,
                    Value::Bool(false) => radexpand = crate::simp::RadExpandMode::False,
                    Value::Symbol(s) if s == "all" => radexpand = crate::simp::RadExpandMode::All,
                    _ => {}
                }
            }
            if let Some(v) = frame.vars.get("logexpand") {
                match v {
                    Value::Bool(true) => logexpand = crate::simp::LogExpandMode::True,
                    Value::Bool(false) => logexpand = crate::simp::LogExpandMode::False,
                    Value::Symbol(s) if s == "all" => logexpand = crate::simp::LogExpandMode::All,
                    Value::Symbol(s) if s == "super" => {
                        logexpand = crate::simp::LogExpandMode::Super
                    }
                    _ => {}
                }
            }
            if let Some(v) = frame.vars.get("triginverses") {
                match v {
                    Value::Bool(true) => triginverses = crate::simp::TrigInversesMode::True,
                    Value::Bool(false) => triginverses = crate::simp::TrigInversesMode::False,
                    Value::Symbol(s) if s == "all" => {
                        triginverses = crate::simp::TrigInversesMode::All
                    }
                    _ => {}
                }
            }
        }
        crate::simp::SimpContext {
            domain,
            radexpand,
            logexpand,
            triginverses,
            halfangles,
            piargs,
            iargs,
            trigsign,
            logarc,
            assumptions: Some(&self.assumptions),
        }
    }

    /// Recursively substitute current variable bindings into an `Expr` (for math interoperability).
    pub fn resolve_expr(&self, e: &Expr) -> Expr {
        let mut out = e.clone();
        // Fixed-point substitution (bounded to avoid cycles like x: x+1)
        for _ in 0..8 {
            let vars = out.variables();
            let mut changed = false;
            for v in vars {
                if let Some(val) = self.get_var(&v)
                    && let Some(bound_expr) = val.as_expr()
                    && bound_expr != Expr::var(&v)
                    && !bound_expr.variables().contains(&v)
                {
                    let next = crate::maxima_ops::subst_expr(&bound_expr, &v, &out);
                    if next != out {
                        out = next;
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }
        out
    }

    pub fn is_numer(&self) -> bool {
        if let Some(Value::Bool(b)) = self.stack.iter().rev().find_map(|f| f.vars.get("numer")) {
            return *b;
        }
        self.numer
    }

    pub fn is_maperror(&self) -> bool {
        if let Some(Value::Bool(b)) = self.stack.iter().rev().find_map(|f| f.vars.get("maperror")) {
            return *b;
        }
        self.maperror
    }

    pub fn is_prederror(&self) -> bool {
        if let Some(Value::Bool(b)) = self
            .stack
            .iter()
            .rev()
            .find_map(|f| f.vars.get("prederror"))
        {
            return *b;
        }
        self.prederror
    }
}

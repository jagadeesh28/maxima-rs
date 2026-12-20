# Phase F07 — Full Limits, Multivariate Puiseux Series, Padé & Symbolic Sums

**Prerequisite:** Gate `G-F06` closed  
**Passing Gate:** `G-F07`

## 1. Objective & Rationale

Post-P5, `rtest_limit.mac` sits at 36/289 (**12.5% total**) and `rtest_taylor.mac` at 48/242 (**19.8% total**). Key gaps include `tlimit`, nested Gruntz MRV towers, asymptotic series at `inf`/`minf` (currently substituting `inf` literally in pairs #117–#133), multivariate Taylor, `pade`, `powerseries`, and symbolic summation (`sum`/`simpsum`/`nusum`).

## 2. Target Files

- **Updated**: `sym-core/src/limit/{mod,mrv,zero}.rs`, `sym-core/src/series.rs`
- **New Modules**: `sym-core/src/limit/tlimit.rs`, `sym-core/src/series/puiseux.rs`, `sym-core/src/series/pade.rs`, `sym-core/src/series/powerseries.rs`, `sym-core/src/sum/` (`mod.rs`, `simpsum.rs`, `gosper.rs`)

## 3. Maxima 5.50.0 Upstream References

- `References/maxima-5.50.0/src/limit.lisp` (4,662 LOC) & `src/tlimit.lisp` — `limit`, `tlimit`, `gruntz1`, `simplimit`, `lhospital`, `oscip`, `infsimp`
- `References/maxima-5.50.0/src/hayat.lisp` (3,423 LOC) — Puiseux series, multivariate `taylor`, asymptotic expansions at `inf`/`minf`, `taylorinfo`, `trunc`
- `References/maxima-5.50.0/src/pade.lisp` & `src/series.lisp` (1,085 LOC) — Padé approximants & closed-form `powerseries`
- `References/maxima-5.50.0/src/asum.lisp` (1,087 LOC), `src/combin.lisp` (1,634 LOC), `src/sumcon.lisp` — `simpsum`, `sumcontract`, `intosum`, `niceindices`, `nusum`, `product`

## 4. Implementation Tasks

1. **Full Limit & Gruntz Engine (`limit/`)**:
   - Port `tlimit.lisp` (Taylor-based limit driver) and full recursive Gruntz MRV (`gruntz1`) supporting nested `exp`/`ln`/power/trig/hyperbolic towers, `zeroa`/`zerob` arithmetic, and assumption-aware parametric limits (`assume(a > 0)`).
   - Add special-function asymptotic limits (`gamma`, `gamma_incomplete`, `erf`, `erfc`, `bessel_*`, `atan2`, `log`, `abs`, `signum`).
   - Harden oscillating/indeterminate algebra (`inf + sin(x) -> inf`, `sin(x)/x -> 0`, `sin(x) -> ind`, `(-1)^n -> ind`, `1/0 -> infinity`).
2. **Puiseux, Asymptotic & Multivariate Series (`series/`)**:
   - Upgrade `Series` exponents from `i64` to `BigRational` (true Puiseux fractional powers) plus logarithmic monomials `log(x)` for asymptotic expansions at `inf`/`minf` (via `x -> 1/t, t -> 0+`), fixing `rtest_taylor.mac` pairs #117–#133.
   - Support multivariate `taylor(f, [x, x0, nx], [y, y0, ny])`, `taylorinfo`, `trunc`, `taytorat`, `pade(s, num_deg, den_deg)`, and `powerseries(expr, x, x0)`.
3. **Symbolic Summation & Products (`sym-core/src/sum/`)**:
   - Implement `simpsum: true` (polynomial Faulhaber sums via Bernoulli numbers from F04, geometric series, rational telescoping, partial-fraction harmonic sums), Gosper's algorithm (`nusum`) for hypergeometric sums, `sumcontract`, `intosum`, `niceindices`, and `simpproduct`.

## 5. Upstream Test Suites & Passing Gate (`G-F07`)

Add `rtest_limit_extra.mac`, `rtest_limit_gruntz.mac`, `rtest_limit_wester.mac`, `rtest_powerseries.mac`, and `rtestsum.mac` to `golden_parity.rs`.

- **Gate `G-F07` Thresholds (Total Pass Rate)**:
  - `rtest_limit.mac`: Total >= 75% (up from 12.5%)
  - `rtest_limit_gruntz.mac`: Total >= 75%
  - `rtest_limit_wester.mac`: Total >= 75%
  - `rtest_taylor.mac`: Total >= 70% (up from 19.8%)
  - `rtest_powerseries.mac`: Total >= 65%
  - `rtestsum.mac`: Total >= 60%
  - Zero regressions on `G-F01`–`G-F06`.

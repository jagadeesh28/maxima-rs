# `maxima-rs` — Minor Cleanup & `v0.2.0` Release Hygiene Instructions

**Target Repository:** `maxima-rs` (`F01`–`F10` complete, all `G-F02`–`G-F10` gates green)  
**Core Aggregate:** `6,985 / 9,278` (**75.3% total / 76.0% supported, 0 panics**)  
**All 100 Suites:** `10,432 / 16,092` (**64.8% total / 66.6% supported, 0 panics**)  
**Execution Agent:** Antigravity (`Gemini Helium High`)

---

## 1. Remove the Sole Remaining Production `.expect()` (ADR-0008)

**File:** `sym-core/src/poly/mod.rs` (line 264)

Every other production source file across `sym-core/src/`, `maxima-rs/src/`, and `maxima-web/src/` has **0** `.unwrap()`, `.expect()`, `todo!()`, or `unimplemented!()` calls.

**Current code (lines 253–265):**
```rust
    pub fn to_expr(&self) -> Expr {
        if self.terms.is_empty() {
            return Expr::int(0);
        }
        let mut acc: Option<Expr> = None;
        for t in &self.terms {
            let term_expr = self.term_to_expr(t);
            acc = Some(match acc {
                None => term_expr,
                Some(a) => Expr::add(a, term_expr),
            });
        }
        acc.expect("non-empty poly has at least one term")
    }
```

**Replacement (line 264):**
```rust
        acc.unwrap_or_else(|| Expr::int(0))
```

---

## 2. Restore Margin on `rtest_laplace.mac` (Optional, Low Risk)

**Current status:** `85/112` (**75.9%**, passes `G-F08` `>= 75.0%` gate by 0.9 pts; previously `88/112` = **78.6%**).

**Likely cause:** Inspect the 3-pair shift (especially Pairs **#54–#55** involving `unit_step(u - a)` and **#25 / #51** formatting in `rtest_laplace.mac` after the F10 R1 `unit_step` builtin addition):
- Pair #54: `laplace(foo(u - a) * unit_step(u - a), u, v)` — got `laplace((foo((-a+u))*unit_step((-a+u))),u,v)` instead of `exp(-(a*v))*laplace(foo(u),u,v)`
- Pair #55: `laplace(sinh(u - a) * unit_step(u - a), u, v)` — got `laplace((unit_step((-a+u))*sinh(((-a)+u))),u,v)` instead of `exp(-(a*v))/(-1+(v^2))`

**Check command (PowerShell):**
```powershell
$env:RUST_MIN_STACK="16777216"
$env:SUITE="rtest_laplace.mac"
cargo test --test golden_parity phase_f08_parity_gates -- --nocapture
```

If `unit_step` in `eval/builtins.rs` intercepts or changes argument matching inside `laplace`'s shift theorem (`sym-core/src/transform/laplace.rs`), ensure `laplace` recognizes both `Expr::Call("unit_step", _)` and `Expr::SpecialFn(SpecialFnKind::Hstep, _)` when matching `f(u - a) * unit_step(u - a)` -> `exp(-a*v) * laplace(f(u), u, v)`. Do **not** touch `laplace.rs` unless the fix lifts `rtest_laplace.mac` cleanly with zero regressions on `rtest_ilt.mac` (100.0%) and `rtest_hstep.mac` (85.0%).

---

## 3. Sync `AGENTS.md` Header Line

**File:** `AGENTS.md` (line 1)

**Replace:**
```markdown
# AGENTS.md — `maxima-rs` Autonomous Engineering Guide (Active: F03 -> F10)
```

**With:**
```markdown
# AGENTS.md — `maxima-rs` Autonomous Engineering Guide (F01–F10 Complete, v0.2.0)
```

---

## 4. Verification, Commit & `v0.2.0` Tag (PowerShell)

```powershell
# 1. Formatting & strict lints
cargo fmt --all -- --check; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
cargo clippy --workspace --all-targets --all-features -- -D warnings; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

# 2. Targeted tests (poly + laplace/ilt/hstep if touched)
$env:RUST_MIN_STACK="16777216"
cargo test -p sym-core --all-features --lib poly::; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
Remove-Item Env:SUITE -ErrorAction SilentlyContinue
cargo test --test golden_parity phase_f08_parity_gates -- --nocapture; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
cargo test --test golden_parity phase_f10_parity_gates -- --nocapture; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

# 3. Verify zero production .unwrap()/.expect() across workspace
# (Should return 0 matches outside #[cfg(test)])
rg '\.(unwrap|expect)\s*\(' sym-core/src maxima-rs/src maxima-web/src

# 4. Commit, tag v0.2.0, and push
git add sym-core/src/poly/mod.rs AGENTS.md
# (Include sym-core/src/transform/laplace.rs only if item 2 was changed)
git commit -m "chore(poly,docs): remove last production expect and mark F01-F10 complete"
git tag -a v0.2.0 -m "maxima-rs v0.2.0: Phases F01-F10 complete (G-F02 through G-F10 green)"
git push origin main --tags
```

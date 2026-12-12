# maxima-rs Full Repository & WebUI/UX Audit Recommendations

**Target Standard:** Maxima 5.50.0 (SourceForge) & Mathematical-Notation-First Engineering WebUI  
**Workspace Audited:** `sym-core` (22,540 LOC), `maxima-web` (8,069 LOC), `tests` (7,026 LOC), `sym-macros` (582 LOC), `maxima-rs` (189 LOC), `docs/` (14 ADRs + `PARITY_SCOREBOARD.md`).

---

## 1. Repository-Wide Technical Audit Summary

### Strengths Verified
- **Offline-First & Hardened Web Service (`maxima-web/src/app.rs`, `service.rs`)**: Static assets (`KaTeX 0.16.11` + 20 WOFF2 fonts, standalone `app.css`, vanilla ES modules) are embedded via `rust-embed` with zero external CDN requests, strict CSP/nosniff/DENY headers, cooperative `CancelToken`, 8 MB worker stacks, `catch_unwind`, semaphore throttling, and 0 undefined CSS classes (`scripts/verify_css_classes.py`: 129 used / 141 defined / 0 missing).
- **Provenanced E-Graph + Hybrid Procedural CAS (`sym-core`)**: 92 provenanced 1:1 Maxima LISP rewrite rules across 7 `.lisp` files (`simp.lisp`, `trigi.lisp`, `sinh.lisp`, `nrat4.lisp`, `logarc.lisp`, `sfacts.lisp`, `combin.lisp`) paired with Bareiss linear algebra, Risch/Hermite/LRT integration, Gruntz MRV limits, Laplace/IVP/BVP transforms, arbitrary-precision `dashu-float` `bfloat`, and zero-overhead Rust CSE codegen.

### Critical Gaps Found
1. **Upstream `.mac` Golden Parity (`docs/audits/PARITY_SCOREBOARD.md`)**: Only **13 / 927 passed** (69 failed, 845 unsupported — **15.9%** supported pass rate). `rtestode.mac` sits at `0/34` (0%), and 6 suites (`rtest1`, `rtest_limit`, `rtest_carg`, `rtest_sign`, `rtest_laplace`, `rtest_algsys`) are 100% unsupported because the harness/parser lacks Maxima scripting/test-pair constructs.
2. **Backend Capabilities Hidden from WebUI Palette (`maxima-web/src/service.rs`)**: `sym-core/src/parser/maxima.rs` parses **101** commands and `service.rs` line 2277 dispatches `sum`, `product`, `subst`, `divide`, `quotient`, `remainder`, plus `sym-core/src/specfn/` implements `gamma`, `beta`, `erf`, `erfc`, `bessel_j/y/i/k`, `airy_ai/bi`, and `psi` — yet none of these appear in `OPERATIONS` (56 entries) or `functions_catalog()` (26 entries).
3. **WebUI / UX Friction for Engineers & Mathematicians (`maxima-web/static/`)**:
   - **Verbose Text Buttons**: All 56 operation buttons in `palette.js` render long English strings (`"Indefinite Integral"`, `"Characteristic Polynomial"`, `"Inverse Laplace Transform"`, `"Common Subexpressions (CSE)"`), forcing slow reading instead of instant mathematical recognition.
   - **Inconsistent Emoji Icons**: `CATEGORY_META` in `palette.js` mixes cartoon emojis (`📐`, `⚡`, `⚙️`, `📖`) with math symbols (`∫`, `ℒ`, `ℂ`, `∇`).
   - **Overcrowded 42% Left Sidebar**: Stacks 6 competing vertical sections (Input → Quick Examples → Params → Preview → Composer Dropdown → 10-Category Accordion → Advanced Settings Drawer), burying Calculus/Matrix/Transform controls below the fold.
   - **Clunky `<select>` Function Composer**: Wrapping expressions requires opening a native dropdown + clicking `Wrap`, instead of a 1-click tactile mathematical symbol keypad (`xⁿ`, `√□`, `a/b`, `π`, `e`, `i`, `∞`, `sin`, `cos`, `ln`, `n!`).
   - **Decoupled Input & Live Preview**: Raw ASCII input sits at the top while KaTeX `Live Preview` is separated by 2 sections.
   - **No Visual Matrix Input**: Users must manually type `matrix([a, b], [c, d])` with nested brackets.
   - **Hidden Engine Context**: `Fast-Math` (branch-cut soundness) and `fpprec` (32 digits) are hidden in a collapsed `<details>` drawer at the bottom of the sidebar.
   - **Raw ASCII Rules Modal**: `renderRulesModal` in `main.js` renders rewrite identities as raw monospace text instead of KaTeX typeset math, with no search bar or `.lisp` file filter pills.

---

## 2. Google Stitch Reference Pack (4 Downloadable PNGs)

Upload all 4 PNGs directly into your Google Stitch project to anchor the design cycle:

| File | Purpose in Google Stitch Design Cycle |
| :--- | :--- |
| `01_stitch_workbench_dark.png` | Primary dark-mode workbench (`#070B14` / `#0F172A` / `#6366F1` / `#22D3EE`): vertical math-symbol category rail, Calculus notation buttons (`d/dx`, `∫`, `∫ₐᵇ`, `lim`, `∑`, `∏`), inline bounds bar, 1-click symbol keypad, coupled input + live KaTeX preview, session pill strip, and clean `In[n]`/`Out[n]` cards. |
| `02_stitch_workbench_light.png` | Academic paper light mode (`#F4F6FA` / `#FFFFFF` / `#3730A3`): Matrix & Linear Algebra (`[A]`) notation buttons (`|A|`, `A⁻¹`, `Aᵀ`, `tr(A)`, `λᵢ`, `p(λ)`, `adj(A)`), interactive 2×2 / 3×3 visual matrix builder, and verified eigenvalue/charpoly cells. |
| `03_stitch_math_button_system.png` | Complete component specification mapping all **56+ `maxima-rs` operations** to standard mathematical notation glyphs across 9 domains, plus color palette tokens and button states (`Default`, `Hover`, `Active`, `Disabled`). |
| `04_stitch_codegen_and_rules.png` | Engineer's Rust Codegen & CSE Let-Bindings view (`∇f → rs{}`) paired with the redesigned slide-over 1:1 Maxima LISP Rules Drawer featuring search, `.lisp` file filter pills, and KaTeX-typeset identities. |

---

## 3. Phased Implementation Plan (Applying Stitch Output to `maxima-web`)

### Phase UI-1: Mathematical Notation Button System & Category Rail
- **Targets:** `maxima-web/src/api.rs`, `maxima-web/src/service.rs`, `maxima-web/static/js/palette.js`, `maxima-web/static/vendor/app.css`
- **Changes:**
  - Extend `Operation` in `api.rs` with `pub notation_latex: &'static str` and `pub short_code: &'static str` (preserving backward compatibility with `name`).
  - Replace all emojis in `CATEGORY_META` with pure mathematical rail glyphs (`∑`, `∫`, `=`, `[A]`, `ℒ`, `ℂ`, `∇`, `≷`, `rs`).
  - Render `.math-btn` tiles with KaTeX-rendered `notation_latex` (primary glyph) + subtle `short_code` sub-label and full `description` tooltip (`title` + `aria-label`).
  - Expose `sum`, `product`, `subst`, and `divide` as first-class entries in `OPERATIONS`.
- **Gate:** `cargo test -p maxima-web` and `tests/integration/webui_e2e.rs` (`operations_catalog_contract`) pass; `python3 scripts/verify_css_classes.py` reports 0 missing classes.

### Phase UI-2: Coupled Input/Preview Composer, 1-Click Symbol Keypad & Visual Matrix Builder
- **Targets:** `maxima-web/static/index.html`, `maxima-web/static/js/preview.js`, `maxima-web/static/js/palette.js`, `maxima-web/static/js/main.js`
- **Changes:**
  - Move `exprInput` + `previewBox` into a unified top composer card above the notebook stream (side-by-side 2-column grid).
  - Replace the `<select id="composeFn">` dropdown with a 15-key mathematical symbol & wrapper keypad (`xⁿ`, `√□`, `a/b`, `eˣ`, `ln`, `sin`, `cos`, `tan`, `n!`, `|z|`, `π`, `e`, `i`, `∞`, `−∞`) that wraps cursor selections or inserts format-aware Maxima/LaTeX tokens.
  - Add an inline `2×2` / `3×3` / `m×n` Matrix Builder widget when the `[A]` category is active, serializing directly to `matrix([..], [..])`.
  - Promote `fpprec` and `Strict / Fast-Math` toggle to compact top-bar status pills.
- **Gate:** All existing element IDs tested in `webui_e2e` remain wired; keyboard shortcut `Shift+Enter` and `Ctrl+Enter` work from both input and matrix cells; WCAG AA contrast verified in light and dark themes.

### Phase UI-3: Notebook Action Declutter & Searchable Typeset Rules Drawer
- **Targets:** `maxima-web/static/js/notebook.js`, `maxima-web/static/js/main.js`
- **Changes:**
  - Replace verbose per-cell text buttons (`Edit`, `Use as input`, `Copy`) with crisp compact controls (`✎`, `↑ In`, `⧉`, `.md`, `.tex`, `×`) with full `aria-label` and `title` attributes.
  - Upgrade the Rules Catalog modal into a right-hand slide-over drawer with live text search, per-file `.lisp` filter pills (`by_file` from `GET /api/rules`), and KaTeX-rendered rule identities.
- **Gate:** Zero XSS regressions (preserve `escapeHtml` / `textContent` discipline and CSP headers); `cargo test --workspace` green.

//! Display and code-export parity tests for Phase F10.1:
//! `tex` / `tex1` / `texput` (`mactex.lisp` / `rtest_tex.mac` constructs),
//! 2D ASCII/Unicode `displa2d`, `grind` parse roundtrip, `fortran`, and `optimize`.

use std::collections::BTreeMap;

use maxima_rs::prelude::*;
use sym_core::cse::optimize_to_block;
use sym_core::display::{to_fortran, to_fortran_with_options, to_grind};
use sym_core::eval::{Session, Value};
use sym_core::latex::{to_latex_with_overrides, to_mactex, to_mactex_with_overrides};

fn eval_str(s: &mut Session, input: &str) -> String {
    match s.eval_str(input) {
        Ok(Value::Str(t)) => t,
        Ok(v) => v.to_maxima_string(),
        Err(e) => panic!("eval failed for `{input}`: {e:?}"),
    }
}

#[test]
fn mactex_rtest_tex_constructs_pass() {
    let mut s = Session::new();
    let cases: &[(&str, &str)] = &[
        ("tex(riffraff, false)", "$$riffraff$$\n"),
        ("tex(riff_raff, false)", "$$riff_{raff}$$\n"),
        ("tex(inf, false)", "$$\\infty$$\n"),
        ("tex(minf, false)", "$$-\\infty$$\n"),
        ("tex(true, false)", "$$\\mathbf{true}$$\n"),
        ("tex(false, false)", "$$\\mathbf{false}$$\n"),
        ("tex(done, false)", "$$\\mathbf{done}$$\n"),
        (
            "tex([inf, minf, true, false, done], false)",
            "$$\\left[\\infty,-\\infty,\\mathbf{true},\\mathbf{false},\\mathbf{done}\\right]$$\n",
        ),
        ("tex(%pi, false)", "$$\\pi$$\n"),
        ("tex(%e, false)", "$$e$$\n"),
        ("tex(%i, false)", "$$i$$\n"),
        ("tex(%gamma, false)", "$$\\gamma$$\n"),
        ("tex(alpha, false)", "$$\\alpha$$\n"),
        ("tex(beta, false)", "$$\\beta$$\n"),
        ("tex(theta, false)", "$$\\theta$$\n"),
        ("tex(omega, false)", "$$\\omega$$\n"),
        ("tex(Gamma, false)", "$$\\Gamma$$\n"),
        ("tex(Delta, false)", "$$\\Delta$$\n"),
        ("tex(Omega, false)", "$$\\Omega$$\n"),
        ("tex(t[1], false)", "$$t_{1}$$\n"),
        ("tex(x[1]^2, false)", "$$x_{1}^2$$\n"),
        ("tex(Mumble[i, j], false)", "$$Mumble_{i,j}$$\n"),
        ("tex(x^2, false)", "$$x^2$$\n"),
        ("tex(x^12, false)", "$$x^{12}$$\n"),
        ("tex(sin(x), false)", "$$\\sin x$$\n"),
        ("tex(cos(x), false)", "$$\\cos x$$\n"),
        ("tex(tan(x), false)", "$$\\tan x$$\n"),
        ("tex(log(x), false)", "$$\\log x$$\n"),
        ("tex(sqrt(x), false)", "$$\\sqrt{x}$$\n"),
        ("tex(abs(x), false)", "$$\\left|x\\right|$$\n"),
        ("tex(a/b, false)", "$$\\frac{a}{b}$$\n"),
        ("tex('conjugate(x), false)", "$$\\overline{x}$$\n"),
        (
            "tex(matrix([1, 2], [3, 4]), false)",
            "$$\\begin{pmatrix}1 & 2 \\\\ 3 & 4\\end{pmatrix}$$\n",
        ),
        ("tex1(x^2 + 1)", "1+x^2"),
        ("tex1(alpha + beta)", "\\alpha+\\beta"),
        ("tex(\"hello\", false)", "$$\\text{hello}$$\n"),
    ];
    for (input, expected) in cases {
        let got = eval_str(&mut s, input);
        assert_eq!(got, *expected, "TeX mismatch for `{input}`");
    }

    // `texput` override test
    let _ = eval_str(&mut s, "texput(U, \"\\\\mathrm{U}\")");
    assert_eq!(eval_str(&mut s, "tex(U, false)"), "$$\\mathrm{U}$$\n");
    assert_eq!(
        eval_str(&mut s, "tex(U[92, 238], false)"),
        "$$\\mathrm{U}_{92,238}$$\n"
    );

    // Direct Rust API checks
    let mut ov = BTreeMap::new();
    ov.insert("foo".to_string(), "\\Phi".to_string());
    assert_eq!(to_latex_with_overrides(&Expr::var("foo"), &ov), "\\Phi");
    assert_eq!(to_mactex_with_overrides(&Expr::var("foo"), &ov), "\\Phi");
    assert_eq!(
        to_mactex(&Expr::Call(
            "integrate".to_string(),
            vec![Expr::var("x"), Expr::var("x"), Expr::int(0), Expr::int(1)]
        )),
        "\\int_{0}^{1}{x\\;dx}"
    );
    assert_eq!(
        to_mactex(&Expr::Call(
            "limit".to_string(),
            vec![Expr::var("f"), Expr::var("x"), Expr::int(0)]
        )),
        "\\lim_{x\\rightarrow 0}{f}"
    );
}

#[test]
fn displa2d_ascii_and_unicode_work() {
    let mut s = Session::new();
    let frac_u = eval_str(
        &mut s,
        "block([display2d_unicode: true], printf(false, \"~m\", 1/2))",
    );
    assert!(frac_u.contains('─'), "expected unicode bar: {frac_u:?}");
    let frac_a = eval_str(
        &mut s,
        "block([display2d_unicode: false], printf(false, \"~m\", a/b))",
    );
    assert!(frac_a.contains('-'), "expected ASCII bar: {frac_a:?}");

    let box_u = eval_str(
        &mut s,
        "block([display2d_unicode: true], printf(false, \"~m\", box(a)))",
    );
    assert!(
        box_u.contains('╔') && box_u.contains('╚'),
        "expected unicode box: {box_u:?}"
    );

    let mat_u = eval_str(
        &mut s,
        "block([display2d_unicode: true], printf(false, \"~m\", matrix([a, b, c])))",
    );
    assert!(
        mat_u.contains('┌') && mat_u.contains('┘'),
        "expected unicode matrix delimiters: {mat_u:?}"
    );

    // Multi-pair `declare_index_properties` and stream capture
    let stream_out = eval_str(
        &mut s,
        "block([display2d_unicode: true, S: make_string_output_stream()], \
           declare_index_properties(E, [postsubscript, postsuperscript, presuperscript, presubscript], \
                                    G, [postsubscript, postsuperscript]), \
           with_stdout(S, print(1/2)), \
           get_output_stream_string(S))",
    );
    assert!(
        stream_out.contains('─'),
        "expected captured stdout fraction: {stream_out:?}"
    );
}

#[test]
fn grind_roundtrips_canonical_syntax() {
    let x = Expr::var("x");
    let y = Expr::var("y");
    let cases = vec![
        Expr::add(Expr::mul(x.clone(), y.clone()), Expr::int(1)),
        Expr::sub(x.clone(), Expr::add(y.clone(), Expr::int(2))),
        Expr::div(
            Expr::add(x.clone(), Expr::int(1)),
            Expr::sub(y.clone(), Expr::int(3)),
        ),
        Expr::pow(Expr::add(x.clone(), y.clone()), Expr::int(4)),
        Expr::sin(Expr::mul(Expr::int(2), x.clone())),
        Expr::exp(Expr::neg(Expr::pow(x.clone(), Expr::int(2)))),
        Expr::sqrt(Expr::add(Expr::pow(x.clone(), Expr::int(2)), Expr::int(1))),
        Expr::Ln(Box::new(Expr::add(x.clone(), Expr::int(1)))),
        Expr::Matrix(vec![
            vec![Expr::int(1), x.clone()],
            vec![y.clone(), Expr::int(2)],
        ]),
    ];
    for e in &cases {
        let g = to_grind(e);
        let reparsed =
            parse_maxima(&g).unwrap_or_else(|err| panic!("failed to reparse `{g}`: {err:?}"));
        let g2 = to_grind(&reparsed);
        assert_eq!(g, g2, "grind not idempotent for `{e}`");
    }

    let mut s = Session::new();
    let captured = eval_str(
        &mut s,
        "block([S: make_string_output_stream()], with_stdout(S, grind(x^2 + 1)), get_output_stream_string(S))",
    );
    assert_eq!(captured.trim(), "1+x^2$");
}

#[test]
fn fortran_emits_fixed_form_and_wraps_72_cols() {
    let x = Expr::var("x");
    let e = Expr::Call(
        "eq".to_string(),
        vec![
            Expr::var("y"),
            Expr::add(
                Expr::pow(x.clone(), Expr::int(2)),
                Expr::sin(Expr::mul(Expr::int(2), x.clone())),
            ),
        ],
    );
    let f = to_fortran(&e, 6);
    assert!(f.starts_with("      y = "));
    assert!(f.contains("**"), "expected Fortran `**`: {f}");
    assert!(f.contains("sin("), "expected Fortran `sin`: {f}");
    assert!(
        f.contains("2.0D0"),
        "expected double precision literal: {f}"
    );

    // Long expression wraps at <= 72 columns with `+` continuation in col 6
    let mut big = Expr::var("alpha_1");
    for i in 2..=12 {
        big = Expr::add(
            big,
            Expr::mul(
                Expr::var(&format!("coefficient_{i}")),
                Expr::pow(Expr::var("x"), Expr::int(i)),
            ),
        );
    }
    let wrapped = to_fortran_with_options(&big, 6, false);
    assert!(
        wrapped.contains("     +"),
        "expected col-6 continuation: {wrapped}"
    );
    for line in wrapped.lines() {
        assert!(
            line.len() <= 72,
            "Fortran line exceeded 72 columns ({}): `{line}`",
            line.len()
        );
    }
}

#[test]
fn optimize_extracts_common_subexpressions() {
    let x = Expr::var("x");
    let shared = Expr::sin(Expr::pow(x.clone(), Expr::int(2)));
    let e = Expr::div(
        Expr::add(shared.clone(), Expr::int(1)),
        Expr::sub(shared, Expr::int(1)),
    );
    let opt = optimize_to_block(&e, "%");
    assert!(matches!(opt, Expr::Call(ref n, _) if n == "block"));
    let s = to_grind(&opt);
    assert!(s.contains("%1"), "expected `%1` binding in `{s}`");

    // No shared subexpressions -> unchanged
    let simple = Expr::add(x, Expr::int(1));
    assert_eq!(optimize_to_block(&simple, "%"), simple);

    // Evaluator builtin check
    let mut sess = Session::new();
    let res = eval_str(&mut sess, "optimize((sin(x^2)+1)/(sin(x^2)-1))");
    assert!(
        res.contains("block("),
        "expected block(...) from optimize builtin, got: {res}"
    );
}

#[test]
fn fortran_neg_precedence_and_utf8_wrap_are_sound() {
    let x = Expr::var("x");
    let neg_sq = Expr::pow(Expr::neg(x.clone()), Expr::int(2));
    let f_neg_sq = to_fortran_with_options(&neg_sq, 6, false);
    assert!(
        f_neg_sq.contains("(-x)**2"),
        "expected (-x)**2, got: {f_neg_sq}"
    );

    let inv_sq = Expr::pow(x, Expr::neg(Expr::int(2)));
    let f_inv_sq = to_fortran_with_options(&inv_sq, 6, false);
    assert!(
        f_inv_sq.contains("x**(-2)"),
        "expected x**(-2), got: {f_inv_sq}"
    );

    // Multi-byte UTF-8 variable names crossing column-72 boundary must not panic
    let mut utf8_sum = Expr::var("αβγδεζηθικλμνξοπρ");
    for i in 1..=6 {
        utf8_sum = Expr::add(utf8_sum, Expr::var(&format!("φχψω_{i}")));
    }
    let wrapped = to_fortran_with_options(&utf8_sum, 6, false);
    assert!(!wrapped.is_empty());
}

#[test]
fn grind_roundtrips_special_functions() {
    use sym_core::specfn::SpecialFnKind;
    let cases = vec![
        Expr::SpecialFn(SpecialFnKind::BesselJ, vec![Expr::int(0), Expr::var("x")]),
        Expr::SpecialFn(
            SpecialFnKind::GammaIncomplete,
            vec![Expr::var("a"), Expr::var("z")],
        ),
    ];
    for e in &cases {
        let g = to_grind(e);
        assert!(
            g.contains("bessel_j") || g.contains("gamma_incomplete"),
            "expected canonical Maxima special fn name in `{g}`"
        );
        let reparsed =
            parse_maxima(&g).unwrap_or_else(|err| panic!("failed to reparse `{g}`: {err:?}"));
        assert_eq!(to_grind(&reparsed), g, "grind roundtrip mismatch for `{g}`");
    }
}

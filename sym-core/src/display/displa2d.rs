//! 2D ASCII and Unicode box-layout pretty-printer mirroring Maxima `src/displa.lisp`.

use std::collections::BTreeMap;

use num_traits::{One, Signed};

use crate::expr::Expr;

/// A rectangular 2D character box with a horizontal math baseline row (0-indexed from top).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Box2D {
    pub lines: Vec<String>,
    pub width: usize,
    pub height: usize,
    pub baseline: usize,
}

impl Box2D {
    pub fn empty() -> Self {
        Self {
            lines: vec![String::new()],
            width: 0,
            height: 1,
            baseline: 0,
        }
    }

    pub fn text(s: &str) -> Self {
        let lines: Vec<String> = if s.is_empty() {
            vec![String::new()]
        } else {
            s.lines().map(str::to_string).collect()
        };
        let width = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0);
        let height = lines.len().max(1);
        let baseline = height.saturating_sub(1) / 2;
        Self {
            lines,
            width,
            height,
            baseline,
        }
    }

    pub fn padded_lines(
        &self,
        top_pad: usize,
        bottom_pad: usize,
        target_width: usize,
    ) -> Vec<String> {
        let w = self.width.max(target_width);
        let blank = " ".repeat(w);
        let mut out = Vec::with_capacity(top_pad + self.height + bottom_pad);
        for _ in 0..top_pad {
            out.push(blank.clone());
        }
        for l in &self.lines {
            let lw = l.chars().count();
            if lw < w {
                out.push(format!("{l}{}", " ".repeat(w - lw)));
            } else {
                out.push(l.clone());
            }
        }
        for _ in 0..bottom_pad {
            out.push(blank.clone());
        }
        out
    }

    pub fn render(&self) -> String {
        let mut out = String::new();
        for (i, line) in self.lines.iter().enumerate() {
            let trimmed = line.trim_end();
            out.push_str(trimmed);
            if i + 1 < self.lines.len() {
                out.push('\n');
            }
        }
        out
    }
}

/// Big operator kinds supported by [`big_op`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BigOp {
    Sum,
    Lsum,
    Product,
    Integrate,
    Limit,
    Abs,
    Box,
    Sqrt,
}

/// Horizontally concatenate boxes aligned along their shared math baseline.
pub fn hcat(boxes: &[Box2D]) -> Box2D {
    if boxes.is_empty() {
        return Box2D::empty();
    }
    let max_above = boxes.iter().map(|b| b.baseline).max().unwrap_or(0);
    let max_below = boxes
        .iter()
        .map(|b| b.height.saturating_sub(b.baseline + 1))
        .max()
        .unwrap_or(0);
    let height = max_above + 1 + max_below;
    let mut lines = vec![String::new(); height];
    let mut total_w = 0usize;
    for b in boxes {
        if crate::cancel::is_cancelled() {
            break;
        }
        let top_pad = max_above.saturating_sub(b.baseline);
        let bot_pad = max_below.saturating_sub(b.height.saturating_sub(b.baseline + 1));
        let padded = b.padded_lines(top_pad, bot_pad, b.width);
        for (row, seg) in padded.into_iter().enumerate() {
            if let Some(dst) = lines.get_mut(row) {
                dst.push_str(&seg);
            }
        }
        total_w += b.width;
    }
    Box2D {
        lines,
        width: total_w,
        height,
        baseline: max_above,
    }
}

fn center_line(s: &str, width: usize) -> String {
    let sw = s.chars().count();
    if sw >= width {
        return s.to_string();
    }
    let left = (width - sw) / 2;
    let right = width - sw - left;
    format!("{}{s}{}", " ".repeat(left), " ".repeat(right))
}

fn center_box(b: &Box2D, width: usize) -> Vec<String> {
    let w = b.width.max(width);
    let left = (w - b.width) / 2;
    let lpad = " ".repeat(left);
    b.lines
        .iter()
        .map(|l| {
            let lw = l.chars().count();
            let rpad = " ".repeat(w.saturating_sub(left + lw));
            format!("{lpad}{l}{rpad}")
        })
        .collect()
}

/// Vertical fraction box with Unicode `─` (U+2500) or ASCII `-` bar.
pub fn vfrac(num: Box2D, den: Box2D, unicode: bool) -> Box2D {
    let width = num.width.max(den.width).max(1);
    let bar_ch = if unicode { '─' } else { '-' };
    let bar: String = std::iter::repeat_n(bar_ch, width).collect();
    let mut lines = center_box(&num, width);
    let baseline = lines.len();
    lines.push(bar);
    lines.extend(center_box(&den, width));
    let height = lines.len();
    Box2D {
        lines,
        width,
        height,
        baseline,
    }
}

/// Wrap a box in left/right delimiters using multi-line Unicode brackets when tall.
pub fn delimit(inner: Box2D, left: char, right: char, unicode: bool) -> Box2D {
    if inner.height <= 1 {
        let mut l = left.to_string();
        let mut r = right.to_string();
        if inner.height == 0 {
            l.push(right);
            return Box2D::text(&l);
        }
        let body = inner.lines.first().map(String::as_str).unwrap_or("");
        l.push_str(body);
        l.push_str(&r);
        r.clear();
        return Box2D {
            width: l.chars().count(),
            height: 1,
            baseline: 0,
            lines: vec![l],
        };
    }
    let h = inner.height;
    let (lt, lm, lb, rt, rm, rb) = if unicode {
        match (left, right) {
            ('[', ']') => ('┌', '│', '└', '┐', '│', '┘'),
            ('(', ')') => ('⎛', '⎜', '⎝', '⎞', '⎟', '⎠'),
            ('|', '|') => ('│', '│', '│', '│', '│', '│'),
            _ => (left, left, left, right, right, right),
        }
    } else {
        (left, left, left, right, right, right)
    };
    let mut lines = Vec::with_capacity(h);
    for (i, row) in inner.lines.iter().enumerate() {
        let (lc, rc) = if i == 0 {
            (lt, rt)
        } else if i + 1 == h {
            (lb, rb)
        } else {
            (lm, rm)
        };
        let rw = row.chars().count();
        let pad = " ".repeat(inner.width.saturating_sub(rw));
        lines.push(format!("{lc}{row}{pad}{rc}"));
    }
    Box2D {
        lines,
        width: inner.width + 2,
        height: h,
        baseline: inner.baseline,
    }
}

/// Attach optional pre-/post-subscripts and superscripts to `base`.
pub fn script_box(
    base: Box2D,
    sub: Option<Box2D>,
    sup: Option<Box2D>,
    presub: Option<Box2D>,
    presup: Option<Box2D>,
) -> Box2D {
    let pre_w = presub
        .as_ref()
        .map_or(0, |b| b.width)
        .max(presup.as_ref().map_or(0, |b| b.width));
    let post_w = sub
        .as_ref()
        .map_or(0, |b| b.width)
        .max(sup.as_ref().map_or(0, |b| b.width));
    let sup_h = presup
        .as_ref()
        .map_or(0, |b| b.height)
        .max(sup.as_ref().map_or(0, |b| b.height));
    let sub_h = presub
        .as_ref()
        .map_or(0, |b| b.height)
        .max(sub.as_ref().map_or(0, |b| b.height));
    let width = pre_w + base.width + post_w;
    let height = sup_h + base.height + sub_h;
    let mut lines = Vec::with_capacity(height);

    let right_align = |b: Option<&Box2D>, w: usize, total_h: usize, align_bottom: bool| {
        let mut rows = vec![" ".repeat(w); total_h];
        if let Some(bx) = b {
            let offset = if align_bottom {
                total_h.saturating_sub(bx.height)
            } else {
                0
            };
            for (i, line) in bx.lines.iter().enumerate() {
                let lw = line.chars().count();
                let lpad = " ".repeat(w.saturating_sub(lw));
                if let Some(dst) = rows.get_mut(offset + i) {
                    *dst = format!("{lpad}{line}");
                }
            }
        }
        rows
    };
    let left_align = |b: Option<&Box2D>, w: usize, total_h: usize, align_bottom: bool| {
        let mut rows = vec![" ".repeat(w); total_h];
        if let Some(bx) = b {
            let offset = if align_bottom {
                total_h.saturating_sub(bx.height)
            } else {
                0
            };
            for (i, line) in bx.lines.iter().enumerate() {
                let lw = line.chars().count();
                let rpad = " ".repeat(w.saturating_sub(lw));
                if let Some(dst) = rows.get_mut(offset + i) {
                    *dst = format!("{line}{rpad}");
                }
            }
        }
        rows
    };

    if sup_h > 0 {
        let pl = right_align(presup.as_ref(), pre_w, sup_h, true);
        let pr = left_align(sup.as_ref(), post_w, sup_h, true);
        let mid = " ".repeat(base.width);
        for (a, c) in pl.into_iter().zip(pr) {
            lines.push(format!("{a}{mid}{c}"));
        }
    }
    let lblank = " ".repeat(pre_w);
    let rblank = " ".repeat(post_w);
    for l in &base.lines {
        let lw = l.chars().count();
        lines.push(format!(
            "{lblank}{l}{}{rblank}",
            " ".repeat(base.width.saturating_sub(lw))
        ));
    }
    if sub_h > 0 {
        let pl = right_align(presub.as_ref(), pre_w, sub_h, false);
        let pr = left_align(sub.as_ref(), post_w, sub_h, false);
        let mid = " ".repeat(base.width);
        for (a, c) in pl.into_iter().zip(pr) {
            lines.push(format!("{a}{mid}{c}"));
        }
    }
    Box2D {
        lines,
        width,
        height,
        baseline: sup_h + base.baseline,
    }
}

/// Build a big-operator box (sum, lsum, product, integrate, limit, abs, box, sqrt).
pub fn big_op(
    kind: BigOp,
    body: Box2D,
    lower: Box2D,
    upper: Option<Box2D>,
    unicode: bool,
) -> Box2D {
    match kind {
        BigOp::Abs => delimit(body, '|', '|', unicode),
        BigOp::Box => {
            let label = lower.lines.first().map(String::as_str).unwrap_or("");
            let inner_w = body.width.max(1);
            let (tl, tr, bl, br, h, v) = if unicode {
                ('╔', '╗', '╚', '╝', '═', '║')
            } else {
                ('"', '"', '"', '"', '"', '"')
            };
            let top = if label.is_empty() {
                format!(
                    "{tl}{}{tr}",
                    std::iter::repeat_n(h, inner_w).collect::<String>()
                )
            } else {
                let lw = label.chars().count();
                let target = inner_w + 2;
                if lw >= target {
                    label.to_string()
                } else {
                    let rem = target - lw - 1;
                    format!(
                        "{label}{}{tr}",
                        std::iter::repeat_n(h, rem).collect::<String>()
                    )
                }
            };
            let bot = format!(
                "{bl}{}{br}",
                std::iter::repeat_n(h, inner_w).collect::<String>()
            );
            let mut lines = vec![top];
            for l in &body.lines {
                let lw = l.chars().count();
                lines.push(format!(
                    "{v}{l}{}{v}",
                    " ".repeat(inner_w.saturating_sub(lw))
                ));
            }
            lines.push(bot);
            Box2D {
                width: inner_w + 2,
                height: lines.len(),
                baseline: 1 + body.baseline,
                lines,
            }
        }
        BigOp::Sqrt => {
            if body.height <= 1 {
                let txt = body.lines.first().map(String::as_str).unwrap_or("");
                if unicode {
                    let bar: String = std::iter::repeat_n('─', txt.chars().count()).collect();
                    return Box2D {
                        lines: vec![format!("  {bar}"), format!("√ {txt}")],
                        width: txt.chars().count() + 2,
                        height: 2,
                        baseline: 1,
                    };
                }
                return Box2D::text(&format!("sqrt({txt})"));
            }
            let top_bar: String = if unicode {
                std::iter::repeat_n('─', body.width).collect()
            } else {
                std::iter::repeat_n('_', body.width).collect()
            };
            let mut lines = vec![format!("  {top_bar}")];
            for (i, l) in body.lines.iter().enumerate() {
                let lead = if i + 1 == body.height {
                    if unicode { "╲│" } else { "\\|" }
                } else if unicode {
                    " │"
                } else {
                    " |"
                };
                let lw = l.chars().count();
                lines.push(format!(
                    "{lead}{l}{}",
                    " ".repeat(body.width.saturating_sub(lw))
                ));
            }
            Box2D {
                width: body.width + 2,
                height: lines.len(),
                baseline: 1 + body.baseline,
                lines,
            }
        }
        BigOp::Sum | BigOp::Lsum => {
            let sym: Vec<&str> = if unicode {
                vec!["____", "╲", " ⟩", "╱", "‾‾‾‾"]
            } else {
                vec!["====", "\\", " >", "/", "===="]
            };
            let op_w = sym
                .iter()
                .map(|s| s.chars().count())
                .max()
                .unwrap_or(4)
                .max(lower.width)
                .max(upper.as_ref().map_or(0, |u| u.width));
            let mut lines = Vec::new();
            if let Some(up) = upper {
                let pad_left = if up.width <= 1 { 1 } else { 0 };
                for l in &up.lines {
                    let lw = l.chars().count();
                    let rpad = op_w.saturating_sub(pad_left + lw);
                    lines.push(format!("{}{l}{}", " ".repeat(pad_left), " ".repeat(rpad)));
                }
            }
            let baseline = lines.len() + 2;
            for s in &sym {
                let sw = s.chars().count();
                lines.push(format!("{s}{}", " ".repeat(op_w.saturating_sub(sw))));
            }
            for l in &lower.lines {
                let lw = l.chars().count();
                lines.push(format!("{l}{}", " ".repeat(op_w.saturating_sub(lw))));
            }
            let op_box = Box2D {
                height: lines.len(),
                width: op_w,
                baseline,
                lines,
            };
            hcat(&[op_box, Box2D::text(" "), body])
        }
        BigOp::Product => {
            let sym: Vec<&str> = if unicode {
                vec!["─┬───┬─", " │   │", " │   │", " │   │"]
            } else {
                vec!["=======", " |   |", " |   |", " |   |"]
            };
            let sym_w = 7usize;
            let op_w = sym_w
                .max(lower.width + 1)
                .max(upper.as_ref().map_or(0, |u| u.width + 2));
            let mut lines = Vec::new();
            if let Some(up) = upper {
                let pad_left = if up.width <= 1 { 3 } else { 2 };
                for l in &up.lines {
                    let lw = l.chars().count();
                    let rpad = op_w.saturating_sub(pad_left + lw);
                    lines.push(format!("{}{l}{}", " ".repeat(pad_left), " ".repeat(rpad)));
                }
            }
            let baseline = lines.len() + 2;
            for s in &sym {
                let sw = s.chars().count();
                lines.push(format!("{s}{}", " ".repeat(op_w.saturating_sub(sw))));
            }
            for l in &lower.lines {
                let lw = l.chars().count();
                lines.push(format!(" {l}{}", " ".repeat(op_w.saturating_sub(1 + lw))));
            }
            let op_box = Box2D {
                height: lines.len(),
                width: op_w,
                baseline,
                lines,
            };
            hcat(&[op_box, body])
        }
        BigOp::Integrate => {
            let has_bounds = upper.is_some();
            let sym: Vec<&str> = if unicode {
                vec!["⌠", "⎮", "⎮", "⎮", "⌡"]
            } else {
                vec!["/", "|", "|", "|", "/"]
            };
            let mut lines = Vec::new();
            let up_pad = 1usize;
            let op_w = 1usize
                .max(if has_bounds { lower.width + 1 } else { 0 })
                .max(upper.as_ref().map_or(0, |u| u.width + up_pad));
            if let Some(up) = upper {
                for l in &up.lines {
                    let lw = l.chars().count();
                    lines.push(format!(
                        " {l}{}",
                        " ".repeat(op_w.saturating_sub(up_pad + lw))
                    ));
                }
            }
            let baseline = lines.len() + 2;
            for s in &sym {
                lines.push(format!("{s}{}", " ".repeat(op_w.saturating_sub(1))));
            }
            if has_bounds {
                for l in &lower.lines {
                    let lw = l.chars().count();
                    lines.push(format!(" {l}{}", " ".repeat(op_w.saturating_sub(1 + lw))));
                }
            }
            let op_box = Box2D {
                height: lines.len(),
                width: op_w,
                baseline,
                lines,
            };
            hcat(&[op_box, Box2D::text(" "), body])
        }
        BigOp::Limit => {
            let mut lines = vec![center_line("lim", lower.width.max(3))];
            lines.extend(center_box(&lower, lower.width.max(3)));
            let op_w = lines.iter().map(|l| l.chars().count()).max().unwrap_or(3);
            let op_box = Box2D {
                height: lines.len(),
                width: op_w,
                baseline: 0,
                lines,
            };
            hcat(&[op_box, Box2D::text(" "), body])
        }
    }
}

/// Format a matrix of boxes into a delimited 2D grid.
pub fn matrix_box(rows: &[Vec<Box2D>], unicode: bool) -> Box2D {
    if rows.is_empty() {
        return Box2D::text("[]");
    }
    let ncols = rows.iter().map(Vec::len).max().unwrap_or(0);
    let mut col_widths = vec![0usize; ncols];
    for r in rows {
        for (j, cell) in r.iter().enumerate() {
            if let Some(cw) = col_widths.get_mut(j) {
                *cw = (*cw).max(cell.width);
            }
        }
    }
    let mut all_lines = Vec::new();
    for (ri, r) in rows.iter().enumerate() {
        let max_above = r.iter().map(|c| c.baseline).max().unwrap_or(0);
        let max_below = r
            .iter()
            .map(|c| c.height.saturating_sub(c.baseline + 1))
            .max()
            .unwrap_or(0);
        let row_h = max_above + 1 + max_below;
        let mut row_lines = vec![String::from(" "); row_h];
        for (j, &cw) in col_widths.iter().enumerate() {
            let cell = r.get(j).cloned().unwrap_or_else(Box2D::empty);
            let top_pad = max_above.saturating_sub(cell.baseline);
            let bot_pad = max_below.saturating_sub(cell.height.saturating_sub(cell.baseline + 1));
            let left_pad = (cw.saturating_sub(cell.width)) / 2;
            let padded = cell.padded_lines(top_pad, bot_pad, cell.width);
            for (k, seg) in padded.into_iter().enumerate() {
                if let Some(dst) = row_lines.get_mut(k) {
                    dst.push_str(&" ".repeat(left_pad));
                    dst.push_str(&seg);
                    dst.push_str(&" ".repeat(cw.saturating_sub(left_pad + cell.width)));
                    if j + 1 < ncols {
                        dst.push_str("  ");
                    } else {
                        dst.push(' ');
                    }
                }
            }
        }
        all_lines.extend(row_lines);
        if ri + 1 < rows.len() && rows.len() > 1 {
            let total_w = all_lines.first().map_or(0, |l| l.chars().count());
            all_lines.push(" ".repeat(total_w));
        }
    }
    let inner_w = all_lines
        .iter()
        .map(|l| l.chars().count())
        .max()
        .unwrap_or(0);
    if unicode {
        let mut lines = Vec::with_capacity(all_lines.len() + 2);
        let pad = " ".repeat(inner_w);
        lines.push(format!("┌{pad}┐"));
        for row in all_lines {
            let rw = row.chars().count();
            let rpad = " ".repeat(inner_w.saturating_sub(rw));
            lines.push(format!("│{row}{rpad}│"));
        }
        lines.push(format!("└{pad}┘"));
        let height = lines.len();
        return Box2D {
            lines,
            width: inner_w + 2,
            height,
            baseline: height.saturating_sub(1) / 2,
        };
    }
    let width = inner_w;
    let height = all_lines.len().max(1);
    let inner = Box2D {
        lines: all_lines,
        width,
        height,
        baseline: height.saturating_sub(1) / 2,
    };
    delimit(inner, '[', ']', false)
}

/// Render an [`Expr`] to a 2D ASCII or Unicode string.
pub fn render_2d(
    expr: &Expr,
    unicode: bool,
    linel: usize,
    index_properties: &BTreeMap<String, Vec<String>>,
) -> String {
    let b = layout_expr(expr, 0, unicode, index_properties);
    let mut s = b.render();
    let _ = linel;
    if !s.ends_with('\n') {
        s.push('\n');
    }
    s
}

/// Flatten a left/right-nested `Add`/`Sub` tree into `(sign, term)` pairs.
fn flatten_add(expr: &Expr, neg: bool, out: &mut Vec<(bool, Expr)>) {
    match expr {
        Expr::Add(a, b) => {
            flatten_add(a, neg, out);
            flatten_add(b, neg, out);
        }
        Expr::Sub(a, b) => {
            flatten_add(a, neg, out);
            flatten_add(b, !neg, out);
        }
        Expr::Neg(inner) => flatten_add(inner, !neg, out),
        Expr::Const(r) if r.is_negative() => {
            out.push((!neg, Expr::Const(-r.clone())));
        }
        Expr::Mul(a, b) => {
            if let Expr::Const(r) = a.as_ref()
                && r.is_negative()
            {
                let pos = if -r.clone() == num_rational::BigRational::from_integer(1.into()) {
                    (**b).clone()
                } else {
                    Expr::mul(Expr::Const(-r.clone()), (**b).clone())
                };
                out.push((!neg, pos));
            } else {
                out.push((neg, expr.clone()));
            }
        }
        other => out.push((neg, other.clone())),
    }
}

/// Rank for `nformat` display order of additive terms (`powerdisp: false` puts constants last).
fn add_term_rank(expr: &Expr) -> (u8, i64, String) {
    match expr {
        Expr::Const(r) => (0, 0, r.to_string()),
        Expr::Pi | Expr::E => (1, 0, format!("{expr}")),
        #[cfg(feature = "complex")]
        Expr::I => (1, 0, "%i".to_string()),
        Expr::Pow(base, exp) => {
            let deg = match exp.as_ref() {
                Expr::Const(r) if r.denom().is_one() => {
                    r.numer().to_string().parse::<i64>().unwrap_or(1)
                }
                _ => 2,
            };
            (3, deg, format!("{base}"))
        }
        Expr::Div(_, _) => (2, 1, format!("{expr}")),
        Expr::Mul(a, b) => {
            let ra = add_term_rank(a);
            let rb = add_term_rank(b);
            if (ra.0, ra.1, &ra.2) >= (rb.0, rb.1, &rb.2) {
                ra
            } else {
                rb
            }
        }
        Expr::Var(s) => (3, 1, s.clone()),
        Expr::Sum(_, _, _, _) => (4, 1, format!("{expr}")),
        Expr::Call(n, _) if matches!(n.as_str(), "sum" | "lsum" | "product" | "integrate") => {
            (4, 1, format!("{expr}"))
        }
        other => (3, 1, format!("{other}")),
    }
}

/// Format an [`Expr`] to a [`Box2D`] tree honoring `powerdisp`.
pub fn layout_expr_opts(
    expr: &Expr,
    parent_prec: u8,
    unicode: bool,
    powerdisp: bool,
    index_properties: &BTreeMap<String, Vec<String>>,
) -> Box2D {
    if crate::cancel::is_cancelled() {
        return Box2D::text("...");
    }
    match expr {
        Expr::Add(_, _) | Expr::Sub(_, _) => {
            let mut terms = Vec::new();
            flatten_add(expr, false, &mut terms);
            if !powerdisp {
                // Keep Maxima's `1 - x` convention when the leading term would be negative and a positive term exists.
                let all_simple_diff = terms.len() == 2
                    && ((terms[0].0 && !terms[1].0) || (!terms[0].0 && terms[1].0))
                    && terms.iter().any(|(n, _)| !*n)
                    && terms
                        .iter()
                        .all(|(_, e)| matches!(e, Expr::Const(_) | Expr::Var(_)));
                if all_simple_diff {
                    terms.sort_by_key(|(is_neg, _)| *is_neg);
                } else {
                    terms.sort_by(|(_, a), (_, b)| {
                        let ra = add_term_rank(a);
                        let rb = add_term_rank(b);
                        rb.0.cmp(&ra.0)
                            .then_with(|| rb.1.cmp(&ra.1))
                            .then_with(|| rb.2.cmp(&ra.2))
                    });
                }
            }
            let mut parts = Vec::new();
            for (i, (is_neg, t)) in terms.into_iter().enumerate() {
                let tb = layout_expr_opts(&t, 1, unicode, powerdisp, index_properties);
                if i == 0 {
                    if is_neg {
                        parts.push(Box2D::text("- "));
                    }
                    parts.push(tb);
                } else if is_neg {
                    parts.push(Box2D::text(" - "));
                    parts.push(tb);
                } else {
                    parts.push(Box2D::text(" + "));
                    parts.push(tb);
                }
            }
            let res = hcat(&parts);
            if parent_prec > 1 {
                delimit(res, '(', ')', false)
            } else {
                res
            }
        }
        Expr::Pow(a, b) => {
            let base = match a.as_ref() {
                Expr::Neg(inner) => delimit(
                    hcat(&[
                        Box2D::text("- "),
                        layout_expr_opts(inner, 3, unicode, powerdisp, index_properties),
                    ]),
                    '(',
                    ')',
                    false,
                ),
                Expr::Const(r) if r.is_negative() => delimit(
                    hcat(&[
                        Box2D::text("- "),
                        layout_expr_opts(
                            &Expr::Const(-r.clone()),
                            3,
                            unicode,
                            powerdisp,
                            index_properties,
                        ),
                    ]),
                    '(',
                    ')',
                    false,
                ),
                _ => layout_expr_opts(a, 4, unicode, powerdisp, index_properties),
            };
            let exp = layout_expr_opts(b, 0, unicode, powerdisp, index_properties);
            script_box(base, None, Some(exp), None, None)
        }
        Expr::Div(a, b) => vfrac(
            layout_expr_opts(a, 0, unicode, powerdisp, index_properties),
            layout_expr_opts(b, 0, unicode, powerdisp, index_properties),
            unicode,
        ),
        Expr::Mul(a, b) => {
            let left = layout_expr_opts(a, 2, unicode, powerdisp, index_properties);
            let right = layout_expr_opts(b, 2, unicode, powerdisp, index_properties);
            let res = hcat(&[left, Box2D::text(" "), right]);
            if parent_prec > 2 {
                delimit(res, '(', ')', false)
            } else {
                res
            }
        }
        Expr::Neg(a) => match a.as_ref() {
            Expr::Div(n, d) => hcat(&[
                Box2D::text("- "),
                vfrac(
                    layout_expr_opts(n, 0, unicode, powerdisp, index_properties),
                    layout_expr_opts(d, 0, unicode, powerdisp, index_properties),
                    unicode,
                ),
            ]),
            _ => hcat(&[
                Box2D::text("- "),
                layout_expr_opts(a, 3, unicode, powerdisp, index_properties),
            ]),
        },
        Expr::Sum(body, var, lo, hi) => big_op(
            BigOp::Sum,
            layout_expr_opts(body, 0, unicode, powerdisp, index_properties),
            hcat(&[
                layout_expr_opts(var, 0, unicode, powerdisp, index_properties),
                Box2D::text(" = "),
                layout_expr_opts(lo, 0, unicode, powerdisp, index_properties),
            ]),
            Some(layout_expr_opts(
                hi,
                0,
                unicode,
                powerdisp,
                index_properties,
            )),
            unicode,
        ),
        Expr::Call(name, args) if name == "sum" && args.len() == 4 => big_op(
            BigOp::Sum,
            layout_expr_opts(&args[0], 0, unicode, powerdisp, index_properties),
            hcat(&[
                layout_expr_opts(&args[1], 0, unicode, powerdisp, index_properties),
                Box2D::text(" = "),
                layout_expr_opts(&args[2], 0, unicode, powerdisp, index_properties),
            ]),
            Some(layout_expr_opts(
                &args[3],
                0,
                unicode,
                powerdisp,
                index_properties,
            )),
            unicode,
        ),
        Expr::Call(name, args) if name == "lsum" && args.len() == 3 => big_op(
            BigOp::Lsum,
            layout_expr_opts(&args[0], 0, unicode, powerdisp, index_properties),
            hcat(&[
                layout_expr_opts(&args[1], 0, unicode, powerdisp, index_properties),
                Box2D::text(" in "),
                layout_expr_opts(&args[2], 0, unicode, powerdisp, index_properties),
            ]),
            None,
            unicode,
        ),
        Expr::Call(name, args) if name == "product" && args.len() == 4 => big_op(
            BigOp::Product,
            layout_expr_opts(&args[0], 0, unicode, powerdisp, index_properties),
            hcat(&[
                layout_expr_opts(&args[1], 0, unicode, powerdisp, index_properties),
                Box2D::text(" = "),
                layout_expr_opts(&args[2], 0, unicode, powerdisp, index_properties),
            ]),
            Some(layout_expr_opts(
                &args[3],
                0,
                unicode,
                powerdisp,
                index_properties,
            )),
            unicode,
        ),
        Expr::Call(name, args) if name == "box" && args.len() == 1 => big_op(
            BigOp::Box,
            layout_expr_opts(&args[0], 0, unicode, powerdisp, index_properties),
            Box2D::empty(),
            None,
            unicode,
        ),
        Expr::Call(name, args) if name == "box" && args.len() == 2 => big_op(
            BigOp::Box,
            layout_expr_opts(&args[0], 0, unicode, powerdisp, index_properties),
            layout_expr_opts(&args[1], 0, unicode, powerdisp, index_properties),
            None,
            unicode,
        ),
        Expr::Derivative(body, var) => {
            // Coalesce nested `Derivative(Derivative(f, x), y)` into a single partial derivative.
            let mut inner = body.as_ref();
            let mut vars: Vec<Expr> = vec![var.as_ref().clone()];
            while let Expr::Derivative(b, v) = inner {
                vars.push(v.as_ref().clone());
                inner = b.as_ref();
            }
            vars.reverse();
            let mut counts: Vec<(Expr, usize)> = Vec::new();
            for v in vars {
                if let Some((_, c)) = counts.iter_mut().find(|(ev, _)| ev == &v) {
                    *c += 1;
                } else {
                    counts.push((v, 1));
                }
            }
            let total: usize = counts.iter().map(|(_, c)| *c).sum();
            let is_partial = counts.len() > 1;
            let pairs: Vec<(Box2D, Box2D, bool)> = counts
                .iter()
                .map(|(v, c)| {
                    (
                        layout_expr_opts(v, 0, unicode, powerdisp, index_properties),
                        Box2D::text(&c.to_string()),
                        *c == 1,
                    )
                })
                .collect();
            let body_is_symbol = matches!(inner, Expr::Var(_));
            let body_box = if let Expr::Call(fname, fargs) = inner
                && let Some(bidx) = fname.find('[')
                && let Some(inner_sub) = fname[bidx + 1..].strip_suffix(']')
            {
                let base = &fname[..bidx];
                let sub_box = format_nested_subscript_str(inner_sub);
                let head = format_subscripted(base, &[sub_box], index_properties);
                let mut arg_inner = Vec::new();
                for (i, a) in fargs.iter().enumerate() {
                    if i > 0 {
                        arg_inner.push(Box2D::text(", "));
                    }
                    arg_inner.push(layout_expr_opts(a, 0, unicode, powerdisp, index_properties));
                }
                hcat(&[head, baseline_delimit(hcat(&arg_inner), '(', ')')])
            } else {
                layout_expr_opts(inner, 0, unicode, powerdisp, index_properties)
            };
            let tot_box = if total > 1 {
                Some(Box2D::text(&total.to_string()))
            } else {
                None
            };
            diff_box(
                body_box,
                body_is_symbol,
                &pairs,
                is_partial,
                tot_box,
                unicode,
            )
        }
        Expr::Abs(a) => big_op(
            BigOp::Abs,
            layout_expr_opts(a, 0, unicode, powerdisp, index_properties),
            Box2D::empty(),
            None,
            unicode,
        ),
        Expr::Sin(a) => fn_box_opts(
            "sin",
            std::slice::from_ref(a.as_ref()),
            unicode,
            powerdisp,
            index_properties,
        ),
        Expr::Cos(a) => fn_box_opts(
            "cos",
            std::slice::from_ref(a.as_ref()),
            unicode,
            powerdisp,
            index_properties,
        ),
        Expr::Tan(a) => fn_box_opts(
            "tan",
            std::slice::from_ref(a.as_ref()),
            unicode,
            powerdisp,
            index_properties,
        ),
        Expr::Sinh(a) => fn_box_opts(
            "sinh",
            std::slice::from_ref(a.as_ref()),
            unicode,
            powerdisp,
            index_properties,
        ),
        Expr::Cosh(a) => fn_box_opts(
            "cosh",
            std::slice::from_ref(a.as_ref()),
            unicode,
            powerdisp,
            index_properties,
        ),
        Expr::Tanh(a) => fn_box_opts(
            "tanh",
            std::slice::from_ref(a.as_ref()),
            unicode,
            powerdisp,
            index_properties,
        ),
        Expr::Asin(a) => fn_box_opts(
            "asin",
            std::slice::from_ref(a.as_ref()),
            unicode,
            powerdisp,
            index_properties,
        ),
        Expr::Acos(a) => fn_box_opts(
            "acos",
            std::slice::from_ref(a.as_ref()),
            unicode,
            powerdisp,
            index_properties,
        ),
        Expr::Atan(a) => fn_box_opts(
            "atan",
            std::slice::from_ref(a.as_ref()),
            unicode,
            powerdisp,
            index_properties,
        ),
        Expr::Ln(a) => fn_box_opts(
            "log",
            std::slice::from_ref(a.as_ref()),
            unicode,
            powerdisp,
            index_properties,
        ),
        _ => layout_expr(expr, parent_prec, unicode, index_properties),
    }
}

fn format_nested_subscript_str(s: &str) -> Box2D {
    if let Some(bidx) = s.find('[')
        && let Some(rest) = s[bidx + 1..].strip_suffix(']')
    {
        let base = &s[..bidx];
        let sub = format_nested_subscript_str(rest);
        return script_box(Box2D::text(base), Some(sub), None, None, None);
    }
    Box2D::text(s)
}

fn fn_box_opts(
    name: &str,
    args: &[Expr],
    unicode: bool,
    powerdisp: bool,
    index_properties: &BTreeMap<String, Vec<String>>,
) -> Box2D {
    let mut inner = Vec::new();
    for (i, a) in args.iter().enumerate() {
        if i > 0 {
            inner.push(Box2D::text(", "));
        }
        inner.push(layout_expr_opts(a, 0, unicode, powerdisp, index_properties));
    }
    hcat(&[Box2D::text(name), baseline_delimit(hcat(&inner), '(', ')')])
}

/// Layout an [`Expr`] into a [`Box2D`] tree.
pub fn layout_expr(
    expr: &Expr,
    parent_prec: u8,
    unicode: bool,
    index_properties: &BTreeMap<String, Vec<String>>,
) -> Box2D {
    if crate::cancel::is_cancelled() {
        return Box2D::text("...");
    }
    match expr {
        Expr::Var(name) => Box2D::text(name),
        Expr::Pi => Box2D::text(if unicode { "π" } else { "%pi" }),
        Expr::E => Box2D::text("%e"),
        #[cfg(feature = "complex")]
        Expr::I => Box2D::text("%i"),
        #[cfg(feature = "bfloat")]
        Expr::Bfloat(bf) => Box2D::text(&bf.to_maxima_string()),
        Expr::Const(r) => {
            if r.denom().is_one() {
                Box2D::text(&r.numer().to_string())
            } else {
                vfrac(
                    Box2D::text(&r.numer().abs().to_string()),
                    Box2D::text(&r.denom().to_string()),
                    unicode,
                )
            }
        }
        Expr::Add(a, b) => {
            let left = layout_expr(a, 1, unicode, index_properties);
            let (op, right) = match b.as_ref() {
                Expr::Neg(inner) => (" - ", layout_expr(inner, 2, unicode, index_properties)),
                _ => (" + ", layout_expr(b, 1, unicode, index_properties)),
            };
            let res = hcat(&[left, Box2D::text(op), right]);
            if parent_prec > 1 {
                delimit(res, '(', ')', unicode)
            } else {
                res
            }
        }
        Expr::Sub(a, b) => {
            let left = layout_expr(a, 1, unicode, index_properties);
            let right = layout_expr(b, 2, unicode, index_properties);
            let res = hcat(&[left, Box2D::text(" - "), right]);
            if parent_prec > 1 {
                delimit(res, '(', ')', unicode)
            } else {
                res
            }
        }
        Expr::Mul(a, b) => {
            let left = layout_expr(a, 2, unicode, index_properties);
            let right = layout_expr(b, 2, unicode, index_properties);
            let res = hcat(&[left, Box2D::text(" "), right]);
            if parent_prec > 2 {
                delimit(res, '(', ')', unicode)
            } else {
                res
            }
        }
        Expr::Div(a, b) => vfrac(
            layout_expr(a, 0, unicode, index_properties),
            layout_expr(b, 0, unicode, index_properties),
            unicode,
        ),
        Expr::Neg(a) => {
            let inner = layout_expr(a, 3, unicode, index_properties);
            hcat(&[Box2D::text("- "), inner])
        }
        Expr::Pow(a, b) => {
            let base = layout_expr(a, 4, unicode, index_properties);
            let exp = layout_expr(b, 0, unicode, index_properties);
            script_box(base, None, Some(exp), None, None)
        }
        Expr::Sqrt(a) => big_op(
            BigOp::Sqrt,
            layout_expr(a, 0, unicode, index_properties),
            Box2D::empty(),
            None,
            unicode,
        ),
        Expr::Abs(a) => big_op(
            BigOp::Abs,
            layout_expr(a, 0, unicode, index_properties),
            Box2D::empty(),
            None,
            unicode,
        ),
        Expr::Sin(a) => fn_box(
            "sin",
            std::slice::from_ref(a.as_ref()),
            unicode,
            index_properties,
        ),
        Expr::Cos(a) => fn_box(
            "cos",
            std::slice::from_ref(a.as_ref()),
            unicode,
            index_properties,
        ),
        Expr::Tan(a) => fn_box(
            "tan",
            std::slice::from_ref(a.as_ref()),
            unicode,
            index_properties,
        ),
        Expr::Sinh(a) => fn_box(
            "sinh",
            std::slice::from_ref(a.as_ref()),
            unicode,
            index_properties,
        ),
        Expr::Cosh(a) => fn_box(
            "cosh",
            std::slice::from_ref(a.as_ref()),
            unicode,
            index_properties,
        ),
        Expr::Tanh(a) => fn_box(
            "tanh",
            std::slice::from_ref(a.as_ref()),
            unicode,
            index_properties,
        ),
        Expr::Asin(a) => fn_box(
            "asin",
            std::slice::from_ref(a.as_ref()),
            unicode,
            index_properties,
        ),
        Expr::Acos(a) => fn_box(
            "acos",
            std::slice::from_ref(a.as_ref()),
            unicode,
            index_properties,
        ),
        Expr::Atan(a) => fn_box(
            "atan",
            std::slice::from_ref(a.as_ref()),
            unicode,
            index_properties,
        ),
        Expr::Exp(a) => script_box(
            Box2D::text("%e"),
            None,
            Some(layout_expr(a, 0, unicode, index_properties)),
            None,
            None,
        ),
        Expr::Ln(a) => fn_box(
            "log",
            std::slice::from_ref(a.as_ref()),
            unicode,
            index_properties,
        ),
        Expr::Atan2(y, x) => fn_box(
            "atan2",
            &[y.as_ref().clone(), x.as_ref().clone()],
            unicode,
            index_properties,
        ),
        Expr::Factorial(a) => {
            let inner = layout_expr(a, 4, unicode, index_properties);
            hcat(&[inner, Box2D::text("!")])
        }
        Expr::Derivative(body, var) => {
            let top = Box2D::text("d");
            let bot = hcat(&[
                Box2D::text("d"),
                layout_expr(var, 0, unicode, index_properties),
            ]);
            hcat(&[
                vfrac(top, bot, unicode),
                Box2D::text(" "),
                delimit(
                    layout_expr(body, 0, unicode, index_properties),
                    '(',
                    ')',
                    unicode,
                ),
            ])
        }
        Expr::Integral(body, var) => big_op(
            BigOp::Integrate,
            hcat(&[
                layout_expr(body, 0, unicode, index_properties),
                Box2D::text(" d"),
                layout_expr(var, 0, unicode, index_properties),
            ]),
            Box2D::empty(),
            None,
            unicode,
        ),
        Expr::Sum(body, var, lo, hi) => big_op(
            BigOp::Sum,
            layout_expr(body, 0, unicode, index_properties),
            hcat(&[
                layout_expr(var, 0, unicode, index_properties),
                Box2D::text(" = "),
                layout_expr(lo, 0, unicode, index_properties),
            ]),
            Some(layout_expr(hi, 0, unicode, index_properties)),
            unicode,
        ),
        Expr::Matrix(rows) => {
            let mrows: Vec<Vec<Box2D>> = rows
                .iter()
                .map(|r| {
                    r.iter()
                        .map(|c| layout_expr(c, 0, unicode, index_properties))
                        .collect()
                })
                .collect();
            matrix_box(&mrows, unicode)
        }
        Expr::Tensor(name, _) => Box2D::text(name),
        #[cfg(feature = "specfn")]
        Expr::SpecialFn(kind, args) => fn_box(
            &format!("{kind:?}").to_lowercase(),
            args,
            unicode,
            index_properties,
        ),
        Expr::Call(name, args) => match (name.as_str(), args.as_slice()) {
            ("sum", [body, var, lo, hi]) => big_op(
                BigOp::Sum,
                layout_expr(body, 0, unicode, index_properties),
                hcat(&[
                    layout_expr(var, 0, unicode, index_properties),
                    Box2D::text(" = "),
                    layout_expr(lo, 0, unicode, index_properties),
                ]),
                Some(layout_expr(hi, 0, unicode, index_properties)),
                unicode,
            ),
            ("lsum", [body, var, set]) => big_op(
                BigOp::Lsum,
                layout_expr(body, 0, unicode, index_properties),
                hcat(&[
                    layout_expr(var, 0, unicode, index_properties),
                    Box2D::text(" in "),
                    layout_expr(set, 0, unicode, index_properties),
                ]),
                None,
                unicode,
            ),
            ("product", [body, var, lo, hi]) => big_op(
                BigOp::Product,
                layout_expr(body, 0, unicode, index_properties),
                hcat(&[
                    layout_expr(var, 0, unicode, index_properties),
                    Box2D::text(" = "),
                    layout_expr(lo, 0, unicode, index_properties),
                ]),
                Some(layout_expr(hi, 0, unicode, index_properties)),
                unicode,
            ),
            ("integrate", [body, var]) => big_op(
                BigOp::Integrate,
                hcat(&[
                    layout_expr(body, 0, unicode, index_properties),
                    Box2D::text(" d"),
                    layout_expr(var, 0, unicode, index_properties),
                ]),
                Box2D::empty(),
                None,
                unicode,
            ),
            ("integrate", [body, var, lo, hi]) => big_op(
                BigOp::Integrate,
                hcat(&[
                    layout_expr(body, 0, unicode, index_properties),
                    Box2D::text(" d"),
                    layout_expr(var, 0, unicode, index_properties),
                ]),
                layout_expr(lo, 0, unicode, index_properties),
                Some(layout_expr(hi, 0, unicode, index_properties)),
                unicode,
            ),
            ("limit", [body, var, pt]) => big_op(
                BigOp::Limit,
                layout_expr(body, 0, unicode, index_properties),
                hcat(&[
                    layout_expr(var, 0, unicode, index_properties),
                    Box2D::text(" -> "),
                    layout_expr(pt, 0, unicode, index_properties),
                ]),
                None,
                unicode,
            ),
            ("box", [body]) => big_op(
                BigOp::Box,
                layout_expr(body, 0, unicode, index_properties),
                Box2D::empty(),
                None,
                unicode,
            ),
            ("box", [body, label]) => big_op(
                BigOp::Box,
                layout_expr(body, 0, unicode, index_properties),
                layout_expr(label, 0, unicode, index_properties),
                None,
                unicode,
            ),
            _ => fn_box(name, args, unicode, index_properties),
        },
    }
}

fn fn_box(
    name: &str,
    args: &[Expr],
    unicode: bool,
    index_properties: &BTreeMap<String, Vec<String>>,
) -> Box2D {
    let mut parts = vec![Box2D::text(name)];
    let mut inner = Vec::new();
    for (i, a) in args.iter().enumerate() {
        if i > 0 {
            inner.push(Box2D::text(", "));
        }
        inner.push(layout_expr(a, 0, unicode, index_properties));
    }
    let inner_box = hcat(&inner);
    let arg_box = if inner_box.height <= 1 {
        delimit(inner_box, '(', ')', false)
    } else {
        let mut lp = vec![" ".to_string(); inner_box.height];
        let mut rp = vec![" ".to_string(); inner_box.height];
        if let Some(l) = lp.get_mut(inner_box.baseline) {
            *l = "(".to_string();
        }
        if let Some(r) = rp.get_mut(inner_box.baseline) {
            *r = ")".to_string();
        }
        let lb = Box2D {
            lines: lp,
            width: 1,
            height: inner_box.height,
            baseline: inner_box.baseline,
        };
        let rb = Box2D {
            lines: rp,
            width: 1,
            height: inner_box.height,
            baseline: inner_box.baseline,
        };
        hcat(&[lb, inner_box, rb])
    };
    parts.push(arg_box);
    hcat(&parts)
}

/// Format a subscripted identifier honoring `declare_index_properties`.
pub fn format_subscripted(
    base_name: &str,
    subs: &[Box2D],
    index_properties: &BTreeMap<String, Vec<String>>,
) -> Box2D {
    let Some(props) = index_properties.get(base_name) else {
        let mut inner = Vec::new();
        for (i, s) in subs.iter().enumerate() {
            if i > 0 {
                inner.push(Box2D::text(", "));
            }
            inner.push(s.clone());
        }
        return script_box(Box2D::text(base_name), Some(hcat(&inner)), None, None, None);
    };
    let mut postsub = Vec::new();
    let mut postsup = Vec::new();
    let mut presub = Vec::new();
    let mut presup = Vec::new();
    for (idx, s) in subs.iter().enumerate() {
        let slot = props
            .get(idx)
            .map(String::as_str)
            .unwrap_or("postsubscript");
        match slot {
            "postsuperscript" => postsup.push(s.clone()),
            "presubscript" => presub.push(s.clone()),
            "presuperscript" => presup.push(s.clone()),
            _ => postsub.push(s.clone()),
        }
    }
    let join_boxes = |v: Vec<Box2D>| -> Option<Box2D> {
        if v.is_empty() {
            return None;
        }
        let mut seq = Vec::new();
        for (i, b) in v.into_iter().enumerate() {
            if i > 0 {
                seq.push(Box2D::text(", "));
            }
            seq.push(b);
        }
        Some(hcat(&seq))
    };
    script_box(
        Box2D::text(base_name),
        join_boxes(postsub),
        join_boxes(postsup),
        join_boxes(presub),
        join_boxes(presup),
    )
}

/// Format a box wrapped in baseline-only ASCII delimiters (e.g. `(` `)` for tall arguments).
fn baseline_delimit(inner: Box2D, left: char, right: char) -> Box2D {
    if inner.height <= 1 {
        return delimit(inner, left, right, false);
    }
    let (ih, ibl) = (inner.height, inner.baseline);
    let mut lp = vec![" ".to_string(); ih];
    let mut rp = vec![" ".to_string(); ih];
    if let Some(l) = lp.get_mut(ibl) {
        *l = left.to_string();
    }
    if let Some(r) = rp.get_mut(ibl) {
        *r = right.to_string();
    }
    hcat(&[
        Box2D {
            lines: lp,
            width: 1,
            height: ih,
            baseline: ibl,
        },
        inner,
        Box2D {
            lines: rp,
            width: 1,
            height: ih,
            baseline: ibl,
        },
    ])
}

/// Format `'at(expr, cond)` with a vertical evaluation bar.
pub fn at_box(body: Box2D, cond: Box2D, unicode: bool) -> Box2D {
    let bar_ch = if unicode { '│' } else { '!' };
    let extra_top = usize::from(body.height >= 2);
    let extra_bot = usize::from(body.height >= 2);
    let total_h = (body.height + extra_top + extra_bot)
        .max(cond.height + 1)
        .max(2);
    let top_pad = if body.height >= 2 {
        extra_top
    } else {
        total_h.saturating_sub(body.height)
    };
    let bot_pad = total_h.saturating_sub(top_pad + body.height);
    let bar_lines = vec![bar_ch.to_string(); total_h];
    let mut body_lines = body.padded_lines(top_pad, bot_pad, body.width);
    let mut cond_lines = vec![" ".repeat(cond.width); total_h];
    let c_start = total_h.saturating_sub(cond.height);
    for (i, cl) in cond.lines.iter().enumerate() {
        let lw = cl.chars().count();
        if let Some(dst) = cond_lines.get_mut(c_start + i) {
            *dst = format!("{cl}{}", " ".repeat(cond.width.saturating_sub(lw)));
        }
    }
    for i in 0..total_h {
        if let (Some(bl), Some(bar), Some(cl)) =
            (body_lines.get_mut(i), bar_lines.get(i), cond_lines.get(i))
        {
            bl.push_str(bar);
            bl.push_str(cl);
        }
    }
    Box2D {
        width: body.width + 1 + cond.width,
        height: total_h,
        baseline: top_pad + body.baseline,
        lines: body_lines,
    }
}

/// Format `'diff(body, v1, o1, v2, o2, ...)` using Unicode `∂` for partial or `d` for total.
pub fn diff_box(
    body: Box2D,
    body_is_symbol: bool,
    vars_orders: &[(Box2D, Box2D, bool)], // (var_box, order_box, order_is_one)
    is_partial: bool,
    total_order: Option<Box2D>,
    unicode: bool,
) -> Box2D {
    let d_sym = if is_partial && unicode { "∂" } else { "d" };
    let num = if let Some(tot) = total_order {
        script_box(Box2D::text(d_sym), None, Some(tot), None, None)
    } else {
        Box2D::text(d_sym)
    };
    let num = if body_is_symbol {
        hcat(&[num, body.clone()])
    } else {
        num
    };
    let mut den_parts = Vec::new();
    for (i, (vb, ob, is_one)) in vars_orders.iter().enumerate() {
        if i > 0 {
            den_parts.push(Box2D::text(" "));
        }
        let d_v = hcat(&[Box2D::text(d_sym), vb.clone()]);
        if *is_one {
            den_parts.push(d_v);
        } else if d_v.height == 2 && d_v.baseline == 0 {
            // Subscripted variable like `∂u` / ` i`: attach superscript in the same column as subscript.
            let base_row = d_v.lines[0].trim_end();
            let sub_row = d_v.lines[1].trim_start();
            let base_box = hcat(&[Box2D::text(base_row)]);
            let sub_box = Box2D::text(sub_row);
            den_parts.push(script_box(
                base_box,
                Some(sub_box),
                Some(ob.clone()),
                None,
                None,
            ));
        } else {
            den_parts.push(script_box(d_v, None, Some(ob.clone()), None, None));
        }
    }
    let den = hcat(&den_parts);
    let frac = vfrac(num, den, unicode);
    if body_is_symbol {
        frac
    } else {
        hcat(&[frac, Box2D::text(" "), baseline_delimit(body, '(', ')')])
    }
}

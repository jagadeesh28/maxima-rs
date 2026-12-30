//! Display and code-export printers matching Maxima's `displa.lisp`,
//! `grind.lisp`, and `fortra.lisp`.

pub mod displa2d;
pub mod fortran;
pub mod grind;

pub use displa2d::{
    BigOp, Box2D, at_box, big_op, delimit, diff_box, format_subscripted, hcat, layout_expr,
    layout_expr_opts, matrix_box, render_2d, script_box, vfrac,
};
pub use fortran::{to_fortran, to_fortran_with_options};
pub use grind::to_grind;

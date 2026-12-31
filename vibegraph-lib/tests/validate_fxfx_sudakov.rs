//! The FxFx Sudakov exponent with the running coupling of a PDF set, against the
//! same integral by another rule in another variable.
//!
//! Needs `pixi run fetch-pdf` and `pixi run fetch-pdf-multigrid`. The coupling is
//! a cubic through tabulated knots, so its derivatives jump at every knot and its
//! slope at a flavour threshold: what this layer adds to `fxfx_sudakov.rs`, whose
//! couplings are smooth between thresholds, is that the quadrature's error
//! estimate still holds there.

use std::path::Path;

use integrate::newton_cotes::simpson_rule;
use vibegraph::nlo::fxfx::sudakov::{
    event_exponent, gamma, line_exponent, ColouredLine, LineInterval, SplittingFlavours,
};
use vibegraph::pdf::alphas::GridAlphaS;
use vibegraph::pdf::PdfSet;

fn coupling_of(set: &str) -> GridAlphaS {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../validation/pdf");
    let member = PdfSet::load(&dir.join(set), set)
        .and_then(|s| s.member(0))
        .unwrap_or_else(|e| panic!("{set}: {e}; run pixi run fetch-pdf and fetch-pdf-multigrid"));
    GridAlphaS::from_info(member.alpha_s_info().expect("the set tabulates alpha_s"))
        .expect("a usable table")
}

/// Composite Simpson in `q` against the adaptive rule in `ln q`, for both
/// massless lines and a massive one, over ranges with none to many knots and a
/// threshold inside; then the same line in two adjacent intervals. Catches a
/// quadrature that stops early on the kinks. Blind to `Γ` itself, which both
/// sides share: `fxfx_sudakov.rs` is where that is compared.
#[test]
fn a_tabulated_coupling_integrates_to_the_stated_tolerance() {
    let flavours = SplittingFlavours {
        light: 4,
        heavy: vec![4.7, 173.0],
    };
    let mut worst = 0.0_f64;
    for set in ["NNPDF23_lo_as_0130_qed", "NNPDF31_lo_as_0130"] {
        let table = coupling_of(set);
        let alpha = |q: f64| table.eval(q);
        for line in [
            ColouredLine::Quark,
            ColouredLine::Gluon,
            ColouredLine::MassiveQuark { mass: 4.7 },
        ] {
            for (lowest, hard) in [(10.0, 12.0), (10.0, 91.188), (3.0, 60.0), (20.0, 2000.0)] {
                let interval = |lower, upper| LineInterval {
                    line,
                    lowest,
                    lower,
                    upper,
                };
                let start = lowest.max(line.mass());
                let direct = |hard: f64| {
                    simpson_rule(
                        // `Γ` is zero from the hard scale on, and not in the limit
                        // from below, which is the end point's value.
                        |q: f64| gamma(line, &flavours, &alpha, q.min(hard.next_down()), hard),
                        lowest,
                        hard,
                        400_000usize,
                    )
                };
                let below = if start > lowest { direct(start) } else { 0.0 };
                let want = direct(hard) - below;
                let got = line_exponent(interval(lowest, hard), &flavours, &alpha)
                    .expect("converges")
                    .exponent;
                let off = (got - want).abs() / (1.0 + want.abs());
                worst = worst.max(off);
                assert!(
                    off < 1e-8,
                    "{set} {line:?} {lowest}..{hard}: {got} against {want}, {off:.1e}"
                );

                let middle = (lowest * hard).sqrt();
                let two = [interval(lowest, middle), interval(middle, hard)];
                let sum = event_exponent(&two, &flavours, &alpha)
                    .expect("converges")
                    .exponent;
                assert!((sum - got).abs() < 1e-12, "{set} {line:?}: {sum} {got}");
            }
        }
    }
    println!("worst departure {worst:.1e}");
}

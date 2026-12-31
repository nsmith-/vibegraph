//! The Sudakov factors of FxFx merging, to next-to-leading logarithm.
//!
//! A clustered event is a list of coloured lines, each living over intervals of
//! the clustering scale. A line of mass `m` that lives from `q1` to `q2`, in an
//! event whose lowest clustering scale is `q0`, contributes the exponent
//!
//! ```text
//! S(q0, q2) − S(q0, max(q1, m)),     S(q0, Q) = ∫_{q0}^{Q} dq Γ(q; Q),
//! ```
//!
//! and the event's factor is `Δ = exp(Σ)` over lines and intervals. The hard
//! scale `Q` inside `Γ` is the upper end of each integral, not the hardest scale
//! of the event, so a line's exponents over adjacent intervals telescope while
//! no single one of them is an integral over its own interval.
//!
//! `Γ` is a logarithmic derivative with its sign: it is negative where the
//! factor suppresses, and positive for `q` close to `Q`, where the `B1` term
//! outweighs the logarithm. [`gamma`] carries `A1`, `B1` and `A2` with the
//! running coupling; [`gamma_first_order`] is its first order in `αs` with the
//! coupling divided out, whose integral `E1` is what a next-to-leading-order
//! sample subtracts: `Δ = 1 + αs E1 + O(αs²)`.
//!
//! The formulae are those of `QCDsudakov`, `sudakov_exp`, `expanded_sudakov_exp`
//! and `Gamma` in MadGraph5_aMC@NLO's `Template/NLO/SubProcesses/cluster.f`. For
//! massless flavours they are the exponent of MiNLO (Hamilton, Nason and
//! Zanderighi, arXiv:1206.3572, appendix A) per line.

use std::f64::consts::PI;

use integrate::adaptive_quadrature::{adaptive_gauss_kronrod, AdaptiveOptions};
use thiserror::Error;

const CA: f64 = 3.0;
const CF: f64 = 4.0 / 3.0;

/// The scale in GeV below which the coupling is frozen (`Gamma` in `cluster.f`).
pub const COUPLING_FLOOR: f64 = 0.5;

/// The error allowed on one integral, relative above one and absolute below.
/// MadGraph's own quadrature asks for `1e-7` in the same sense.
const TOLERANCE: f64 = 1e-8;

/// The error the quadrature aims at. It is below [`TOLERANCE`] because a running
/// coupling need not be smooth at that level: a Newton solve stopped at a fixed
/// residual jumps where its iteration count changes, and the estimate can then
/// stall just above what was asked for.
const TARGET: f64 = 1e-9;

/// Into how many equal pieces in `ln q` a range is cut, tried in turn until the
/// error is within [`TOLERANCE`]. One is enough for a smooth coupling and for a
/// PDF set's cubic. Straight lines between tabulated points, as MadGraph's
/// built-in sets have them, put a kink every few per cent in `q`, and the crate's
/// adaptive rule, which extrapolates, gives up on many kinks at once.
const PIECES: [u32; 4] = [1, 8, 64, 512];

/// A coloured line of a clustered event, by what its Sudakov factor depends on
/// (`get_type` in `cluster.f`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ColouredLine {
    /// A massless quark or antiquark.
    Quark,
    /// A massless gluon.
    Gluon,
    /// A massive quark, with the mass effects of its splitting.
    MassiveQuark { mass: f64 },
    /// Any other massive colour triplet, in the infinite-mass limit.
    HeavyTriplet { mass: f64 },
    /// A massive colour octet, in the infinite-mass limit.
    HeavyOctet { mass: f64 },
}

impl ColouredLine {
    pub fn mass(self) -> f64 {
        match self {
            ColouredLine::Quark | ColouredLine::Gluon => 0.0,
            ColouredLine::MassiveQuark { mass }
            | ColouredLine::HeavyTriplet { mass }
            | ColouredLine::HeavyOctet { mass } => mass,
        }
    }
}

/// The quark flavours a gluon line splits into.
#[derive(Clone, Debug, PartialEq)]
pub struct SplittingFlavours {
    /// The number of flavours taken as massless (`maxjetflavor`), which is also
    /// the number that enters the two-loop coefficient `κ`.
    pub light: u32,
    /// The masses of the flavours above those. MadGraph always counts six in
    /// all and reads these from the model, whatever the process leaves out.
    pub heavy: Vec<f64>,
}

impl SplittingFlavours {
    /// `κ = C_A (67/18 − π²/6) − (5/9) n_light`, the ratio of the two-loop to
    /// the one-loop cusp coefficient. The heavy flavours do not enter it.
    fn kappa(&self) -> f64 {
        CA * (67.0 / 18.0 - PI * PI / 6.0) - f64::from(self.light) * 5.0 / 9.0
    }
}

/// One line over one interval of the clustering scale: the unit an event's
/// exponent is summed over.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineInterval {
    pub line: ColouredLine,
    /// The lowest clustering scale of the event, the same for all its lines.
    pub lowest: f64,
    /// The scale the line's factor is already included up to.
    pub lower: f64,
    /// The scale it is to be included up to.
    pub upper: f64,
}

/// The exponent of a line, an interval or an event, and its first order.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SudakovExponent {
    /// The exponent with the running coupling, before any cap.
    pub exponent: f64,
    /// Its first-order term `E1` with `αs` divided out, before any cap.
    pub first_order: f64,
}

impl SudakovExponent {
    /// The weight `min(exp(Σ), 1)`. The bound is `set_FxFx_scale`'s
    /// (`Template/NLO/SubProcesses/fks_singular.f`): near the top of its range
    /// the exponent is positive.
    pub fn factor(&self) -> f64 {
        self.exponent.exp().min(1.0)
    }

    /// The first-order term as it is subtracted, `min(E1, 0)`, also bounded by
    /// `set_FxFx_scale`. The two bounds act independently: with a running
    /// coupling and `A2` the exponent changes sign at a lower `Q/q0` than `E1`.
    pub fn subtracted_first_order(&self) -> f64 {
        self.first_order.min(0.0)
    }

    fn add(&mut self, other: SudakovExponent) {
        self.exponent += other.exponent;
        self.first_order += other.first_order;
    }
}

#[derive(Clone, Debug, Error, PartialEq)]
pub enum SudakovError {
    #[error(
        "a Sudakov factor needs 0 < lowest <= lower and finite scales, got lowest = {}, \
         lower = {}, upper = {}", .0.lowest, .0.lower, .0.upper
    )]
    BadInterval(LineInterval),
    #[error("{line:?} needs a positive finite mass")]
    BadMass { line: ColouredLine },
    #[error("a flavour of mass {mass} in the gluon splitting is not a mass")]
    BadFlavourMass { mass: f64 },
    #[error(
        "the Sudakov integral of {line:?} from {lowest} to {hard} GeV did not converge: \
         {value} +- {error}"
    )]
    NotConverged {
        line: ColouredLine,
        lowest: f64,
        hard: f64,
        value: f64,
        error: f64,
    },
}

/// The bracket of `Γ` at first order, colour factor included:
/// `Γ₁ = −(2/πq) × this`.
fn one_loop(line: ColouredLine, flavours: &SplittingFlavours, q: f64, hard: f64) -> f64 {
    let log = (hard / q).ln();
    match line {
        ColouredLine::Quark => CF * (log - 0.75),
        ColouredLine::MassiveQuark { mass } => {
            let x = q / mass;
            // Written with `ln_1p`: the bracket falls as `x^-2` between terms
            // of order one, and the logarithm is multiplied by `x²`.
            let dead_cone =
                0.5 - x * (1.0 / x).atan() - (1.0 - 0.5 * x * x) * (1.0 / (x * x)).ln_1p();
            CF * (log - 0.75 + 0.5 * dead_cone)
        }
        ColouredLine::Gluon => {
            let heavy: f64 = flavours
                .heavy
                .iter()
                .map(|m| {
                    let open = 1.0 / (1.0 + (m / q).powi(2));
                    0.25 * open * (1.0 - open / 3.0)
                })
                .sum();
            CA * (log - 11.0 / 12.0) + f64::from(flavours.light) / 6.0 + heavy
        }
        ColouredLine::HeavyTriplet { mass } => CF * ((hard / mass).ln() - 0.5),
        ColouredLine::HeavyOctet { mass } => CA * ((hard / mass).ln() - 0.5),
    }
}

/// The coefficient of `αs²` beside [`one_loop`]'s of `αs`: `A2`, which the
/// infinite-mass lines do not have.
fn two_loop(line: ColouredLine, flavours: &SplittingFlavours, q: f64, hard: f64) -> f64 {
    let colour = match line {
        ColouredLine::Quark | ColouredLine::MassiveQuark { .. } => CF,
        ColouredLine::Gluon => CA,
        ColouredLine::HeavyTriplet { .. } | ColouredLine::HeavyOctet { .. } => return 0.0,
    };
    colour * (hard / q).ln() * flavours.kappa() / (2.0 * PI)
}

/// The integrand `Γ(q; Q)` of the Sudakov exponent, in GeV⁻¹ (`Gamma` in
/// `cluster.f` at `mode = 2`). With `L = ln(Q/q)`:
///
/// ```text
/// quark : −(2/q) (C_F αs/π) [ L − 3/4 + L αs κ/2π ]
/// gluon : −(2/q) { (C_A αs/π) [ L − 11/12 + L αs κ/2π ] + n_light αs/6π
///                  + Σ_heavy (αs/4π) (1 − 1/(3(1+r)))/(1+r) },   r = m²/q²
/// massive quark : the quark's, and
///         −(2/q) (C_F αs/2π) [ 1/2 − x atan(1/x) − (1 − x²/2) ln(1 + 1/x²) ],  x = q/m
/// heavy : −(2/q) (C αs/π) [ ln(Q/m) − 1/2 ]
/// ```
///
/// `alpha_s` is read at `max(q, 0.5 GeV)` ([`COUPLING_FLOOR`]). `Γ` vanishes for
/// `q ≥ Q`.
pub fn gamma(
    line: ColouredLine,
    flavours: &SplittingFlavours,
    alpha_s: &impl Fn(f64) -> f64,
    q: f64,
    hard: f64,
) -> f64 {
    if q >= hard {
        return 0.0;
    }
    let a = alpha_s(q.max(COUPLING_FLOOR));
    let bracket = one_loop(line, flavours, q, hard) + a * two_loop(line, flavours, q, hard);
    -2.0 / (PI * q) * a * bracket
}

/// The first order of [`gamma`] in `αs`, with `αs` divided out (`Gamma` at
/// `mode = 1`): the same without the `κ` terms, at unit coupling.
pub fn gamma_first_order(
    line: ColouredLine,
    flavours: &SplittingFlavours,
    q: f64,
    hard: f64,
) -> f64 {
    if q >= hard {
        return 0.0;
    }
    -2.0 / (PI * q) * one_loop(line, flavours, q, hard)
}

/// `∫_{lowest}^{hard} dq f(q)`, taken in `ln q`: there the massless lines are
/// polynomials times the coupling, which few panels of the rule integrate. The
/// range is split at [`COUPLING_FLOOR`], where the frozen coupling has a kink.
fn integrate_scale(
    line: ColouredLine,
    lowest: f64,
    hard: f64,
    f: impl Fn(f64) -> f64,
) -> Result<f64, SudakovError> {
    let over = |from: f64, to: f64, options: &AdaptiveOptions| {
        adaptive_gauss_kronrod(
            |t: f64| {
                let q = t.exp();
                q * f(q)
            },
            from,
            to,
            options,
        )
    };
    let split = COUPLING_FLOOR.clamp(lowest, hard);
    let mut value = f64::NAN;
    let mut error = f64::NAN;
    for pieces in PIECES {
        (value, error) = (0.0, 0.0);
        let options = AdaptiveOptions {
            abs_tol: TARGET / f64::from(pieces),
            rel_tol: TARGET,
            ..AdaptiveOptions::default()
        };
        // An empty range is zero without an evaluation.
        for (from, to) in [(lowest.ln(), split.ln()), (split.ln(), hard.ln())] {
            let edge = |k: u32| from + (to - from) * f64::from(k) / f64::from(pieces);
            for k in 0..pieces {
                let piece = over(edge(k), edge(k + 1), &options);
                value += piece.value;
                error += piece.abs_err;
            }
        }
        // The estimate decides, not the crate's status: a run stopped by
        // round-off below the tolerance is a result. A NaN fails the comparison.
        if error <= TOLERANCE * (1.0 + value.abs()) {
            return Ok(value);
        }
    }
    Err(SudakovError::NotConverged {
        line,
        lowest,
        hard,
        value,
        error,
    })
}

/// `S(q0, Q) = ∫_{q0}^{Q} dq Γ(q; Q)` and its first order (`sudakov_exp` and
/// `expanded_sudakov_exp` in `cluster.f`).
fn integral_from_lowest(
    line: ColouredLine,
    flavours: &SplittingFlavours,
    alpha_s: &impl Fn(f64) -> f64,
    lowest: f64,
    hard: f64,
) -> Result<SudakovExponent, SudakovError> {
    if hard <= lowest {
        return Ok(SudakovExponent::default());
    }
    Ok(SudakovExponent {
        exponent: integrate_scale(line, lowest, hard, |q| {
            gamma(line, flavours, alpha_s, q, hard)
        })?,
        first_order: integrate_scale(line, lowest, hard, |q| {
            gamma_first_order(line, flavours, q, hard)
        })?,
    })
}

/// One integral of an event, kept so that a line's next interval, and every
/// other line of its kind, reads it again.
struct Known {
    line: ColouredLine,
    lowest: f64,
    hard: f64,
    value: SudakovExponent,
}

fn known_or_integrated(
    known: &mut Vec<Known>,
    line: ColouredLine,
    flavours: &SplittingFlavours,
    alpha_s: &impl Fn(f64) -> f64,
    lowest: f64,
    hard: f64,
) -> Result<SudakovExponent, SudakovError> {
    if let Some(k) = known
        .iter()
        .find(|k| k.line == line && k.lowest == lowest && k.hard == hard)
    {
        return Ok(k.value);
    }
    let value = integral_from_lowest(line, flavours, alpha_s, lowest, hard)?;
    known.push(Known {
        line,
        lowest,
        hard,
        value,
    });
    Ok(value)
}

/// The exponent of an event: the sum of `S(q0, q2) − S(q0, max(q1, m))` over its
/// lines and intervals, with its first order (`QCDsudakov` in `cluster.f`, summed
/// over the calls `Reweighting` makes). `alpha_s` is the running coupling at a
/// scale in GeV.
///
/// A massive line radiates only above its mass, so an interval that ends below
/// it contributes nothing. An empty list is an event without a factor.
pub fn event_exponent(
    intervals: &[LineInterval],
    flavours: &SplittingFlavours,
    alpha_s: &impl Fn(f64) -> f64,
) -> Result<SudakovExponent, SudakovError> {
    for &mass in &flavours.heavy {
        if !(mass >= 0.0 && mass.is_finite()) {
            return Err(SudakovError::BadFlavourMass { mass });
        }
    }
    let mut known = Vec::new();
    let mut total = SudakovExponent::default();
    for &interval in intervals {
        let LineInterval {
            line,
            lowest,
            lower,
            upper,
        } = interval;
        if !(lowest > 0.0 && lower >= lowest && lower.is_finite() && upper.is_finite()) {
            return Err(SudakovError::BadInterval(interval));
        }
        let mass = line.mass();
        let massless = matches!(line, ColouredLine::Quark | ColouredLine::Gluon);
        if !(massless || (mass > 0.0 && mass.is_finite())) {
            return Err(SudakovError::BadMass { line });
        }
        let start = lower.max(mass);
        if upper <= start {
            continue;
        }
        let mut s = |hard| known_or_integrated(&mut known, line, flavours, alpha_s, lowest, hard);
        let (above, below) = (s(upper)?, s(start)?);
        total.add(SudakovExponent {
            exponent: above.exponent - below.exponent,
            first_order: above.first_order - below.first_order,
        });
    }
    Ok(total)
}

/// The exponent of one line over one interval: [`event_exponent`] of that alone.
pub fn line_exponent(
    interval: LineInterval,
    flavours: &SplittingFlavours,
    alpha_s: &impl Fn(f64) -> f64,
) -> Result<SudakovExponent, SudakovError> {
    event_exponent(&[interval], flavours, alpha_s)
}

//! Renormalisation-group running of the strong coupling, matching MadGraph's
//! `Source/alfas_functions.f` (`ALPHAS` / `NEWTON1`, attributed there to
//! R. K. Ellis).
//!
//! # The evolution
//!
//! `αs(Q)` is obtained by solving the `nloop`-order β function *implicitly*: the
//! integrated β function is inverted by Newton iteration ([`newton1`]) rather
//! than by an explicit expansion in `1/ln(Q²/Λ²)`. The iteration stops on a
//! **relative** step size below [`TOL`] `= 5e-4`, so the returned value is a
//! specific iterate rather than the exact root — reproducing MadGraph therefore
//! means reproducing the iteration, not just the underlying differential
//! equation.
//!
//! Flavour thresholds are fixed masses, not the model's quark masses:
//! [`CMASS`] `= 1.42`, [`BMASS`] `= 4.7`, [`ZMASS`] `= 91.188`. Evolution runs
//! from `M_Z` with `nf = 5` down to the b threshold, from there with `nf = 4`
//! down to the c threshold, and from there with `nf = 3`. The two threshold
//! values are computed once per `(asmz, nloop)` pair and cached in
//! [`RunningAlphaS`], as the Fortran caches them in `SAVE` variables.
//!
//! # Where the inputs come from
//!
//! Without a PDF on either beam, `αs(M_Z)` comes from the parameter card:
//! `Source/setrun.f` recovers it from the model's strong coupling. With one,
//! the coupling is the PDF set's own tabulation, since every proton-beam card
//! this crate accepts says `pdlabel = lhapdf` (MadGraph's built-in labels, for
//! which `Source/PDF/pdfwrap.f` would impose a tabulated `αs(M_Z)` of its own,
//! are refused by [`RunCard::pdf_choice`]). See
//! [`RunningAlphaS::from_run_card`].
//!
//! # Below the perturbative solve
//!
//! The Newton iteration has no root once `Q` approaches the scale where the
//! `nf = 3` evolution diverges, and the closed-form seed it starts from stops
//! being positive before that: below roughly `0.4` GeV at two loops and `0.51`
//! GeV at three (`αs(M_Z) = 0.118`; both move up with `αs(M_Z)`, to `0.66` and
//! `0.83` at `0.130`), the solve returns a NaN or a negative coupling rather
//! than failing. [`RunningAlphaS::eval`] refuses such a scale instead of
//! returning what the iteration produced. MadGraph reaches the same region and
//! marks part of it with a sentinel — `NEWTON1` returns `9d98` where the
//! one-loop denominator has already gone non-positive — but nothing downstream
//! of it tests for that value, so a run there is one whose matrix elements were
//! evaluated at a coupling of `1e99`. A stopped run is what this crate returns
//! instead, for the reason
//! [`coupling::scales`](crate::coupling::scales) gives at greater length: an
//! unphysical number that keeps flowing is worse than one that stops.
//!
//! # What this module deliberately does not cover
//!
//! With `pdlabel = lhapdf` MadGraph links `Source/alfas_functions_lhapdf.f`
//! instead, whose `ALPHAS(Q)` is a one-line forward to LHAPDF's `alphasPDF(Q)` —
//! the grid's own running, with the grid's own thresholds and order. Nothing in
//! this module applies to such a run, and [`RunningAlphaS::from_run_card`]
//! refuses it rather than returning a plausible wrong number.
//!
//! [`AlphaSSource`] is what a caller asks instead when it does not already know
//! which of the two a card selects: it resolves the same field the way MadGraph's
//! link step does, and hands the refused case to
//! [`GridAlphaS`](crate::pdf::alphas::GridAlphaS).

use thiserror::Error;

use crate::helas::repr::lanewise::Mask;
use crate::helas::repr::{debug_assert_log_domain_all, Real};
use crate::pdf::alphas::{GridAlphaS, GridAlphaSError};
use crate::pdf::grid::AlphaSInfo;
use crate::runcard::{PdLabelRefused, PdfChoice, RunCard};

/// Charm threshold used for `nf = 4 → 3` switching (`COMMON/QMASS/`, `CMASS`).
pub const CMASS: f64 = 1.42;
/// Bottom threshold used for `nf = 5 → 4` switching (`COMMON/QMASS/`, `BMASS`).
pub const BMASS: f64 = 4.7;
/// Reference scale at which `asmz` is defined.
pub const ZMASS: f64 = 91.188;

/// Newton stopping criterion on `|Δa / a|`.
pub(crate) const TOL: f64 = 5e-4;

/// β-function coefficients indexed by `nf - 3`, for `nf ∈ {3, 4, 5}`.
///
/// These are transcribed as the literal decimals of the Fortran `DATA`
/// statements, not recomputed from `b0 = (11 − 2nf/3)/4π` and friends. The
/// literals are truncated well short of a double's precision, so recomputing
/// them would move the low bits of every evolved coupling away from the
/// reference.
const B0: [f64; 3] = [0.716197243913527, 0.66314559621623, 0.61009394851893];
const C1: [f64; 3] = [0.565884242104515, 0.49019722472304, 0.40134724779695];
const C2: [f64; 3] = [0.453013579178645, 0.30879037953664, 0.14942733137107];
/// `√(4·c2 − c1²)`, the discriminant of the three-loop integrated β function.
const DEL: [f64; 3] = [1.22140465909230, 0.99743079911360, 0.66077962451190];

/// Order of the β function the evolution is carried out at (MadGraph's `nloop`).
///
/// The Fortran branches on `nloop ∈ {1, 2, 3}` and leaves its Newton residual
/// uninitialised for any other value, so the admissible orders are enumerated
/// here rather than carried as an integer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NLoop {
    One,
    Two,
    Three,
}

impl NLoop {
    /// The MadGraph `nloop` integer, or `None` if it is not one of 1, 2, 3.
    pub fn from_i64(nloop: i64) -> Option<Self> {
        match nloop {
            1 => Some(NLoop::One),
            2 => Some(NLoop::Two),
            3 => Some(NLoop::Three),
            _ => None,
        }
    }

    pub fn as_i64(self) -> i64 {
        match self {
            NLoop::One => 1,
            NLoop::Two => 2,
            NLoop::Three => 3,
        }
    }
}

#[derive(Debug, Error, PartialEq)]
pub enum AlphaSError {
    #[error("alpha_s(M_Z) must be positive, got {asmz}")]
    NonPositiveAsmz { asmz: f64 },
    #[error(
        "run card selects pdlabel = 'lhapdf' (lhaid {lhaid}): MadGraph then links \
         alfas_functions_lhapdf.f, whose ALPHAS(Q) forwards to LHAPDF's alphasPDF(Q) — \
         the grid's own running, not the beta-function solve implemented here"
    )]
    LhapdfRunning { lhaid: i64 },
    #[error(transparent)]
    PdLabel(#[from] PdLabelRefused),
    #[error(
        "run card selects pdlabel = 'lhapdf' (lhaid {lhaid}), so alpha_s belongs to the PDF set \
         the beams read, but no set's alpha_s metadata was supplied"
    )]
    GridUnavailable { lhaid: i64 },
    #[error("PDF set's tabulated alpha_s: {0}")]
    Grid(#[from] GridAlphaSError),
}

/// `αs` evolved from `M_Z` by MadGraph's `ALPHAS`, for one `(asmz, nloop)` pair.
///
/// The couplings at the b and c thresholds are resolved at construction; a
/// [`RunningAlphaS`] is therefore immutable and cheap to evaluate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RunningAlphaS {
    asmz: f64,
    nloop: NLoop,
    /// `αs(BMASS)`, evolved down from `M_Z` with `nf = 5`.
    alpha_b: f64,
    /// `αs(CMASS)`, evolved down from the b threshold with `nf = 4`.
    alpha_c: f64,
}

impl RunningAlphaS {
    /// Evolution from `asmz = αs(M_Z)` at the given order.
    pub fn new(asmz: f64, nloop: NLoop) -> Result<Self, AlphaSError> {
        if !(asmz > 0.0) {
            return Err(AlphaSError::NonPositiveAsmz { asmz });
        }
        let alpha_b = newton1(2.0 * (BMASS / ZMASS).ln(), asmz, nloop, Beta::uniform(5));
        let alpha_c = newton1(2.0 * (CMASS / BMASS).ln(), alpha_b, nloop, Beta::uniform(4));
        Ok(RunningAlphaS {
            asmz,
            nloop,
            alpha_b,
            alpha_c,
        })
    }

    pub fn asmz(&self) -> f64 {
        self.asmz
    }

    pub fn nloop(&self) -> NLoop {
        self.nloop
    }

    /// `αs(BMASS)` and `αs(CMASS)`, the cached threshold values the low-scale
    /// branches evolve from.
    #[cfg(test)]
    pub(crate) fn thresholds(&self) -> (f64, f64) {
        (self.alpha_b, self.alpha_c)
    }

    /// `αs(q)`.
    ///
    /// # Panics
    ///
    /// On a non-positive `q`, as the Fortran stops on one: a scale of zero means
    /// the caller's kinematics are degenerate, and continuing would silently feed
    /// a garbage coupling to the matrix element.
    ///
    /// On a `q` the evolution does not reach — a few hundred MeV, where the
    /// `nf = 3` solve has no positive root left and returns a NaN or a negative
    /// coupling. Refusing is the same decision made one paragraph up for a
    /// non-positive scale: the value the iteration produced there is not a
    /// coupling, and every caller of this function multiplies it into a matrix
    /// element.
    ///
    /// Per lane, each point takes the flavour number its own `q` falls in, and
    /// both refusals hold if any lane would trip them.
    pub fn eval<F: Real>(&self, q: F) -> F {
        assert!(
            q.gt_mask(F::zero()).all(),
            "alpha_s evaluated at a non-positive scale q = {q:?}"
        );
        let below_b = q.lt_mask(F::splat(BMASS));
        let below_c = q.lt_mask(F::splat(CMASS));
        // A batch whose lanes share a flavour number, which a single point
        // always does, takes that number's constants as the scalar branch does;
        // a mixed batch selects them per lane. `CMASS < BMASS`, so a lane below
        // the c threshold is below the b one: the inner select is the `nf = 4`
        // branch only where the outer one is not `nf = 3`.
        let (from, a_in, beta) = if !below_b.any() {
            (F::splat(ZMASS), F::splat(self.asmz), Beta::uniform(5))
        } else if below_c.all() {
            (F::splat(CMASS), F::splat(self.alpha_c), Beta::uniform(3))
        } else if !below_c.any() && below_b.all() {
            (F::splat(BMASS), F::splat(self.alpha_b), Beta::uniform(4))
        } else {
            let pick = |three: f64, four: f64, five: f64| {
                F::select(
                    below_c,
                    F::splat(three),
                    F::select(below_b, F::splat(four), F::splat(five)),
                )
            };
            (
                pick(CMASS, BMASS, ZMASS),
                pick(self.alpha_c, self.alpha_b, self.asmz),
                Beta::per_lane(below_c, below_b),
            )
        };
        // q > 0 is asserted above and is a renormalisation scale; `from` is a
        // quark mass or M_Z.
        debug_assert_log_domain_all(q / from);
        let alpha = newton1(F::splat(2.0) * (q / from).ln(), a_in, self.nloop, beta);
        // A NaN fails this comparison, which is the point: the negated form is
        // what routes both a NaN and a negative iterate into the refusal.
        assert!(
            (alpha.gt_mask(F::zero()) & alpha.finite_mask()).all(),
            "the {:?}-loop evolution from alpha_s(M_Z) = {} returns {alpha:?} at q = {q:?} GeV \
             rather than a coupling: q is at or below the scale where the nf = 3 solve stops \
             having a positive root",
            self.nloop,
            self.asmz,
        );
        alpha
    }

    /// The evolution MadGraph would run with for `card`, given the parameter
    /// card's `aS`.
    ///
    /// Mirrors `Source/setrun.f`: with no PDF on either beam the parameter card
    /// supplies `αs(M_Z)` and the order is forced to two loops (the card's
    /// `pdlabel` is ignored entirely — `setrun.f` overwrites it with `none`).
    /// With a PDF, the coupling is the set's own
    /// ([`AlphaSError::LhapdfRunning`]) under `pdlabel = lhapdf`, and every
    /// other label is refused ([`RunCard::pdf_choice`]).
    pub fn from_run_card(card: &RunCard, param_card_as: f64) -> Result<Self, AlphaSError> {
        match card.pdf_choice()? {
            PdfChoice::None => RunningAlphaS::new(asmz_from_param_card(param_card_as), NLoop::Two),
            PdfChoice::Lhapdf { lhaid } => Err(AlphaSError::LhapdfRunning { lhaid }),
        }
    }
}

/// The parameter card's `αs(M_Z)` as MadGraph recovers it.
///
/// `setrun.f` does not read the `aS` entry: it takes the model's strong coupling
/// out of the `coupl.inc` common block and undoes its definition, `asmz =
/// G²/(16·atan 1)`, where `Source/MODEL/couplings.f` had set `G = √(4π·aS)`.
/// The square root and the squaring do not cancel in double precision — for
/// `aS = 0.130` the round trip returns `0.13000000000000003` — so the shift is
/// reproduced here rather than short-circuited.
pub fn asmz_from_param_card(a_s: f64) -> f64 {
    // PI as spelled in Source/MODEL/couplings.f, so the literal tracks the
    // Fortran source it is transcribed from rather than Rust's own constant. The
    // two round to the same `f64`, so `std::f64::consts::PI` would be a style
    // change and not a numerical one, and it would lose that provenance.
    #[allow(clippy::approx_constant)]
    const PI: f64 = 3.141592653589793;
    let g = (4.0 * PI * a_s).sqrt();
    g * g / (16.0 * 1.0f64.atan())
}

/// One `nloop`-order evolution step: given `a_in` at some scale and the
/// logarithmic separation `t = 2·ln(q_out/q_in)`, return `a_out` at `nf`
/// flavours (`NEWTON1`).
///
/// At one loop the integrated β function inverts in closed form. Beyond that the
/// closed form is only the starting guess for a Newton solve of
/// `b0·t + F(a_in) − F(a_out) = 0`, iterated until the relative step falls to
/// [`TOL`].
///
/// The arithmetic here is written to match the Fortran expression-by-expression,
/// including the two different orderings of the same one-loop product (`a·b0·t`
/// in the initial guess, `b0·a·t` in the two-loop guess) — floating-point
/// multiplication does not associate, and the reference is bit-comparable.
///
/// Per lane, each point iterates until its own step falls to [`TOL`] and then
/// holds that iterate while the other lanes continue, so every lane returns the
/// value a scalar solve of its own point returns.
fn newton1<F: Real>(t: F, a_in: F, nloop: NLoop, beta: Beta<F>) -> F {
    let Beta { b0, c1, c2, del } = beta;
    let one = F::one();

    let mut a_out = a_in / (one + a_in * b0 * t);
    if nloop == NLoop::One {
        return a_out;
    }

    // Two-loop closed form, used as the Newton seed at both remaining orders.
    // The one-loop factor is 1 + αs·b0·t, positive above the one-loop Landau
    // pole; it is subnormal only within 1e-308 of that pole.
    debug_assert_log_domain_all(one + a_in * b0 * t);
    a_out = a_in / (one + b0 * a_in * t + c1 * a_in * (one + a_in * b0 * t).ln());

    // The Fortran follows this with `IF (A_OUT .LT. 0D0) AS=0.3D0`, but its loop
    // entry point is the very next statement and reassigns `AS = A_OUT`, so that
    // guard can never be read. There is no negative-seed fallback to reproduce.
    let mut live = <F::Mask as Mask>::splat(true);
    loop {
        let a = a_out;
        let (f, fp) = match nloop {
            NLoop::Two => (
                b0 * t + f2(a_in, c1) - f2(a, c1),
                one / (a * a * (one + c1 * a)),
            ),
            _ => (
                b0 * t + f3(a_in, c1, c2, del) - f3(a, c1, c2, del),
                one / (a * a * (one + c1 * a + c2 * (a * a))),
            ),
        };
        a_out = F::select(live, a - f / fp, a);
        // `gt_mask` is false on a NaN, so a NaN residual stops its lane, as the
        // Fortran `IF (DELTA .GT. TOL) GO TO 30` does, instead of spinning forever.
        live = live & (f / fp / a).abs().gt_mask(F::splat(TOL));
        if !live.any() {
            return a_out;
        }
    }
}

/// `NEWTON1`'s β-function coefficients for one flavour number per lane.
#[derive(Clone, Copy)]
struct Beta<F> {
    b0: F,
    c1: F,
    c2: F,
    del: F,
}

impl<F: Real> Beta<F> {
    /// Every lane at `nf` flavours, `nf ∈ {3, 4, 5}`.
    fn uniform(nf: usize) -> Self {
        let i = nf - 3;
        Beta {
            b0: F::splat(B0[i]),
            c1: F::splat(C1[i]),
            c2: F::splat(C2[i]),
            del: F::splat(DEL[i]),
        }
    }

    /// `nf = 3` on the lanes of `three`, 4 on the other lanes of `four`, 5
    /// elsewhere.
    fn per_lane(three: F::Mask, four: F::Mask) -> Self {
        let pick = |table: [f64; 3]| {
            F::select(
                three,
                F::splat(table[0]),
                F::select(four, F::splat(table[1]), F::splat(table[2])),
            )
        };
        Beta {
            b0: pick(B0),
            c1: pick(C1),
            c2: pick(C2),
            del: pick(DEL),
        }
    }
}

/// Integrated two-loop β function, `F2` in `NEWTON1`.
fn f2<F: Real>(a: F, c1: F) -> F {
    let one = F::one();
    // A coupling iterate of order 0.1 and a β coefficient of order 1: the
    // ratio is of order 0.1.
    debug_assert_log_domain_all((c1 * a) / (one + c1 * a));
    one / a + c1 * ((c1 * a) / (one + c1 * a)).ln()
}

/// Integrated three-loop β function, `F3` in `NEWTON1`.
fn f3<F: Real>(a: F, c1: F, c2: F, del: F) -> F {
    let one = F::one();
    let two = one + one;
    let half = F::from(0.5).expect("0.5 fits the scalar field");
    let a2 = a * a;
    // A coupling iterate of order 0.1 and β coefficients of order 1: the ratio
    // is of order 0.01.
    debug_assert_log_domain_all((c2 * a2) / (one + c1 * a + c2 * a2));
    one / a + half * c1 * ((c2 * a2) / (one + c1 * a + c2 * a2)).ln()
        - (c1 * c1 - two * c2) / del * ((two * c2 * a + c1) / del).atan()
}

/// Where a run's `αs(Q)` comes from: the β-function evolution of this module, or
/// the PDF set's own tabulation.
///
/// The choice is not a preference, it is a property of the run card, and MadGraph
/// makes it at link time: `pdlabel = lhapdf` links `alfas_functions_lhapdf.f` and
/// every `ALPHAS(Q)` in the run becomes LHAPDF's `alphasPDF(Q)`, while every other
/// label links `alfas_functions.f` and gets the solve implemented here.
/// [`AlphaSSource::from_run_card`] reproduces that decision from the same field,
/// so a run reads its coupling from the same place MadGraph read it.
///
/// The difference is small and systematic rather than negligible: for the banked
/// `NNPDF23_lo_as_0130_qed` run the two sources are `0.1300027` and `0.1300028` at
/// `M_Z`, which is `2×` the `<event>` line's printing budget for `AQCDUP` and grows
/// with any move off `M_Z`.
#[derive(Clone, Debug, PartialEq)]
pub enum AlphaSSource {
    Running(RunningAlphaS),
    Grid(GridAlphaS),
}

impl AlphaSSource {
    /// The `αs` source MadGraph would link for `card`.
    ///
    /// `grid` is the `AlphaS_*` metadata of the set the run's beams read their
    /// densities from, and is consulted only on the branch that needs it — a card
    /// whose label names its own `αs(M_Z)` resolves without one. When that branch is
    /// taken and no set was supplied, the result is
    /// [`AlphaSError::GridUnavailable`] rather than a fall back to the
    /// beta-function solve, which would silently substitute a different coupling
    /// than the one the densities were fitted with.
    pub fn from_run_card(
        card: &RunCard,
        param_card_as: f64,
        grid: Option<&AlphaSInfo>,
    ) -> Result<Self, AlphaSError> {
        match RunningAlphaS::from_run_card(card, param_card_as) {
            Ok(running) => Ok(AlphaSSource::Running(running)),
            Err(AlphaSError::LhapdfRunning { lhaid }) => {
                let info = grid.ok_or(AlphaSError::GridUnavailable { lhaid })?;
                Ok(AlphaSSource::Grid(GridAlphaS::from_info(info)?))
            }
            Err(other) => Err(other),
        }
    }

    /// `αs(q)`.
    pub fn eval(&self, q: f64) -> f64 {
        match self {
            AlphaSSource::Running(running) => running.eval(q),
            AlphaSSource::Grid(grid) => grid.eval(q),
        }
    }

    /// [`eval`](Self::eval) on each lane of `q`, each lane that scalar call
    /// bit for bit.
    ///
    /// # Panics
    ///
    /// Where the scalar call would, at the lowest lane that would.
    pub fn eval_lanes<F: Real>(&self, q: F) -> F {
        match self {
            AlphaSSource::Running(running) => running.eval(q),
            AlphaSSource::Grid(grid) => grid.try_eval_lanes(q).unwrap_or_else(|e| panic!("{e}")),
        }
    }

    /// The evolution, when the source is one. `None` for a tabulated source, whose
    /// `asmz`/`nloop` describe a fit rather than a solve this module would run.
    pub fn running(&self) -> Option<&RunningAlphaS> {
        match self {
            AlphaSSource::Running(running) => Some(running),
            AlphaSSource::Grid(_) => None,
        }
    }

    /// The tabulation, when the source is one.
    pub fn grid(&self) -> Option<&GridAlphaS> {
        match self {
            AlphaSSource::Running(_) => None,
            AlphaSSource::Grid(grid) => Some(grid),
        }
    }
}

/// The integrated β functions and the running coupling on four-lane packs
/// whose lanes all differ, against each lane's `f64` evaluation, to the vector
/// `ln`'s error ([`EVAL_LANES_REL`]).
#[cfg(test)]
mod lane_tests {
    use super::*;
    use crate::helas::eval::LaneField;
    use crate::lane_close::assert_rel;

    /// The lane αs against the scalar one, relative: the vector `ln` of the scale
    /// ratio enters each Newton solve. Largest difference measured: 2.6e-16.
    /// A wrong flavor number or a lane stepped past convergence differs by far more.
    const EVAL_LANES_REL: f64 = 1e-14;

    #[test]
    fn integrated_beta_functions_lanes_match_scalar() {
        let a = [0.0095, 0.012, 0.0081, 0.0217];
        let lanes = LaneField::<4>::from_array(a);
        let splat = |x: f64| LaneField::<4>::from_array([x; 4]);
        for i in 0..B0.len() {
            let (c1, c2, del) = (C1[i], C2[i], DEL[i]);
            let got2 = f2(lanes, splat(c1)).to_array();
            let got3 = f3(lanes, splat(c1), splat(c2), splat(del)).to_array();
            for k in 0..4 {
                assert_eq!(
                    got2[k].to_bits(),
                    f2(a[k], c1).to_bits(),
                    "f2 nf {}, lane {k}",
                    i + 3
                );
                assert_eq!(
                    got3[k].to_bits(),
                    f3(a[k], c1, c2, del).to_bits(),
                    "f3 nf {}, lane {k}",
                    i + 3
                );
            }
        }
    }

    /// Each lane takes its own flavour number and its own Newton iteration
    /// count. The mixed packs straddle both thresholds and sit at `M_Z` itself,
    /// where the solve starts converged, so a lane that kept stepping after it
    /// had converged would move off its scalar value; the last three packs hold
    /// one flavour number each, the batches that skip the per-lane selects.
    #[test]
    fn eval_lanes_match_scalar() {
        let packs: [[f64; 4]; 7] = [
            [1.0, 2000.0, 4.0, ZMASS],
            [CMASS, BMASS, 1.4199999, 4.6999999],
            [0.95, 1.3, 13000.0, 7.5],
            [ZMASS, ZMASS, 0.9, ZMASS],
            // One flavour number per pack: nf = 5, 3 and 4.
            [ZMASS, 2000.0, BMASS, 13000.0],
            [0.95, 1.0, 1.3, 1.4199999],
            [CMASS, 2.0, 3.5, 4.6999999],
        ];
        for asmz in [0.118, 0.130] {
            for nloop in [NLoop::One, NLoop::Two, NLoop::Three] {
                let a = RunningAlphaS::new(asmz, nloop).unwrap();
                for q in packs {
                    let got = a.eval(LaneField::<4>::from_array(q)).to_array();
                    for k in 0..4 {
                        assert_rel(
                            got[k],
                            a.eval(q[k]),
                            EVAL_LANES_REL,
                            format_args!("asmz {asmz}, {nloop:?}, q = {}", q[k]),
                        );
                    }
                }
            }
        }
    }

    /// One lane at a non-positive scale refuses the whole batch, as the scalar
    /// refuses that point.
    #[test]
    #[should_panic(expected = "non-positive scale")]
    fn eval_lanes_refuse_a_non_positive_lane() {
        let a = RunningAlphaS::new(0.118, NLoop::Two).unwrap();
        a.eval(LaneField::<4>::from_array([91.0, 0.0, 10.0, 5.0]));
    }

    /// One lane below the reach of the `nf = 3` solve refuses the whole batch.
    #[test]
    #[should_panic(expected = "rather than a coupling")]
    fn eval_lanes_refuse_an_unreachable_lane() {
        let a = RunningAlphaS::new(0.130, NLoop::Two).unwrap();
        a.eval(LaneField::<4>::from_array([91.0, 0.3, 10.0, 5.0]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runcard::RunCard;

    /// A run card built from MadGraph's defaults with the listed overrides.
    fn card(overrides: &str) -> RunCard {
        RunCard::parse(overrides).expect("run card parses")
    }

    #[test]
    fn threshold_values_are_the_cached_ones() {
        let a = RunningAlphaS::new(0.130, NLoop::Two).unwrap();
        let (alpha_b, alpha_c) = a.thresholds();
        // `q = BMASS` takes the nf = 5 branch with exactly the separation the
        // cached b-threshold value was built from, so the two must agree bit for
        // bit; `q = CMASS` takes the nf = 4 branch at zero separation.
        assert_eq!(a.eval(BMASS), alpha_b);
        assert!((a.eval(CMASS) - alpha_c).abs() < 1e-12 * alpha_c);
        assert!((a.eval(ZMASS) - a.asmz()).abs() < 1e-12 * a.asmz());
    }

    /// The two-loop solve stops having a positive root a few hundred MeV up, and
    /// what it returns below that is a NaN rather than a coupling.
    ///
    /// The pin is the *refusal*: without it `eval` hands a NaN to whichever
    /// matrix element asked, where it becomes a NaN weight that the sampler's
    /// `if !(w > 0.0)` guards drop as an ordinary rejected point — a silently
    /// missing region rather than a stopped run.
    #[test]
    #[should_panic(expected = "rather than a coupling")]
    fn a_scale_below_the_perturbative_solve_is_refused() {
        RunningAlphaS::new(0.118, NLoop::Two).unwrap().eval(0.3);
    }

    /// The refusal's boundary is where the solve fails, not a round number
    /// chosen for it: at `αs(M_Z) = 0.118` two loops evolve down to `0.4` GeV and
    /// three only to `0.52`, and a larger coupling moves both up.
    ///
    /// Read as a control on the test above: `0.3` GeV is refused because nothing
    /// usable comes back, while every scale this table calls reachable returns a
    /// coupling that rises as the scale falls.
    #[test]
    fn the_refusal_starts_where_the_solve_does_not_reach() {
        for (asmz, nloop, reachable, refused) in [
            (0.118, NLoop::One, 0.15, 0.14),
            (0.118, NLoop::Two, 0.41, 0.40),
            (0.118, NLoop::Three, 0.52, 0.51),
            (0.130, NLoop::Two, 0.66, 0.65),
            (0.130, NLoop::Three, 0.84, 0.83),
        ] {
            let a = RunningAlphaS::new(asmz, nloop).unwrap();
            let value: f64 = a.eval(reachable);
            assert!(
                value > a.eval(1.0) && value.is_finite(),
                "alpha_s({reachable}) = {value} at asmz {asmz}, {nloop:?} loops"
            );
            assert!(
                std::panic::catch_unwind(|| a.eval(refused)).is_err(),
                "alpha_s({refused}) at asmz {asmz}, {nloop:?} loops was not refused"
            );
        }
    }

    #[test]
    fn evolution_is_monotonically_falling() {
        let a = RunningAlphaS::new(0.130, NLoop::Two).unwrap();
        let mut previous = f64::INFINITY;
        for q in [1.5, 2.0, 4.0, 5.0, 10.0, 91.188, 250.0, 1000.0, 13000.0] {
            let value = a.eval(q);
            assert!(value < previous, "alpha_s({q}) = {value} did not fall");
            previous = value;
        }
    }

    #[test]
    fn nf_switching_happens_at_the_fixed_quark_masses() {
        // The branch taken must key on CMASS/BMASS, not on the model's quark
        // masses: evaluating just either side of a threshold must cross between
        // two different flavour numbers, which shows up as a kink in the local
        // slope of ln alpha_s vs ln q.
        let a = RunningAlphaS::new(0.130, NLoop::Two).unwrap();
        for &m in &[CMASS, BMASS] {
            let below = slope(&a, m * (1.0 - 1e-3), m * (1.0 - 1e-6));
            let above = slope(&a, m * (1.0 + 1e-6), m * (1.0 + 1e-3));
            assert!(
                (below - above).abs() > 1e-3,
                "no flavour-number kink at {m}: slopes {below} vs {above}"
            );
        }
    }

    fn slope(a: &RunningAlphaS, q1: f64, q2: f64) -> f64 {
        (a.eval(q2).ln() - a.eval(q1).ln()) / (q2.ln() - q1.ln())
    }

    #[test]
    fn one_loop_matches_the_closed_form() {
        let asmz = 0.130;
        let a = RunningAlphaS::new(asmz, NLoop::One).unwrap();
        let q = 250.0;
        let t = 2.0 * (q / ZMASS).ln();
        assert_eq!(a.eval(q), asmz / (1.0 + asmz * B0[2] * t));
    }

    #[test]
    fn non_positive_asmz_is_rejected() {
        assert_eq!(
            RunningAlphaS::new(0.0, NLoop::Two),
            Err(AlphaSError::NonPositiveAsmz { asmz: 0.0 })
        );
    }

    #[test]
    #[should_panic(expected = "non-positive scale")]
    fn non_positive_scale_panics() {
        RunningAlphaS::new(0.130, NLoop::Two).unwrap().eval(0.0);
    }

    /// The parameter-card round trip through `G` is not the identity: MadGraph's
    /// own run log prints `0.13000000000000003` for a card holding `0.130`, and
    /// `0.11799999999999999` (the exact double nearest `0.118`) for `0.118`.
    #[test]
    fn param_card_asmz_reproduces_madgraphs_round_trip() {
        assert_eq!(asmz_from_param_card(0.130), 0.13000000000000003);
        assert_eq!(asmz_from_param_card(0.118), 0.118);
    }

    /// A built-in label on proton beams is refused rather than mapped to the
    /// `αs(M_Z)` `pdfwrap.f` tabulates for it, whatever the parameter card says;
    /// without a PDF the same label is inert and the parameter card's value
    /// stands.
    #[test]
    fn a_built_in_label_on_proton_beams_is_refused() {
        for label in ["nn23lo1", "cteq6l1", "ct14lo"] {
            let hadronic = card(&format!("1 = lpp1\n1 = lpp2\n{label} = pdlabel\n"));
            assert_eq!(
                RunningAlphaS::from_run_card(&hadronic, 0.118),
                Err(AlphaSError::PdLabel(PdLabelRefused {
                    label: label.to_string()
                }))
            );
        }
        let partonic = card("0 = lpp1\n0 = lpp2\nnn23lo1 = pdlabel\n");
        let running = RunningAlphaS::from_run_card(&partonic, 0.118).unwrap();
        assert_eq!(running.asmz(), 0.118);
        assert_eq!(running.nloop(), NLoop::Two);
    }

    /// Without a PDF, `setrun.f` overwrites `pdlabel` with `none` before anything
    /// reads it, so a card naming a PDF set must not reach the override table.
    #[test]
    fn no_pdf_ignores_the_cards_pdf_label() {
        for label in ["nn23lo1", "cteq6l1", "lhapdf", "some_unknown_set"] {
            let c = card(&format!("0 = lpp1\n0 = lpp2\n{label} = pdlabel\n"));
            let running = RunningAlphaS::from_run_card(&c, 0.118).unwrap();
            assert_eq!(running.asmz(), 0.118, "label {label}");
            assert_eq!(running.nloop(), NLoop::Two, "label {label}");
        }
    }

    #[test]
    fn lhapdf_is_refused_rather_than_run_through_this_rge() {
        let c = card("1 = lpp1\n1 = lpp2\nlhapdf = pdlabel\n230000 = lhaid\n");
        assert_eq!(
            RunningAlphaS::from_run_card(&c, 0.118),
            Err(AlphaSError::LhapdfRunning { lhaid: 230000 })
        );
    }

    /// A stand-in for a set's `AlphaS_*` block, starting at `M_Z`. Three knots is
    /// the shortest table the tabulated reading accepts, since its cubic takes a
    /// finite-difference slope at each end of the interval it selected.
    fn grid_info() -> AlphaSInfo {
        AlphaSInfo {
            mz: 0.130,
            order_qcd: 0,
            kind: "ipol".to_string(),
            qs: vec![ZMASS, 2.0 * ZMASS, 4.0 * ZMASS],
            vals: vec![0.13, 0.12, 0.11],
            lambda4: 0.276,
            lambda5: 0.166,
        }
    }

    /// The label MadGraph links `alfas_functions_lhapdf.f` for is the label that
    /// sends this to the set's own table — and the value that comes back is the
    /// table's, not the parameter card's.
    #[test]
    fn the_lhapdf_label_takes_alpha_s_from_the_set() {
        let c = card("1 = lpp1\n1 = lpp2\nlhapdf = pdlabel\n247000 = lhaid\n");
        let info = grid_info();
        let source = AlphaSSource::from_run_card(&c, 0.118, Some(&info)).unwrap();
        assert!(source.running().is_none());
        assert_eq!(source.eval(ZMASS), 0.13);
        assert_eq!(source.grid().unwrap().knots(), 3);
    }

    /// A built-in label is refused with a set at hand too: the run card
    /// decides the source, not what the caller has loaded.
    #[test]
    fn a_built_in_label_is_refused_even_with_a_set_at_hand() {
        let c = card("1 = lpp1\n1 = lpp2\nnn23lo1 = pdlabel\n");
        let info = grid_info();
        for grid in [None, Some(&info)] {
            assert!(matches!(
                AlphaSSource::from_run_card(&c, 0.118, grid),
                Err(AlphaSError::PdLabel(_))
            ));
        }
    }

    /// With no PDF on either beam there is no set to read, and `setrun.f` has
    /// already overwritten the label — so `lhapdf` on a partonic card resolves
    /// without a grid rather than demanding one.
    #[test]
    fn a_partonic_card_needs_no_set_whatever_its_label_says() {
        let c = card("0 = lpp1\n0 = lpp2\nlhapdf = pdlabel\n247000 = lhaid\n");
        let source = AlphaSSource::from_run_card(&c, 0.118, None).unwrap();
        assert_eq!(source.running().unwrap().asmz(), 0.118);
    }

    /// The branch that needs a set and has none stops, rather than falling back to
    /// the evolution — which would run the set's densities against a coupling the
    /// set was not fitted with.
    #[test]
    fn a_missing_set_is_refused_rather_than_evolved_around() {
        let c = card("1 = lpp1\n1 = lpp2\nlhapdf = pdlabel\n247000 = lhaid\n");
        assert_eq!(
            AlphaSSource::from_run_card(&c, 0.118, None),
            Err(AlphaSError::GridUnavailable { lhaid: 247000 })
        );
    }

    /// A set whose table this cannot read is refused with the reason, not read
    /// anyway.
    #[test]
    fn an_unreadable_table_propagates_its_own_error() {
        let c = card("1 = lpp1\n1 = lpp2\nlhapdf = pdlabel\n247000 = lhaid\n");
        let mut info = grid_info();
        info.kind = "analytic".to_string();
        assert_eq!(
            AlphaSSource::from_run_card(&c, 0.118, Some(&info)),
            Err(AlphaSError::Grid(GridAlphaSError::UnsupportedType {
                kind: "analytic".to_string()
            }))
        );
    }
}

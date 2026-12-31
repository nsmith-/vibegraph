//! The local counterterms of an FKS sector: the limits of the damped real matrix
//! element, and the weights the event and its three counter-events carry.
//!
//! In the sector `(i, j)`, with `ξ = 2E_i/√ŝ` and `y = cos θ_ij` in the partonic centre
//! of mass of the real event, the integrand is built from
//!
//! ```text
//! σ̂(ξ, y) = ξ² (1 − y) |M_real|²
//! ```
//!
//! which is finite at `ξ = 0` ([`soft`]), at `y = 1` ([`collinear`]) and at both
//! ([`soft_collinear`]) (equations `Mnpodamp`, `MEsoftlim`, `MEcolllim2`). The
//! subtracted real term of a point is
//!
//! ```text
//! S σ̂ f_R − S_S σ̂_S f_S − S_C σ̂_C f_C + S_SC σ̂_SC f_SC
//! ```
//!
//! with the sector function `S` at each configuration and the prefactors of
//! [`Subtraction::prefactors`].
//!
//! # Normalisation
//!
//! Every function here is linear in the Born squared amplitudes it is given and
//! returns the coefficient of `g_s²`. The Born and the real matrix element must be
//! normalised alike:
//!
//! * **Averages.** The kernels are for matrix elements averaged over the spins and
//!   colours of their own incoming partons: the Born over the Born's, the real over
//!   the real's.
//! * **Identical particles.** No factor is applied. With squared amplitudes that carry
//!   none, as the evaluator's do, the event and all its counterterms take the factor of
//!   the **real** final state. A Born that carries its own has to be multiplied by
//!   `N(Born)/N(real)`, MadGraph's `iden_comp`.
//! * **Flux.** The flux of each configuration belongs to its [`Measure::jacobian`].
//!
//! Equation labels are those of the LaTeX source of arXiv:0908.4272; routines are those
//! of MadGraph's `Template/NLO/SubProcesses/fks_singular.f`.

use std::f64::consts::PI;

use crate::helas::color::ColoredLegPairs;
use crate::helas::repr::lorentz::VectorRepr;
use crate::helas::LorentzVector;
use crate::nlo::dipole::kernels::{FinalSplitting, InitialSplitting, C_A, C_F, T_R};
use crate::nlo::dipole::kinematics::massless_dot;
use crate::nlo::insertion::kernels::{emitter, Parton};

type Momentum = LorentzVector<f64>;

/// What the mother of a sector's pair `(i, j)` splits into.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Splitting {
    /// `j` is outgoing. A gluon and a quark have the gluon as `i`; of `g → q q̄` either
    /// can be.
    Final(FinalSplitting),
    /// `j` is the incoming parton of the real process, and the mother the Born's.
    Initial(InitialSplitting),
}

impl Splitting {
    /// The Born leg that the pair comes from.
    pub fn mother(self) -> Parton {
        match self {
            Self::Final(FinalSplitting::QuarkGluon) => Parton::Quark,
            Self::Final(FinalSplitting::QuarkAntiquark | FinalSplitting::GluonGluon) => {
                Parton::Gluon
            }
            Self::Initial(kind) => emitter(kind),
        }
    }

    /// Whether `i` is a gluon, without which there is no soft limit.
    pub fn emits_a_gluon(self) -> bool {
        matches!(
            self,
            Self::Final(FinalSplitting::QuarkGluon | FinalSplitting::GluonGluon)
                | Self::Initial(InitialSplitting::QuarkToQuark | InitialSplitting::GluonToGluon)
        )
    }

    pub fn is_initial(self) -> bool {
        matches!(self, Self::Initial(_))
    }

    /// `P̂(z) = (1 − z) P(z)`, the unregularised spin-averaged splitting function in four
    /// dimensions (equation `APdampdef`, routine `AP_reduced`).
    ///
    /// `z` is the energy fraction of `j` in the pair where `j` is outgoing, and the
    /// fraction of `j`'s momentum that enters the Born where it is incoming.
    pub fn reduced_kernel(self, z: f64) -> f64 {
        let w = 1.0 - z;
        match self {
            Self::Final(FinalSplitting::GluonGluon)
            | Self::Initial(InitialSplitting::GluonToGluon) => {
                2.0 * C_A * (w * w / z + z + z * w * w)
            }
            Self::Final(FinalSplitting::QuarkAntiquark)
            | Self::Initial(InitialSplitting::GluonToQuark) => T_R * (z * z + w * w) * w,
            Self::Final(FinalSplitting::QuarkGluon)
            | Self::Initial(InitialSplitting::QuarkToQuark) => C_F * (1.0 + z * z),
            Self::Initial(InitialSplitting::QuarkToGluon) => C_F * (1.0 + w * w) * w / z,
        }
    }

    /// `(1 − z) Q(z)`, the kernel of the azimuth-dependent term, which only a gluon
    /// mother has (equations `Q1`–`Q4` for an outgoing pair, `Q1spc`–`Q4spc` for an
    /// incoming `j`; routines `Qterms_reduced_timelike`, `Qterms_reduced_spacelike`).
    pub fn azimuthal_kernel(self, z: f64) -> f64 {
        let w = 1.0 - z;
        match self {
            Self::Final(FinalSplitting::GluonGluon) => -4.0 * C_A * z * w * w,
            Self::Final(FinalSplitting::QuarkAntiquark) => 4.0 * T_R * z * w * w,
            Self::Initial(InitialSplitting::GluonToGluon) => -4.0 * C_A * w * w / z,
            Self::Initial(InitialSplitting::QuarkToGluon) => -4.0 * C_F * w * w / z,
            Self::Final(FinalSplitting::QuarkGluon)
            | Self::Initial(InitialSplitting::QuarkToQuark | InitialSplitting::GluonToQuark) => 0.0,
        }
    }
}

/// A Born point with its colour-linked squared amplitudes.
#[derive(Clone, Copy, Debug)]
pub struct LinkedBorn<'a> {
    /// Physical momenta, incoming first, in any frame.
    pub momenta: &'a [Momentum],
    pub n_in: usize,
    /// What each leg is to QCD; `None` for a colourless one. See [`partons`].
    pub partons: &'a [Option<Parton>],
    /// `B`.
    pub born: f64,
    /// `B_kl = ⟨M|T_k·T_l|M⟩` over the unordered pairs of coloured legs, in the
    /// lexicographic order of [`ColoredLegPairs`].
    pub linked: &'a [f64],
}

/// The coloured legs of `pairs` among `n_legs` legs, as [`LinkedBorn::partons`] wants
/// them.
pub fn partons(pairs: &ColoredLegPairs, n_legs: usize) -> Vec<Option<Parton>> {
    (0..n_legs)
        .map(|leg| {
            let casimir = pairs.casimir(leg)?;
            Some(if casimir.is_integer() {
                Parton::Gluon
            } else {
                Parton::Quark
            })
        })
        .collect()
}

impl LinkedBorn<'_> {
    /// The total momentum.
    pub(super) fn total(&self) -> Momentum {
        let zero = Momentum::new(0.0, 0.0, 0.0, 0.0);
        self.momenta[..self.n_in].iter().fold(zero, |p, k| p + *k)
    }

    /// `(k, l, B_kl)` for every pair of coloured legs `k < l`.
    pub(super) fn links(&self) -> impl Iterator<Item = (usize, usize, f64)> + '_ {
        let coloured = |leg: &usize| self.partons[*leg].is_some();
        let legs = 0..self.partons.len();
        let pairs = legs.clone().filter(coloured).flat_map(move |k| {
            let later = k + 1..self.partons.len();
            later.filter(coloured).map(move |l| (k, l))
        });
        debug_assert_eq!(pairs.clone().count(), self.linked.len());
        pairs.zip(self.linked).map(|((k, l), &b)| (k, l, b))
    }
}

/// `σ̂` at `y = 1`, over `g_s²`: equation `MEcolllim2`, routines `sborncol_fsr` and
/// `sborncol_isr`,
///
/// ```text
/// σ̂ = 4/(zŝ) · { P̂(z) B + (1−z)Q(z) [½B − B(q̂)] }
/// ```
///
/// `s` is the collinear counter-event's own `ŝ`, which for an incoming `j` is `1/z` times
/// the Born's, and `z` is as in [`Splitting::reduced_kernel`]: `E_j/(E_i + E_j)`, or
/// `1 − ξ`.
///
/// `B(q̂)` is the Born with the mother's spin contracted with the unit transverse vector
/// `q̂` along which `i` leaves her,
/// [`BoundAmplitude::eval_spin_correlated_m2`](crate::helas::eval::BoundAmplitude::eval_spin_correlated_m2).
/// The papers and MadGraph have instead an interference of the mother's two helicities
/// times a phase (equation `Mtilda`), whose real part is `½B − B(q̂)`. It averages to zero
/// over the azimuth.
///
/// # Panics
/// If the mother is a gluon and `born_along_q` is `None`.
pub fn collinear(
    splitting: Splitting,
    z: f64,
    s: f64,
    born: f64,
    born_along_q: Option<f64>,
) -> f64 {
    let mut sum = splitting.reduced_kernel(z) * born;
    if splitting.mother() == Parton::Gluon {
        let along_q = born_along_q.expect("a gluon mother has a spin-correlated Born");
        sum += splitting.azimuthal_kernel(z) * (0.5 * born - along_q);
    }
    4.0 * sum / (z * s)
}

/// `σ̂` at `ξ = 0`, over `g_s²`, in a sector whose `i` is a gluon: equation `MEsoftlim`,
/// routines `sbornsoft` and `eikonal_reduced`,
///
/// ```text
/// σ̂ = −(8/ŝ) (1 − y) Σ_{k<l} B_kl k_k·k_l / (n·k_k n·k_l),    n = k_i/E_i
/// ```
///
/// `direction` is any multiple of `n`, in the frame of the momenta; the energy it is
/// divided by is the one in the partonic centre of mass. `sister` is `j`'s leg in the
/// Born. If that is outgoing, `y = 1 − one_minus_y` has to be its angle to `direction`;
/// if `one_minus_y` is zero, the result is that of [`soft_collinear`].
///
/// For the pairs with `j`, `n·k_j = E_j(1 − y)` is cancelled against the `1 − y` in front.
pub fn soft(born: &LinkedBorn, sister: usize, direction: &Momentum, one_minus_y: f64) -> f64 {
    let total = born.total();
    let root_s = total.m();
    let energy = |k: &Momentum| k.dot(&total.dualize()) / root_s;
    let n = *direction * energy(direction).recip();
    let sister_energy = energy(&born.momenta[sister]);
    // (1 − y)/(n·k_k n·k_l), a factor of 1 − y at a time.
    let across = |k: usize| massless_dot(&born.momenta[k], &n);
    let sum: f64 = born
        .links()
        .map(|(k, l, b)| {
            let denominators = if k == sister {
                (sister_energy * across(l)).recip()
            } else if l == sister {
                (sister_energy * across(k)).recip()
            } else {
                one_minus_y / (across(k) * across(l))
            };
            b * massless_dot(&born.momenta[k], &born.momenta[l]) * denominators
        })
        .sum();
    -8.0 * sum / (root_s * root_s)
}

/// `σ̂` at `ξ = 0`, `y = 1`, over `g_s²`: `8 C(mother) B/ŝ`, zero if `i` is not a gluon.
/// The common limit of [`soft`] and [`collinear`].
pub fn soft_collinear(splitting: Splitting, s: f64, born: f64) -> f64 {
    if splitting.emits_a_gluon() {
        8.0 * splitting.mother().casimir() * born / s
    } else {
        0.0
    }
}

/// The parameters of the subtraction.
///
/// [`xi_cut`](Self::xi_cut) and the two `delta` define the plus distributions (equations
/// `distrxii`, `distryij`), and with them the [n-body part](super::nbody) and the
/// [remnants](super::remnant). [`soft_range`](Self::soft_range) and
/// [`collinear_range`](Self::collinear_range) say where the counter-events are active; the
/// prefactors contain the logarithms that make up for a difference between a
/// distribution and its range. No physical result depends on any of the five.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Subtraction {
    /// `ξ_cut`, in `(0, 1]`.
    pub xi_cut: f64,
    /// `δ_I`, for an incoming `j`, in `(0, 2]`.
    pub delta_initial: f64,
    /// `δ_O`, for an outgoing `j`, in `(0, 2]`.
    pub delta_final: f64,
    /// `ξ_Scut`: the soft counter-event exists for `ξ` up to here.
    pub soft_range: f64,
    /// `δ_S`: the collinear counter-event exists for `y > 1 − δ_S`.
    pub collinear_range: f64,
}

/// Those compiled into aMC@NLO (`fks_powers.inc`).
impl Default for Subtraction {
    fn default() -> Self {
        Self {
            xi_cut: 0.5,
            delta_initial: 1.0,
            delta_final: 1.0,
            soft_range: 0.5,
            collinear_range: 1.0,
        }
    }
}

/// What one configuration of a point is sampled with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measure {
    /// `ξ` of this configuration.
    pub xi: f64,
    /// The largest `ξ` at this configuration's `y`.
    pub xi_max: f64,
    /// `ξ_max − ξ_min`: `ξ` per unit of the variable it is sampled in, whose own
    /// Jacobian is in [`jacobian`](Self::jacobian).
    pub range: f64,
    /// Everything that multiplies `|M|²` except `ξ dξ`: the Born measure, the emission
    /// measure at this configuration's `ξ` and `y`, the flux `1/(2ŝ)`, the sampling
    /// Jacobians and the symmetry factor of the sector.
    pub jacobian: f64,
    /// `ŝ`.
    pub s: f64,
}

impl Measure {
    /// For a configuration that the phase space does not have at the point, as where a
    /// lower bound on `ŝ` excludes the soft one: every weight made with it is zero.
    pub const ABSENT: Self = Self {
        xi: 0.5,
        xi_max: 0.5,
        range: 0.5,
        jacobian: 0.0,
        s: 1.0,
    };
}

/// A point of a sector: the event and the three counter-events made from the same random
/// numbers. The soft-collinear one can only exist where the soft and the collinear do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointMeasures {
    /// `1 − y` of the event.
    pub one_minus_y: f64,
    pub event: Measure,
    /// Its `ξ`, `ξ_max` and range are not used: with the event's `y`, the last two are
    /// the event's.
    pub soft: Measure,
    pub collinear: Measure,
    /// Its `ξ`, `ξ_max` and range are not used: the last two are the collinear
    /// configuration's.
    pub soft_collinear: Measure,
}

/// The weights of `S σ̂` at the four configurations. A counter-event that does not exist
/// at the point has zero.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Prefactors {
    pub real: f64,
    pub soft: f64,
    pub collinear: f64,
    pub soft_collinear: f64,
}

impl Subtraction {
    /// The `δ` of a sector's plus distribution in `y`.
    pub fn delta(&self, splitting: Splitting) -> f64 {
        if splitting.is_initial() {
            self.delta_initial
        } else {
            self.delta_final
        }
    }

    /// Whether the soft counter-event exists (`compute_soft_counter_term`).
    pub fn is_soft(&self, point: &PointMeasures) -> bool {
        point.event.xi <= self.soft_range
    }

    /// Whether the collinear counter-event exists, and with it the
    /// [remnant](super::remnant) (`compute_collinear_counter_term`).
    pub fn is_collinear(&self, point: &PointMeasures) -> bool {
        point.one_minus_y < self.collinear_range
    }

    /// Whether the soft-collinear counter-event exists, and with it its remnant
    /// (`compute_soft_collinear_counter_term`).
    pub fn is_soft_collinear(&self, point: &PointMeasures) -> bool {
        point.collinear.xi < self.soft_range && self.is_collinear(point)
    }

    /// `f_R`, `f_S`, `f_C`, `f_SC` of `compute_prefactors_n1body`. With
    /// `m = min(ξ_max, ξ_Scut)` and the collinear configuration's quantities primed,
    ///
    /// ```text
    /// f_R  = J_R  Δ/(ξ(1−y))
    /// f_S  = J_S  [Δ/ξ + (Δ/m) ln(ξ_cut/m)] / (1−y)
    /// f_C  = J_C  (Δ'/ξ') [1/(1−y) + ln(δ/δ_S)/δ_S]
    /// f_SC = J_SC [Δ'/ξ' + (Δ'/m') ln(ξ_cut/m')] [1/(1−y) + ln(δ/δ_S)/δ_S]
    /// ```
    ///
    /// The four diverge separately as `ξ → 0` and `y → 1`.
    pub fn prefactors(&self, splitting: Splitting, point: &PointMeasures) -> Prefactors {
        let in_xi = |m: &Measure| m.range / m.xi;
        let in_y = point.one_minus_y.recip();
        let in_y_subtracted =
            in_y + (self.delta(splitting) / self.collinear_range).ln() / self.collinear_range;
        let PointMeasures {
            event, collinear, ..
        } = point;
        let gate = |active: bool, value: f64| if active { value } else { 0.0 };
        Prefactors {
            real: event.jacobian * in_xi(event) * in_y,
            soft: gate(
                self.is_soft(point),
                point.soft.jacobian * (in_xi(event) + self.soft_remainder(event)) * in_y,
            ),
            collinear: gate(
                self.is_collinear(point),
                collinear.jacobian * in_xi(collinear) * in_y_subtracted,
            ),
            soft_collinear: gate(
                self.is_soft_collinear(point),
                point.soft_collinear.jacobian
                    * (in_xi(collinear) + self.soft_remainder(collinear))
                    * in_y_subtracted,
            ),
        }
    }

    /// The prefactors of the same four configurations at every `ξ` and `y`, and without
    /// the logarithms: what the event's `f_R` becomes at the limits. A shower's
    /// counterterm is replaced by the limits with these (`f_s_MC_H`, `f_c_MC_H` and
    /// `f_sc_MC_H` of `compute_prefactors_n1body`).
    pub fn bare_prefactors(point: &PointMeasures) -> Prefactors {
        let in_xi = |m: &Measure| m.range / m.xi;
        let in_y = point.one_minus_y.recip();
        let PointMeasures {
            event,
            soft,
            collinear,
            soft_collinear,
            ..
        } = point;
        Prefactors {
            real: event.jacobian * in_xi(event) * in_y,
            soft: soft.jacobian * in_xi(event) * in_y,
            collinear: collinear.jacobian * in_xi(collinear) * in_y,
            soft_collinear: soft_collinear.jacobian * in_xi(collinear) * in_y,
        }
    }

    /// `min(ξ_max, ξ_Scut)`: where the soft counter-event's range ends.
    pub(super) fn soft_end(&self, measure: &Measure) -> f64 {
        measure.xi_max.min(self.soft_range)
    }

    /// `(Δ/m) ln(ξ_cut/m)`: `∫ dξ/ξ` from the end of the counter-event's range to
    /// `ξ_cut`, spread evenly over that range.
    pub(super) fn soft_remainder(&self, measure: &Measure) -> f64 {
        let end = self.soft_end(measure);
        measure.range / end * (self.xi_cut / end).ln()
    }
}

/// `g_s²/8π²` is `α_s/2π`.
pub(in crate::nlo::fks) const ALPHA_S_OVER_2PI: f64 = 1.0 / (8.0 * PI * PI);

#[cfg(test)]
mod tests;

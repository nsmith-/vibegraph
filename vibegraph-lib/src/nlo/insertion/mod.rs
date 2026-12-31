//! The integrated dipoles: the `I` insertion operator and the `K` and `P`
//! flavour kernels, for massless partons.
//!
//! The dipoles' integrals over the emission, plus the collinear counterterm of
//! the parton densities, are added back to the Born process as operators that
//! act on its colour (equation `dsahad`):
//!
//! ```text
//! ∫_m ⟨B| I(ε) |B⟩ + Σ_{a'} ∫₀¹dx ∫_m ⟨B(x p_a)| K^{a,a'}(x) + P^{a,a'}(x p_a, x; μF²) |B(x p_a)⟩
//! ```
//!
//! plus the same `x` term for the other beam. Everything here is a function of
//! one Born point; phase space, parton densities and sampling are the caller's.
//!
//! # Normalisation
//!
//! * **Born input.** `B` and `B_ik = ⟨M|T_i·T_k|M⟩` are colour- and
//!   helicity-**summed**, as `BoundAmplitude::eval_color_correlated_m2` returns
//!   them. No average, flux or symmetry factor is applied.
//! * **`I`.** The coefficients of [`LaurentCoefficients`] multiply
//!   `(αs/2π) · (4π)^ε/Γ(1−ε)`, in conventional dimensional regularisation
//!   (`d = 4 − 2ε`) with MS-bar `αs`. The renormalisation scale stays inside:
//!   `(4πμR²/(2p_i·p_k))^ε = (4π)^ε [1 + ε L + ½ε²L² + …]`, `L =
//!   ln(μR²/(2p_i·p_k))`, is expanded and only `(4π)^ε` is factored, so the
//!   `1/ε` coefficient has the `L` terms and the finite part `½L²` and `L`. A
//!   one-loop amplitude `2 Re⟨M₀|M₁⟩`, summed like `B` and written with the same
//!   factor, cancels the poles coefficient by coefficient, and the finite
//!   parts then add. A one-loop finite part quoted with another factor, such as
//!   `(4πμ²/Q²)^ε/Γ(1−ε)`, must be re-expanded first. `B` stands for the Born
//!   in `d` dimensions; its `O(ε)` terms cancel in the sum and are dropped on
//!   both sides.
//! * **`K` and `P`.** Distributions in `x` in units of `αs/2π`, in the MS-bar
//!   factorisation scheme (the paper's `K_{F.S.}` is zero).
//! * **Initial-state colour average.** The results of
//!   [`BornPoint::k_operator`] and [`BornPoint::p_operator`] are normalised as a
//!   colour-summed squared amplitude of the process with the **real** incoming
//!   parton `a`: where `a` and the Born's incoming parton `a'` differ, they
//!   already contain `n_c(a)/n_c(a')` ([`color_average_ratio`]). The caller
//!   averages over the colours (and two helicities) of `a`, not of `a'`, and
//!   applies no further factor. The bare kernels of [`kernels`] do not contain
//!   it.
//! * **Flux.** The Born cross section in the `x` terms is the whole one for an
//!   incoming `x p_a`, including its flux factor `1/(4 x p_a·p_b)`.
//!
//! Equation labels are those of the paper's LaTeX source (hep-ph/9605323).

use num_rational::Ratio;

use crate::helas::color::ColoredLegPairs;
use crate::helas::LorentzVector;
use crate::nlo::dipole::kernels::InitialSplitting;
use crate::nlo::dipole::kinematics::massless_dot;

pub(crate) mod distribution;
pub(crate) mod kernels;
pub(crate) mod restriction;

use distribution::PlusDistribution;
use kernels::{color_average_ratio, emitter, incoming, Parton};

/// Number of incoming legs, which come first.
const N_INCOMING: usize = 2;

/// Coefficients of `1/ε²`, `1/ε` and 1, multiplying
/// `(αs/2π) · (4π)^ε/Γ(1−ε)`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LaurentCoefficients {
    pub double_pole: f64,
    pub single_pole: f64,
    pub finite: f64,
}

/// A point of a `2 → n` Born process with its colour-correlated squared
/// amplitudes.
#[derive(Clone, Copy, Debug)]
pub struct BornPoint<'a> {
    /// The coloured legs and the numbering of their pairs.
    pub pairs: &'a ColoredLegPairs,
    /// Every leg's physical momentum, incoming first; an incoming leg whose
    /// momentum is rescaled by `x` enters with the rescaled one.
    pub momenta: &'a [LorentzVector<f64>],
    /// `B`, colour- and helicity-summed.
    pub born: f64,
    /// `B_ik` in the numbering of `pairs`, summed the same way.
    pub correlated: &'a [f64],
}

impl BornPoint<'_> {
    /// The coloured leg `leg`; `None` for a colourless one.
    pub(crate) fn parton(&self, leg: usize) -> Option<Parton> {
        let casimir = self.pairs.casimir(leg)?;
        if casimir == Ratio::new(4, 3) {
            Some(Parton::Quark)
        } else if casimir == Ratio::from_integer(3) {
            Some(Parton::Gluon)
        } else {
            panic!("leg {leg} has T² = {casimir}, which is neither a quark nor a gluon")
        }
    }

    /// `B_ik`, in either order; `None` where either leg is colourless.
    fn b(&self, i: usize, k: usize) -> Option<f64> {
        self.pairs.index(i, k).map(|pair| self.correlated[pair])
    }

    /// `2 p_i·p_k`, positive whichever way the legs point.
    fn invariant(&self, i: usize, k: usize) -> f64 {
        2.0 * massless_dot(&self.momenta[i], &self.momenta[k])
    }

    /// `⟨B| I(ε) |B⟩` through `O(ε⁰)`: equations `insop` and `iee`, or `i0pp` with
    /// incoming partons (`Iapp` for both), with `𝒱_i(ε)` of equation `calvexp`.
    ///
    /// Every coloured leg, incoming or outgoing, is an emitter with every other
    /// as its spectator. `n_f` counts the massless quark flavours a gluon splits
    /// into. The module's introduction fixes the prefactor.
    pub fn i_operator(&self, mu_r2: f64, n_f: u32) -> LaurentCoefficients {
        let mut sum = LaurentCoefficients::default();
        for &i in self.pairs.legs() {
            let parton = self.parton(i).expect("a coloured leg");
            let casimir = parton.casimir();
            // 𝒱_i/T_i² = 1/ε² + collinear/ε + constant.
            let collinear = parton.gamma(n_f) / casimir;
            let constant = collinear + parton.k(n_f) / casimir - std::f64::consts::PI.powi(2) / 3.0;
            for &k in self.pairs.legs() {
                let Some(b_ik) = self.b(i, k) else { continue };
                let log = (mu_r2 / self.invariant(i, k)).ln();
                sum.double_pole -= b_ik;
                sum.single_pole -= b_ik * (log + collinear);
                sum.finite -= b_ik * (0.5 * log * log + collinear * log + constant);
            }
        }
        sum
    }

    /// `⟨B| K^{a,a'}(x) |B⟩` in units of `αs/2π`, equation `kdefhad`, where the
    /// Born's incoming leg `leg` is `a'` and `splitting` says which `a` it came
    /// from.
    ///
    /// With a colourless other beam the `T_b` term is absent and this is equation
    /// `kdef`. `x` enters only as the argument of the distribution.
    ///
    /// # Panics
    ///
    /// If `leg` is not an incoming leg carrying the splitting's Born parton.
    pub(crate) fn k_operator(
        &self,
        leg: usize,
        splitting: InitialSplitting,
        n_f: u32,
    ) -> PlusDistribution {
        self.check(leg, splitting);
        let casimir = emitter(splitting).casimir();
        let mut sum = kernels::k_bar(splitting, n_f) * self.born;
        if incoming(splitting) == emitter(splitting) {
            for i in self.outgoing() {
                let parton = self.parton(i).expect("a coloured leg");
                let b_ia = self.b(i, leg).expect("two coloured legs");
                sum +=
                    kernels::final_state_recoil() * (b_ia * parton.gamma(n_f) / parton.casimir());
            }
        }
        if let Some(b_ba) = self.b(N_INCOMING - 1 - leg, leg) {
            sum += kernels::k_tilde(splitting) * (-b_ba / casimir);
        }
        sum * color_average_ratio(splitting)
    }

    /// `⟨B| P^{a,a'}(x p_a, x; μF²) |B⟩` in units of `αs/2π`, equations `pdef` and
    /// `pdefpp`, with the arguments of [`k_operator`](Self::k_operator).
    ///
    /// The `x p_a` in the logarithms is the Born leg's own momentum, so the
    /// coefficients depend on `x` only through the Born point.
    ///
    /// # Panics
    ///
    /// If `leg` is not an incoming leg carrying the splitting's Born parton.
    pub(crate) fn p_operator(
        &self,
        leg: usize,
        splitting: InitialSplitting,
        mu_f2: f64,
        n_f: u32,
    ) -> PlusDistribution {
        self.check(leg, splitting);
        let logs: f64 = self
            .pairs
            .legs()
            .iter()
            .filter_map(|&i| {
                let b_ia = self.b(i, leg)?;
                Some(b_ia * (mu_f2 / self.invariant(i, leg)).ln())
            })
            .sum();
        kernels::splitting_function(splitting, n_f)
            * (logs / emitter(splitting).casimir() * color_average_ratio(splitting))
    }

    fn outgoing(&self) -> impl Iterator<Item = usize> + '_ {
        self.pairs
            .legs()
            .iter()
            .copied()
            .filter(|&leg| leg >= N_INCOMING)
    }

    fn check(&self, leg: usize, splitting: InitialSplitting) {
        assert!(leg < N_INCOMING, "leg {leg} is not incoming");
        assert_eq!(
            self.parton(leg),
            Some(emitter(splitting)),
            "{splitting:?} does not feed the Born's leg {leg}"
        );
    }
}

#[cfg(test)]
mod tests;

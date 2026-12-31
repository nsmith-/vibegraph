//! What a [`DipoleCut`] changes in the integrated dipoles.
//!
//! Restricting a dipole to splitting variables below `α` removes from its integral
//! a region without soft or collinear singularity, so the change is finite, needs
//! no regulator and is `−∫_{variable > α}` of the four-dimensional dipole. The four
//! functions of this module are those integrals of the spin-averaged kernels, per
//! `αs/2π`; [`BornPoint::i_restriction`] and [`BornPoint::k_restriction`] sum them
//! over the dipoles of a Born point with their colour correlations. Both are exactly
//! zero at `α = 1`, and both are **added** to the results of
//! [`i_operator`](BornPoint::i_operator) and [`k_operator`](BornPoint::k_operator).
//! The `P` operator does not change.
//!
//! # Relation to the printed operators
//!
//! Equations 14 to 20 of hep-ph/0307268 (its `I(α; ε)` and `K(x, α)`) use one `α` and
//! give every leg of `I` the constant `K_i(α) = K_i − T_i² ln²α + γ_i(α − 1 − ln α)`,
//! which `K` compensates at `x = 1` where an incoming parton is involved. Here each
//! dipole's change stays where the dipole's integral is: only final–final dipoles are
//! in `I`, everything with an incoming parton is a function of `x < 1` in `K`, and
//! each [`Configuration`] can have its own `α`. With one `α`, colour conservation
//! turns one form into the other.

use std::ops::Mul;

use super::kernels::{color_average_ratio, dimension_four, emitter, incoming, Parton};
use super::{BornPoint, N_INCOMING};
use crate::nlo::dipole::cut::{Configuration, DipoleCut};
use crate::nlo::dipole::kernels::InitialSplitting;

/// `∫_α^1 dy (1−y)/y ∫₀¹dz̃ ⟨V⟩`, summed over what the outgoing `parton` splits
/// into: `T² ln²α − γ(α − 1 − ln α)`, minus the `α` terms of equation `calvexp` of
/// hep-ph/9806317.
pub fn final_final(parton: Parton, alpha: f64, n_f: u32) -> f64 {
    let log = alpha.ln();
    parton.casimir() * log * log - parton.gamma(n_f) * (alpha - 1.0 - log)
}

/// `Θ(1−x > α)/(1−x) ∫₀¹dz̃ ⟨V⟩`, summed over what the outgoing `parton` splits
/// into, with an incoming spectator.
pub fn final_initial(parton: Parton, alpha: f64, n_f: u32, x: f64) -> f64 {
    let one_minus_x = 1.0 - x;
    if one_minus_x <= alpha {
        return 0.0;
    }
    let log = (one_minus_x.recip()).ln_1p();
    (2.0 * parton.casimir() * log - parton.gamma(n_f)) / one_minus_x
}

/// `∫_α^1 du/u ⟨V⟩` of an incoming emitter with an outgoing spectator.
pub fn initial_final(splitting: InitialSplitting, alpha: f64, x: f64) -> f64 {
    let kernel = dimension_four(splitting);
    let one_minus_x = 1.0 - x;
    // ln[(1+α−x) / (α(2−x))], which vanishes linearly at x = 1.
    let log = (one_minus_x * (1.0 - alpha) / (alpha * (2.0 - x))).ln_1p();
    let soft = if one_minus_x > 0.0 {
        kernel.soft * log / one_minus_x
    } else {
        kernel.soft * (1.0 - alpha) / alpha
    };
    soft - kernel.regular(x) * alpha.ln()
}

/// `∫_α^{1−x} dṽ/ṽ ⟨V⟩` of an incoming emitter with an incoming spectator.
pub fn initial_initial(splitting: InitialSplitting, alpha: f64, x: f64) -> f64 {
    let one_minus_x = 1.0 - x;
    if one_minus_x <= alpha {
        return 0.0;
    }
    let kernel = dimension_four(splitting);
    (one_minus_x / alpha).ln() * (kernel.regular(x) + kernel.soft / one_minus_x)
}

/// The change of [`BornPoint::k_operator`], a function of `0 < x < 1` that adds to
/// [`PlusDistribution::above`](super::distribution::PlusDistribution::above) and
/// has neither a plus part nor a `δ(1−x)`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct KRestriction {
    splitting: InitialSplitting,
    cut: DipoleCut,
    n_f: u32,
    /// `Σ_i B_ia/T_i²` over the outgoing quarks and gluons `i`.
    from_quarks: f64,
    from_gluons: f64,
    /// `Σ_k B_ka/T_a²` over the outgoing `k`.
    initial_final: f64,
    /// `B_ba/T_a²`.
    initial_initial: f64,
}

impl KRestriction {
    /// The value at `x`, in units of `αs/2π`.
    pub fn at(&self, x: f64) -> f64 {
        let alpha = |configuration| self.cut.alpha(configuration);
        let mut sum = 0.0;
        for (parton, correlated) in [
            (Parton::Quark, self.from_quarks),
            (Parton::Gluon, self.from_gluons),
        ] {
            if correlated != 0.0 {
                let alpha = alpha(Configuration::FinalInitial);
                sum += correlated * final_initial(parton, alpha, self.n_f, x);
            }
        }
        if self.initial_final != 0.0 {
            let alpha = alpha(Configuration::InitialFinal);
            sum += self.initial_final * initial_final(self.splitting, alpha, x);
        }
        if self.initial_initial != 0.0 {
            let alpha = alpha(Configuration::InitialInitial);
            sum += self.initial_initial * initial_initial(self.splitting, alpha, x);
        }
        sum
    }
}

impl Mul<f64> for KRestriction {
    type Output = Self;

    fn mul(self, scale: f64) -> Self {
        Self {
            from_quarks: self.from_quarks * scale,
            from_gluons: self.from_gluons * scale,
            initial_final: self.initial_final * scale,
            initial_initial: self.initial_initial * scale,
            ..self
        }
    }
}

impl BornPoint<'_> {
    /// The change of the finite part of [`i_operator`](Self::i_operator) under
    /// `cut`, from the final–final dipoles. The poles do not change.
    pub(crate) fn i_restriction(&self, cut: &DipoleCut, n_f: u32) -> f64 {
        self.outgoing()
            .map(|i| self.i_restriction_of(i, cut, n_f))
            .sum()
    }

    /// The part of [`i_restriction`](Self::i_restriction) with the outgoing coloured
    /// leg `i` as the emitter.
    pub(crate) fn i_restriction_of(&self, i: usize, cut: &DipoleCut, n_f: u32) -> f64 {
        let alpha = cut.alpha(Configuration::FinalFinal);
        if alpha == 1.0 {
            return 0.0;
        }
        let parton = self.parton(i).expect("a coloured leg");
        let correlated: f64 = self.outgoing().filter_map(|k| self.b(i, k)).sum();
        correlated / parton.casimir() * final_final(parton, alpha, n_f)
    }

    /// The change of [`k_operator`](Self::k_operator) under `cut`, from every dipole
    /// in which the incoming leg `leg` is the emitter or the spectator, normalised
    /// as `k_operator` is and with the same arguments.
    ///
    /// # Panics
    ///
    /// If `leg` is not an incoming leg carrying the splitting's Born parton.
    pub(crate) fn k_restriction(
        &self,
        leg: usize,
        splitting: InitialSplitting,
        cut: &DipoleCut,
        n_f: u32,
    ) -> KRestriction {
        self.check(leg, splitting);
        let ratio = color_average_ratio(splitting);
        let casimir = emitter(splitting).casimir();
        let from = |parton: Parton| -> f64 {
            self.outgoing()
                .filter(|&i| self.parton(i) == Some(parton))
                .filter_map(|i| self.b(i, leg))
                .sum::<f64>()
                / parton.casimir()
                * ratio
        };
        // The spectator of a final-state splitting keeps its flavour.
        let spectator = incoming(splitting) == emitter(splitting);
        let from = |parton| if spectator { from(parton) } else { 0.0 };
        KRestriction {
            splitting,
            cut: *cut,
            n_f,
            from_quarks: from(Parton::Quark),
            from_gluons: from(Parton::Gluon),
            initial_final: self.outgoing().filter_map(|k| self.b(k, leg)).sum::<f64>() / casimir
                * ratio,
            initial_initial: self.b(N_INCOMING - 1 - leg, leg).unwrap_or(0.0) / casimir * ratio,
        }
    }
}

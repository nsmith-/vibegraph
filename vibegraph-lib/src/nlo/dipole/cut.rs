//! A restriction of the dipoles' phase space.
//!
//! A dipole is needed only near the limit it describes. Keeping it where its
//! splitting variable is at most `α ∈ (0, 1]` leaves the subtraction local and
//! changes the dipole's integral by finite terms, so a cross section must not
//! depend on `α` (hep-ph/9806317 for outgoing partons, equation `dipole-terms` of
//! hep-ph/0307268 for incoming ones):
//!
//! | configuration | kept for |
//! |---|---|
//! | final–final | `y_ij,k ≤ α` |
//! | final–initial | `1 − x_ij,a ≤ α` |
//! | initial–final | `u_i ≤ α` |
//! | initial–initial | `ṽ_i ≤ α` |
//!
//! The same [`DipoleCut`] has to reach the dipoles
//! ([`BoundSubtraction::set_cut`](crate::nlo::subtraction::BoundSubtraction::set_cut))
//! and their integrals ([`crate::nlo::insertion::restriction`]).

use thiserror::Error;

/// The states of a dipole's emitter and spectator, in that order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Configuration {
    FinalFinal,
    FinalInitial,
    InitialFinal,
    InitialInitial,
}

impl Configuration {
    pub const ALL: [Self; 4] = [
        Self::FinalFinal,
        Self::FinalInitial,
        Self::InitialFinal,
        Self::InitialInitial,
    ];
}

#[derive(Clone, Copy, Debug, Error, PartialEq)]
#[error("the dipole cut parameter must be in (0, 1], not {0}")]
pub struct InvalidDipoleCut(f64);

/// The cut parameter `α` of each [`Configuration`]. The default, 1 everywhere, is
/// the unrestricted subtraction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DipoleCut {
    alpha: [f64; 4],
}

impl Default for DipoleCut {
    fn default() -> Self {
        Self { alpha: [1.0; 4] }
    }
}

impl DipoleCut {
    /// One `α` for every dipole.
    ///
    /// # Errors
    ///
    /// `alpha` outside `(0, 1]`.
    pub fn uniform(alpha: f64) -> Result<Self, InvalidDipoleCut> {
        Configuration::ALL
            .into_iter()
            .try_fold(Self::default(), |cut, c| cut.with(c, alpha))
    }

    /// This cut with the `α` of one configuration replaced.
    ///
    /// # Errors
    ///
    /// `alpha` outside `(0, 1]`.
    pub fn with(
        mut self,
        configuration: Configuration,
        alpha: f64,
    ) -> Result<Self, InvalidDipoleCut> {
        if !(alpha > 0.0 && alpha <= 1.0) {
            return Err(InvalidDipoleCut(alpha));
        }
        self.alpha[configuration as usize] = alpha;
        Ok(self)
    }

    pub fn alpha(&self, configuration: Configuration) -> f64 {
        self.alpha[configuration as usize]
    }

    /// Whether a dipole is kept at `variable`, the splitting variable of its
    /// configuration. At `α = 1` it always is, whatever the variable's rounding.
    pub fn keeps(&self, configuration: Configuration, variable: f64) -> bool {
        let alpha = self.alpha(configuration);
        alpha == 1.0 || variable <= alpha
    }
}

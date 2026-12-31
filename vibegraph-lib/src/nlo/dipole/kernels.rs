//! Splitting kernels of the dipoles in four dimensions.
//!
//! A kernel is the matrix `V` of the paper, in the spin space of the dipole's
//! emitter, at `ε = 0` and divided by `8π αs`. Its colour factor (`C_F`, `C_A`
//! or `T_R`, with the leading 2 of the `C_A` kernels) is **inside**.
//! Everything else of the dipole formulae (`dipff`, `dipfi`, `dipif`, `dipiif`)
//! is the caller's:
//!
//! ```text
//! D = − 8π αs · 1/(2 p·p') · 1/x · ⟨B| (T_spectator·T_emitter / T²_emitter) V |B⟩
//! ```
//!
//! with `p·p'` the `pair_invariant` of the momentum map, the `1/x` present in
//! every configuration but final–final, and `T²_emitter` equal to `C_F` for a
//! quark and `C_A` for a gluon.
//!
//! The paper's states carry `1/√n_c` for each incoming parton (`ketin`). With
//! colour-**summed** matrix elements on both sides, a dipole whose incoming
//! parton changes colour representation therefore needs a further factor
//! `n_c(a)/n_c(ãi)`: 8/3 for [`InitialSplitting::GluonToQuark`] and 3/8 for
//! [`InitialSplitting::QuarkToGluon`]. The corresponding spin factor is 1 in
//! four dimensions.
//!
//! Every quark case holds for the antiquark as well.
//!
//! Equation labels below are those of the paper's LaTeX source
//! (hep-ph/9605323).

use super::kinematics::{FinalFinal, FinalInitial, InitialFinal, InitialInitial};
use crate::helas::repr::lorentz::LorentzVector;

/// Colour charge squared of a quark, `(N_c² − 1)/(2N_c)`.
pub const C_F: f64 = 4.0 / 3.0;
/// Colour charge squared of a gluon, `N_c`.
pub const C_A: f64 = 3.0;
/// Normalisation of the fundamental generators, `Tr(t^a t^b) = T_R δ^{ab}`.
pub const T_R: f64 = 0.5;

/// The spin matrix of an emitter.
///
/// For a quark it is `diagonal · δ_{ss'}`. For a gluon it is
/// `diagonal · (−g^{μν}) + coefficient · q^μ q^ν` with the [`SpinCorrelation`]'s
/// coefficient and vector.
#[derive(Clone, Copy, Debug)]
pub struct Kernel {
    pub diagonal: f64,
    /// Present exactly when the emitter is a gluon.
    pub correlation: Option<SpinCorrelation>,
}

/// The azimuth-dependent part of a gluon emitter's kernel,
/// `coefficient · q^μ q^ν`.
#[derive(Clone, Copy, Debug)]
pub struct SpinCorrelation {
    /// Dimensionless; negative for `g → q q̄`, positive for the other cases.
    pub coefficient: f64,
    /// Real, dimensionless, `q² = −1` and orthogonal to the mapped emitter
    /// momentum. Its component along that momentum is arbitrary and drops out of
    /// a gauge-invariant contraction.
    pub q: LorentzVector<f64>,
}

impl Kernel {
    fn quark(diagonal: f64) -> Self {
        Self {
            diagonal,
            correlation: None,
        }
    }

    fn gluon(diagonal: f64, coefficient: f64, q: LorentzVector<f64>) -> Self {
        Self {
            diagonal,
            correlation: Some(SpinCorrelation { coefficient, q }),
        }
    }

    /// The average over the emitter's two polarisations.
    #[cfg(test)]
    pub fn spin_average(&self) -> f64 {
        self.diagonal + self.correlation.map_or(0.0, |c| 0.5 * c.coefficient)
    }
}

/// Splitting of an outgoing emitter into the ordered pair `(i, j)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FinalSplitting {
    /// `q → q(i) g(j)`; the emitter is a quark.
    QuarkGluon,
    /// `g → q(i) q̄(j)`; the emitter is a gluon and the kernel symmetric.
    QuarkAntiquark,
    /// `g → g(i) g(j)`; the emitter is a gluon and the kernel symmetric.
    GluonGluon,
}

impl FinalSplitting {
    /// Kernel with an outgoing spectator: equations `Vqigjk`, `vqbqk`, `vggk`.
    pub fn final_final(self, point: &FinalFinal) -> Kernel {
        let FinalFinal { y, z_i, z_j, .. } = *point;
        // 1 − z̃_i(1−y) and 1 − z̃_j(1−y).
        self.kernel(z_i, z_j, z_j + z_i * y, z_i + z_j * y, point.q)
    }

    /// Kernel with an incoming spectator: equations `Vqigja` and `Vqibqja`, and
    /// the unlabelled gluon–gluon one between them.
    pub fn final_initial(self, point: &FinalInitial) -> Kernel {
        let FinalInitial {
            one_minus_x,
            z_i,
            z_j,
            ..
        } = *point;
        // 1 − z̃_i + (1−x) and 1 − z̃_j + (1−x).
        self.kernel(z_i, z_j, z_j + one_minus_x, z_i + one_minus_x, point.q)
    }

    /// The two spectator cases differ only in the denominators that become
    /// small when `j` (`soft_j`) or `i` (`soft_i`) is soft.
    ///
    /// The paper's `(1/p_i·p_j)(z̃_i p_i − z̃_j p_j)^μ(…)^ν` is
    /// `2 z̃_i z̃_j q^μ q^ν` in terms of the unit vector.
    fn kernel(self, z_i: f64, z_j: f64, soft_j: f64, soft_i: f64, q: LorentzVector<f64>) -> Kernel {
        match self {
            Self::QuarkGluon => Kernel::quark(C_F * (2.0 / soft_j - (1.0 + z_i))),
            Self::QuarkAntiquark => Kernel::gluon(T_R, -4.0 * T_R * z_i * z_j, q),
            Self::GluonGluon => Kernel::gluon(
                2.0 * C_A * (1.0 / soft_j + 1.0 / soft_i - 2.0),
                4.0 * C_A * z_i * z_j,
                q,
            ),
        }
    }
}

/// Splitting of the incoming parton `a` into the emitter `ãi`, which enters the
/// Born process, and the outgoing parton `i`. Named by what `a` and `ãi` are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum InitialSplitting {
    /// `q(a) → q g(i)`.
    QuarkToQuark,
    /// `g(a) → q q̄(i)`.
    GluonToQuark,
    /// `q(a) → g q(i)`; the emitter is a gluon.
    QuarkToGluon,
    /// `g(a) → g g(i)`; the emitter is a gluon.
    GluonToGluon,
}

impl InitialSplitting {
    /// Kernel with an outgoing spectator: equations `Vqagik`, `Vqagik1`, the
    /// unlabelled `q_a q_i` one after it, and `Vgagik`.
    pub fn initial_final(self, point: &InitialFinal) -> Kernel {
        self.kernel(
            point.x,
            point.one_minus_x,
            point.one_minus_x + point.u_i,
            point.q,
        )
    }

    /// Kernel with an incoming spectator: equations `Vqagib`, the unlabelled
    /// `g_a q̄_i` and `q_a q_i` ones after it, and `Vgagib`.
    pub fn initial_initial(self, point: &InitialInitial) -> Kernel {
        self.kernel(point.x, point.one_minus_x, point.one_minus_x, point.q)
    }

    /// The two spectator cases differ only in the denominator that becomes small
    /// when `i` is soft (`soft`).
    ///
    /// In terms of the unit vector, the paper's tensors
    /// `u(1−u)/(p_i·p_k) (p_i/u − p_k/(1−u))^μ(…)^ν` and
    /// `p_a·p_b/(p_i·p_a p_i·p_b) (p_i − (p_i·p_a/p_b·p_a) p_b)^μ(…)^ν` are both
    /// `2 q^μ q^ν`.
    fn kernel(self, x: f64, one_minus_x: f64, soft: f64, q: LorentzVector<f64>) -> Kernel {
        match self {
            Self::QuarkToQuark => Kernel::quark(C_F * (2.0 / soft - (1.0 + x))),
            Self::GluonToQuark => Kernel::quark(T_R * (1.0 - 2.0 * x * one_minus_x)),
            Self::QuarkToGluon => Kernel::gluon(C_F * x, 4.0 * C_F * one_minus_x / x, q),
            Self::GluonToGluon => Kernel::gluon(
                2.0 * C_A * (1.0 / soft - 1.0 + x * one_minus_x),
                4.0 * C_A * one_minus_x / x,
                q,
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::f64::consts::PI;

    use rand::{Rng, SeedableRng};
    use rand_chacha::ChaCha8Rng;

    use super::super::kinematics::{
        massless_dot, FinalFinalEmission, FinalInitialEmission, InitialFinalEmission,
        InitialInitialEmission, TransverseBasis,
    };
    use super::*;
    use crate::helas::repr::lorentz::VectorRepr;

    type Momentum = LorentzVector<f64>;

    const FINAL: [FinalSplitting; 3] = [
        FinalSplitting::QuarkGluon,
        FinalSplitting::QuarkAntiquark,
        FinalSplitting::GluonGluon,
    ];
    const INITIAL: [InitialSplitting; 4] = [
        InitialSplitting::QuarkToQuark,
        InitialSplitting::GluonToQuark,
        InitialSplitting::QuarkToGluon,
        InitialSplitting::GluonToGluon,
    ];

    fn dot(p: &Momentum, q: &Momentum) -> f64 {
        p.dot(&q.dualize())
    }

    /// A massless momentum of random direction and energy between 50 and 500.
    fn massless(rng: &mut ChaCha8Rng) -> Momentum {
        let cos: f64 = rng.random_range(-1.0..1.0);
        let phi: f64 = rng.random_range(-PI..PI);
        let sin = (1.0 - cos * cos).sqrt();
        Momentum::new(1.0, sin * phi.cos(), sin * phi.sin(), cos) * rng.random_range(50.0..500.0)
    }

    /// `V_{μν} ε^μ ε^ν` for a real polarisation (`ε² = −1`), or the diagonal
    /// element for a quark.
    fn contract(kernel: &Kernel, polarisation: &Momentum) -> f64 {
        match kernel.correlation {
            None => kernel.diagonal,
            Some(SpinCorrelation { coefficient, q }) => {
                -kernel.diagonal * polarisation.m2() + coefficient * dot(&q, polarisation).powi(2)
            }
        }
    }

    /// An Altarelli–Parisi matrix contracted with a linear polarisation at angle
    /// `angle` from the transverse momentum: `−g^{μν} → 1` and
    /// `k^μ k^ν/k² → −cos²`.
    type SplittingMatrix = fn(z: f64, angle: f64) -> f64;

    /// `hpqqep`, quark carrying `z`.
    fn p_qq(z: f64, _angle: f64) -> f64 {
        C_F * (1.0 + z * z) / (1.0 - z)
    }

    /// `hpgqep`.
    fn p_gq(z: f64, angle: f64) -> f64 {
        T_R * (1.0 - 4.0 * z * (1.0 - z) * angle.cos().powi(2))
    }

    /// `hpggep`.
    fn p_gg(z: f64, angle: f64) -> f64 {
        2.0 * C_A * (z / (1.0 - z) + (1.0 - z) / z + 2.0 * z * (1.0 - z) * angle.cos().powi(2))
    }

    /// Spin averages in four dimensions: `avhpqq`, `avhpqg`, `avhpgq`, `avhpgg`.
    fn average_qq(z: f64) -> f64 {
        C_F * (1.0 + z * z) / (1.0 - z)
    }
    fn average_qg(z: f64) -> f64 {
        C_F * (1.0 + (1.0 - z).powi(2)) / z
    }
    fn average_gq(z: f64) -> f64 {
        T_R * (1.0 - 2.0 * z * (1.0 - z))
    }
    fn average_gg(z: f64) -> f64 {
        2.0 * C_A * (z / (1.0 - z) + (1.0 - z) / z + z * (1.0 - z))
    }

    impl FinalSplitting {
        fn limit(self) -> (SplittingMatrix, fn(f64) -> f64) {
            match self {
                Self::QuarkGluon => (p_qq, average_qq),
                Self::QuarkAntiquark => (p_gq, average_gq),
                Self::GluonGluon => (p_gg, average_gg),
            }
        }
    }

    impl InitialSplitting {
        /// The incoming splitting function as the crossing of the outgoing one,
        /// `P̂_{a,ãi}(x) = ± x P̂_{ãi→a}(1/x)`, with the colour factor of the
        /// crossed process, and the average (`pqq4`, `pgq4`, `pqg4`, `pgg4` at
        /// `x < 1`).
        fn limit(self) -> (SplittingMatrix, fn(f64) -> f64) {
            match self {
                Self::QuarkToQuark => (|x, angle| -x * p_qq(1.0 / x, angle), average_qq),
                Self::GluonToQuark => (
                    // `hpqgep` at 1/x: the emitter quark radiating the gluon.
                    |x, _| T_R / C_F * x * average_qg(1.0 / x),
                    average_gq,
                ),
                Self::QuarkToGluon => (|x, angle| C_F / T_R * x * p_gq(1.0 / x, angle), average_qg),
                Self::GluonToGluon => (|x, angle| -x * p_gg(1.0 / x, angle), average_gg),
            }
        }
    }

    /// Check the approach to a collinear limit. `at(scale, φ)` gives the
    /// kernel at approach parameter `scale` with the splitting at azimuth `φ`,
    /// and the mapped emitter with the axes `φ` is measured from. The kernel, contracted
    /// with polarisations at several angles and in several gauges, must tend
    /// linearly to `matrix`, and its azimuthal average and
    /// [`Kernel::spin_average`] to `average`.
    #[track_caller]
    fn assert_collinear_limit(
        what: &str,
        fraction: f64,
        (matrix, average): (SplittingMatrix, fn(f64) -> f64),
        at: impl Fn(f64, f64) -> (Kernel, Momentum, TransverseBasis),
    ) {
        const AZIMUTHS: usize = 8;
        let azimuths = (0..AZIMUTHS).map(|n| 0.3 + 2.0 * PI * n as f64 / AZIMUTHS as f64);
        let error_at = |scale: f64| {
            let mut worst: f64 = 0.0;
            let want_average = average(fraction);
            for (polarisation_angle, gauge) in [(0.0, 0.0), (0.9, 1.0), (2.2, -3.0)] {
                let mut sum = 0.0;
                for phi in azimuths.clone() {
                    let (kernel, emitter, axes) = at(scale, phi);
                    let polarisation =
                        axes.direction(polarisation_angle) + emitter * (gauge / emitter.e());
                    let got = contract(&kernel, &polarisation);
                    let want = matrix(fraction, phi - polarisation_angle);
                    worst = worst
                        .max((got - want).abs() / want_average)
                        .max((kernel.spin_average() / want_average - 1.0).abs());
                    sum += got;
                }
                worst = worst.max((sum / AZIMUTHS as f64 / want_average - 1.0).abs());
            }
            worst
        };
        let (coarse, fine) = (error_at(1e-3), error_at(1e-6));
        assert!(fine < 1e-4, "{what}: relative error {fine:e} at 1e-6");
        assert!(
            fine < 2e-3 * coarse || fine < 1e-9,
            "{what}: {coarse:e} → {fine:e} does not fall linearly"
        );
    }

    /// Catches: a wrong colour factor, a wrong non-singular term, a wrong sign
    /// or size of the spin correlation, a vector `q` off the transverse
    /// momentum, and — through the polarisations shifted by a multiple of the
    /// emitter momentum — one not orthogonal to the emitter. Blind to terms
    /// that vanish in the limit.
    #[test]
    fn final_state_kernels_have_the_altarelli_parisi_limit() {
        let mut rng = ChaCha8Rng::seed_from_u64(21);
        for _ in 0..20 {
            let (emitter, spectator) = (massless(&mut rng), massless(&mut rng));
            let axes = TransverseBasis::new(&emitter, &spectator);
            let z = rng.random_range(0.05..0.95);
            for splitting in FINAL {
                let limit = splitting.limit();
                assert_collinear_limit(
                    &format!("{splitting:?}, outgoing spectator"),
                    z,
                    limit,
                    |scale, phi| {
                        let real = FinalFinalEmission {
                            y: scale,
                            z_j: 1.0 - z,
                            phi,
                        }
                        .emit(&emitter, &spectator);
                        let point = FinalFinal::map(&real.p_i, &real.p_j, &real.p_k);
                        (splitting.final_final(&point), point.emitter, axes)
                    },
                );
                assert_collinear_limit(
                    &format!("{splitting:?}, incoming spectator"),
                    z,
                    limit,
                    |scale, phi| {
                        let real = FinalInitialEmission {
                            one_minus_x: scale,
                            z_j: 1.0 - z,
                            phi,
                        }
                        .emit(&emitter, &spectator);
                        let point = FinalInitial::map(&real.p_i, &real.p_j, &real.p_a);
                        (splitting.final_initial(&point), point.emitter, axes)
                    },
                );
            }
        }
    }

    /// The same for an incoming emitter, against the splitting matrices crossed
    /// from the outgoing ones (`x → 1/x`) and the averages of `pqq4`…`pgg4`.
    /// The crossing is what pins the size and sign of the initial-state spin
    /// correlations, which the paper gives no separate limit for.
    #[test]
    fn initial_state_kernels_have_the_altarelli_parisi_limit() {
        let mut rng = ChaCha8Rng::seed_from_u64(22);
        for _ in 0..20 {
            let (emitter, spectator) = (massless(&mut rng), massless(&mut rng));
            let axes = TransverseBasis::new(&emitter, &spectator);
            let x = rng.random_range(0.05..0.95);
            for splitting in INITIAL {
                let limit = splitting.limit();
                assert_collinear_limit(
                    &format!("{splitting:?}, outgoing spectator"),
                    x,
                    limit,
                    |scale, phi| {
                        let real = InitialFinalEmission {
                            one_minus_x: 1.0 - x,
                            u_i: scale,
                            phi,
                        }
                        .emit(&emitter, &spectator);
                        let point = InitialFinal::map(&real.p_a, &real.p_i, &real.p_k);
                        (splitting.initial_final(&point), point.emitter, axes)
                    },
                );
                assert_collinear_limit(
                    &format!("{splitting:?}, incoming spectator"),
                    x,
                    limit,
                    |scale, phi| {
                        let real = InitialInitialEmission {
                            one_minus_x: 1.0 - x,
                            v_i: scale * (1.0 - x),
                            phi,
                        }
                        .emit(&emitter, &spectator);
                        let point = InitialInitial::map(&real.p_a, &real.p_i, &spectator);
                        (splitting.initial_initial(&point), point.emitter, axes)
                    },
                );
            }
        }
    }

    /// Catches: a soft denominator with the wrong variables, or one that crosses
    /// from outgoing to incoming spectators wrongly. Each dipole, with its
    /// propagator, `1/x` and `1/T²`, must tend to its term of `sfacdip`, and the
    /// two that exchange emitter and spectator must add up to the eikonal
    /// factor of `eikonal2` through the identity `eikid` (`cs2` when one of them
    /// is incoming). Blind to terms that are finite in the soft limit.
    #[test]
    fn dipole_pairs_have_the_eikonal_limit() {
        let mut rng = ChaCha8Rng::seed_from_u64(23);
        for _ in 0..20 {
            // Hard legs 1 and 2, in either state, and the direction of the soft
            // gluon.
            let (p1, p2, direction) = (massless(&mut rng), massless(&mut rng), massless(&mut rng));
            let angle = rng.random_range(-PI..PI);
            type Dipole<'a> = Box<dyn Fn(&Momentum) -> f64 + 'a>;

            // Kernel over the emitter's colour charge, propagator included.
            let value = |kernel: &Kernel, charge: f64, emitter: &Momentum, spectator: &Momentum| {
                let polarisation = TransverseBasis::new(emitter, spectator).direction(angle);
                contract(kernel, &polarisation) / charge
            };
            let final_final =
                |splitting: FinalSplitting, charge: f64, p: Momentum, k: Momentum| -> Dipole<'_> {
                    Box::new(move |soft| {
                        let m = FinalFinal::map(&p, soft, &k);
                        value(&splitting.final_final(&m), charge, &m.emitter, &m.spectator)
                            / (2.0 * m.pair_invariant)
                    })
                };
            let final_initial =
                |splitting: FinalSplitting, charge: f64, p: Momentum, a: Momentum| -> Dipole<'_> {
                    Box::new(move |soft| {
                        let m = FinalInitial::map(&p, soft, &a);
                        value(
                            &splitting.final_initial(&m),
                            charge,
                            &m.emitter,
                            &m.spectator,
                        ) / (2.0 * m.pair_invariant * m.x)
                    })
                };
            let initial_final = |splitting: InitialSplitting,
                                 charge: f64,
                                 a: Momentum,
                                 k: Momentum|
             -> Dipole<'_> {
                Box::new(move |soft| {
                    let m = InitialFinal::map(&a, soft, &k);
                    value(
                        &splitting.initial_final(&m),
                        charge,
                        &m.emitter,
                        &m.spectator,
                    ) / (2.0 * m.pair_invariant * m.x)
                })
            };
            let initial_initial = |splitting: InitialSplitting,
                                   charge: f64,
                                   a: Momentum,
                                   b: Momentum|
             -> Dipole<'_> {
                Box::new(move |soft| {
                    let m = InitialInitial::map(&a, soft, &b);
                    value(
                        &splitting.initial_initial(&m),
                        charge,
                        &m.emitter,
                        &m.spectator,
                    ) / (2.0 * m.pair_invariant * m.x)
                })
            };

            let outgoing = [
                (FinalSplitting::QuarkGluon, C_F),
                (FinalSplitting::GluonGluon, C_A),
            ];
            let incoming = [
                (InitialSplitting::QuarkToQuark, C_F),
                (InitialSplitting::GluonToGluon, C_A),
            ];
            let mut pairs: Vec<(String, Dipole<'_>, Dipole<'_>)> = Vec::new();
            for (s1, c1) in outgoing {
                for (s2, c2) in outgoing {
                    pairs.push((
                        format!("{s1:?} and {s2:?}, both outgoing"),
                        final_final(s1, c1, p1, p2),
                        final_final(s2, c2, p2, p1),
                    ));
                }
                for (s2, c2) in incoming {
                    pairs.push((
                        format!("{s1:?} outgoing and {s2:?} incoming"),
                        final_initial(s1, c1, p1, p2),
                        initial_final(s2, c2, p2, p1),
                    ));
                }
            }
            for (s1, c1) in incoming {
                for (s2, c2) in incoming {
                    pairs.push((
                        format!("{s1:?} and {s2:?}, both incoming"),
                        initial_initial(s1, c1, p1, p2),
                        initial_initial(s2, c2, p2, p1),
                    ));
                }
            }

            let hard = massless_dot(&p1, &p2);
            for (what, first, second) in &pairs {
                let errors_at = |scale: f64| {
                    let soft = direction * scale;
                    let (q1, q2) = (massless_dot(&p1, &soft), massless_dot(&p2, &soft));
                    [
                        first(&soft) / (hard / (q1 * (q1 + q2))) - 1.0,
                        second(&soft) / (hard / (q2 * (q1 + q2))) - 1.0,
                        (first(&soft) + second(&soft)) / (hard / (q1 * q2)) - 1.0,
                    ]
                };
                let (coarse, fine) = (errors_at(1e-5), errors_at(1e-8));
                for (coarse, fine) in coarse.into_iter().zip(fine) {
                    assert!(fine.abs() < 1e-4, "{what}: {fine:e} at 1e-8");
                    assert!(
                        fine.abs() < 3e-3 * coarse.abs() + 1e-7,
                        "{what}: {coarse:e} → {fine:e} does not fall linearly"
                    );
                }
            }
        }
    }

    /// Catches: a slip in rewriting the paper's spin tensors with a unit vector,
    /// or in its variables, away from any limit. The right-hand sides are
    /// `vqbqk`, `vggk`, the unlabelled `q_a q_i` equations, `Vgagik` and
    /// `Vgagib` as printed, evaluated with ordinary Lorentz products.
    #[test]
    fn gluon_kernels_match_the_printed_tensors() {
        let mut rng = ChaCha8Rng::seed_from_u64(24);
        #[track_caller]
        fn check(
            what: &str,
            emitter: &Momentum,
            kernel: Kernel,
            printed: impl Fn(&Momentum) -> f64,
        ) {
            // Any vector will do: neither side assumes a physical polarisation.
            for probe in [
                Momentum::new(0.3, 1.1, -0.4, 0.8),
                Momentum::new(-0.7, 0.2, 0.9, 0.5),
                *emitter * (1.0 / emitter.e()),
            ] {
                let (got, want) = (contract(&kernel, &probe), printed(&probe));
                assert!(
                    (got - want).abs() < 1e-8 * (1.0 + want.abs()),
                    "{what}: {got} against {want}"
                );
            }
        }
        for _ in 0..50 {
            let emit = (massless(&mut rng), massless(&mut rng));
            let unit = [(); 2].map(|()| rng.random_range(0.1..0.9));
            let phi = rng.random_range(-PI..PI);
            let g = |v: &Momentum| -v.m2();

            let real = FinalFinalEmission {
                y: unit[0],
                z_j: unit[1],
                phi,
            }
            .emit(&emit.0, &emit.1);
            let (p_i, p_j) = (real.p_i, real.p_j);
            let m = FinalFinal::map(&p_i, &p_j, &real.p_k);
            let tensor = |v: &Momentum| {
                (m.z_i * dot(&p_i, v) - m.z_j * dot(&p_j, v)).powi(2) / dot(&p_i, &p_j)
            };
            check(
                "vqbqk",
                &m.emitter,
                FinalSplitting::QuarkAntiquark.final_final(&m),
                |v| T_R * (g(v) - 2.0 * tensor(v)),
            );
            check(
                "vggk",
                &m.emitter,
                FinalSplitting::GluonGluon.final_final(&m),
                |v| {
                    2.0 * C_A
                        * (g(v)
                            * (1.0 / (1.0 - m.z_i * (1.0 - m.y))
                                + 1.0 / (1.0 - m.z_j * (1.0 - m.y))
                                - 2.0)
                            + tensor(v))
                },
            );

            let real = InitialFinalEmission {
                one_minus_x: unit[0],
                u_i: unit[1],
                phi,
            }
            .emit(&emit.0, &emit.1);
            let (p_i, p_k) = (real.p_i, real.p_k);
            let m = InitialFinal::map(&real.p_a, &p_i, &p_k);
            let (x, u) = (m.x, m.u_i);
            let tensor = |v: &Momentum| {
                (1.0 - x) / x * u * (1.0 - u) / dot(&p_i, &p_k)
                    * (dot(&p_i, v) / u - dot(&p_k, v) / (1.0 - u)).powi(2)
            };
            check(
                "q_a q_i, outgoing spectator",
                &m.emitter,
                InitialSplitting::QuarkToGluon.initial_final(&m),
                |v| C_F * (g(v) * x + 2.0 * tensor(v)),
            );
            check(
                "Vgagik",
                &m.emitter,
                InitialSplitting::GluonToGluon.initial_final(&m),
                |v| 2.0 * C_A * (g(v) * (1.0 / (1.0 - x + u) - 1.0 + x * (1.0 - x)) + tensor(v)),
            );

            let real = InitialInitialEmission {
                one_minus_x: unit[0],
                v_i: unit[0] * unit[1],
                phi,
            }
            .emit(&emit.0, &emit.1);
            let (p_a, p_i, p_b) = (real.p_a, real.p_i, emit.1);
            let m = InitialInitial::map(&p_a, &p_i, &p_b);
            let x = m.x;
            let (ab, ia, ib) = (dot(&p_a, &p_b), dot(&p_i, &p_a), dot(&p_i, &p_b));
            let tensor = |v: &Momentum| {
                (1.0 - x) / x * ab / (ia * ib) * (dot(&p_i, v) - ia / ab * dot(&p_b, v)).powi(2)
            };
            check(
                "q_a q_i, incoming spectator",
                &m.emitter,
                InitialSplitting::QuarkToGluon.initial_initial(&m),
                |v| C_F * (g(v) * x + 2.0 * tensor(v)),
            );
            check(
                "Vgagib",
                &m.emitter,
                InitialSplitting::GluonToGluon.initial_initial(&m),
                |v| 2.0 * C_A * (g(v) * (x / (1.0 - x) + x * (1.0 - x)) + tensor(v)),
            );
        }
    }

    /// Composite Simpson rule on the unit interval.
    fn integrate(f: impl Fn(f64) -> f64) -> f64 {
        const INTERVALS: usize = 400;
        let h = 1.0 / INTERVALS as f64;
        (0..=INTERVALS)
            .map(|n| {
                let weight = match n {
                    0 | INTERVALS => 1.0,
                    n if n % 2 == 1 => 4.0,
                    _ => 2.0,
                };
                weight * f(n as f64 * h)
            })
            .sum::<f64>()
            * h
            / 3.0
    }

    fn assert_close(got: f64, want: f64, what: &str) {
        assert!(
            (got - want).abs() < 1e-7 * (1.0 + want.abs()),
            "{what}: {got} against {want}"
        );
    }

    /// A point that carries only the variables a kernel's spin average reads.
    fn variables_only() -> (FinalFinal, FinalInitial, InitialFinal) {
        let (p, k) = (
            Momentum::new(1.0, 0.0, 0.0, 1.0),
            Momentum::new(1.0, 0.0, 0.0, -1.0),
        );
        let side = Momentum::new(1.0, 1.0, 0.0, 0.0);
        (
            FinalFinal::map(&p, &side, &k),
            FinalInitial::map(&p, &side, &k),
            InitialFinal::map(&p, &side, &k),
        )
    }

    /// The final–final kernels over the whole `(y, z̃)` square, against the
    /// integrals the paper gives in closed form for any dimension: `intvij` with
    /// `vqgep`, `vqqep` and `vggep`, taken at `ε = −1` where the integral
    /// converges. Catches: an error in a term that vanishes in both limits,
    /// which the limit tests cannot see. The parts of the kernels proportional
    /// to `ε` are restored here from `avVqgk` and `avVqqk`.
    #[test]
    fn final_final_kernels_integrate_to_the_closed_forms() {
        const EPS: f64 = -1.0;
        let template = variables_only().0;
        let integral = |splitting: FinalSplitting, at_eps: &dyn Fn(&FinalFinal, &Kernel) -> f64| {
            integrate(|z| {
                integrate(|y| {
                    let point = FinalFinal {
                        y,
                        z_i: z,
                        z_j: 1.0 - z,
                        ..template
                    };
                    // (1−y)^{1−2ε} y^{−1−ε} (z(1−z))^{−ε}; at (y, z) = (0, 0) and
                    // (0, 1) it multiplies a kernel that diverges more slowly.
                    let weight = z * (1.0 - z) * (1.0 - y).powi(3);
                    if weight == 0.0 {
                        0.0
                    } else {
                        weight * at_eps(&point, &splitting.final_final(&point))
                    }
                })
            })
        };
        // Γ³(1−ε)/Γ(1−3ε) = 1/3!.
        let gamma = 1.0 / 6.0;

        let got = integral(FinalSplitting::QuarkGluon, &|p, k| {
            k.spin_average() - C_F * EPS * p.z_j
        });
        let want =
            gamma * C_F * (1.0 / (EPS * EPS) + (3.0 + EPS) / (2.0 * EPS * (1.0 - 3.0 * EPS)));
        assert!((got - want).abs() < 1e-5, "vqgep: {got} against {want}");

        let correlated = |k: &Kernel| k.correlation.expect("a gluon emitter").coefficient;
        let got = integral(FinalSplitting::QuarkAntiquark, &|_, k| {
            k.diagonal + correlated(k) / (2.0 * (1.0 - EPS))
        });
        let want = gamma * T_R * -2.0 * (1.0 - EPS) / (EPS * (1.0 - 3.0 * EPS) * (3.0 - 2.0 * EPS));
        assert_close(got, want, "vqqep");

        // The (1−ε) of the average cancels the one in the kernel.
        let got = integral(FinalSplitting::GluonGluon, &|_, k| k.spin_average());
        let want = gamma
            * 2.0
            * C_A
            * (1.0 / (EPS * EPS)
                + (11.0 - 7.0 * EPS) / (2.0 * EPS * (1.0 - 3.0 * EPS) * (3.0 - 2.0 * EPS)));
        assert!(
            (got - want).abs() < 1e-5 * want,
            "vggep: {got} against {want}"
        );
    }

    /// The final–initial kernels at fixed `x < 1` against `vijx` with
    /// `vqgxep`, `vqqxep` and `vggxep`, which are finite there in four
    /// dimensions; the initial–final ones against the finite remainder of
    /// `cvqqxep` and `cvggxep`, which is what depends on `u`. Catches: a wrong
    /// dependence on `1−x` or `u` away from the limits.
    #[test]
    fn kernels_with_an_incoming_leg_integrate_to_the_closed_forms() {
        let (_, final_initial, initial_final) = variables_only();
        for x in [0.1f64, 0.4, 0.8] {
            let one_minus_x = 1.0 - x;
            let over = |splitting: FinalSplitting| {
                integrate(|z| {
                    let point = FinalInitial {
                        x,
                        one_minus_x,
                        z_i: z,
                        z_j: 1.0 - z,
                        ..final_initial
                    };
                    splitting.final_initial(&point).spin_average()
                }) / one_minus_x
            };
            let logs = 2.0 / one_minus_x * (-one_minus_x.ln() + (2.0 - x).ln());
            assert_close(
                over(FinalSplitting::QuarkGluon),
                C_F * (logs - 1.5 / one_minus_x),
                "vqgxep",
            );
            assert_close(
                over(FinalSplitting::QuarkAntiquark),
                2.0 / 3.0 * T_R / one_minus_x,
                "vqqxep",
            );
            assert_close(
                over(FinalSplitting::GluonGluon),
                2.0 * C_A * (logs - 11.0 / 6.0 / one_minus_x),
                "vggxep",
            );

            // ∫du/u [V(x;u) − V(x;0)]; the subtracted term is the 1/ε pole.
            let remainder = |splitting: InitialSplitting| {
                let at = |u_i: f64| {
                    let point = InitialFinal {
                        x,
                        one_minus_x,
                        u_i,
                        ..initial_final
                    };
                    splitting.initial_final(&point).spin_average()
                };
                let pole = at(0.0);
                integrate(|u| {
                    let u = u.max(1e-6);
                    (at(u) - pole) / u
                })
            };
            let soft = -2.0 / one_minus_x * ((2.0 - x).ln() - one_minus_x.ln());
            for (splitting, want) in [
                (InitialSplitting::QuarkToQuark, C_F * soft),
                (InitialSplitting::GluonToGluon, C_A * soft),
                (InitialSplitting::QuarkToGluon, 0.0),
                (InitialSplitting::GluonToQuark, 0.0),
            ] {
                let got = remainder(splitting);
                assert!(
                    (got - want).abs() < 1e-4 * (1.0 + want.abs()),
                    "{splitting:?}: {got} against {want}"
                );
            }
        }
    }

    /// `calvtav`: with an incoming spectator the spin average is the
    /// Altarelli–Parisi function everywhere, not only in the limit.
    #[test]
    fn initial_initial_averages_are_altarelli_parisi_functions() {
        let mut rng = ChaCha8Rng::seed_from_u64(25);
        for _ in 0..50 {
            let one_minus_x = rng.random_range(0.05..0.95);
            let (v_i, p_a, p_b) = (
                one_minus_x * rng.random_range(0.01..0.99),
                massless(&mut rng),
                massless(&mut rng),
            );
            let real = InitialInitialEmission {
                one_minus_x,
                v_i,
                phi: 0.4,
            }
            .emit(&p_a, &p_b);
            let point = InitialInitial::map(&real.p_a, &real.p_i, &p_b);
            for splitting in INITIAL {
                let (_, average) = splitting.limit();
                assert_close(
                    splitting.initial_initial(&point).spin_average(),
                    average(1.0 - one_minus_x),
                    &format!("{splitting:?}"),
                );
            }
        }
    }
}

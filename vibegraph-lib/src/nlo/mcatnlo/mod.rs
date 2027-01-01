//! The pieces of the MC@NLO counterterm for Pythia 8's shower, as aMC@NLO builds it.
//!
//! The counterterm of a radiating parton (the **father**, a leg of the Born) is a sum
//! over its colour partners `c`,
//!
//! ```text
//! ξ²(1−y) |M|²_MC = Σ_c Θ_c · D · Π · w_c · (G_s K · B + G_s G_a K̃ · B̃)
//! ```
//!
//! and each factor is a function of its own here, knowing nothing of the others:
//!
//! | factor | function |
//! |---|---|
//! | shower variables, dead zone `Θ` | [`shower::Emitter`], [`shower::hardest_emission`] |
//! | kernels `K`, `K̃` | [`kernel::initial_state`], [`kernel::final_state`] |
//! | `D`, `Π`, `G_s`, `G_a` and the collinear `G_c` | [`modulation`] |
//! | partner weights `w_c` | [`colour::BornColour`] |
//! | spin-correlated Born `B̃` | [`colour::azimuthal_born`] |
//! | starting scales | [`scale`] |
//!
//! `ξ = 2E_i/√s` and `y = cos θ_ij` are the FKS variables of the radiated parton `i` and
//! its sister `j` in the partonic centre-of-mass frame of the real event. Partons are
//! massless.
//!
//! `B` is the full-colour Born at the FKS-mapped point. Neither it nor `K` carries an
//! average or an identical-particle factor beyond this: `K` relates matrix elements
//! **averaged** over their own incoming legs, so summed ones need
//! [`color_average_ratio`](super::insertion::kernels::color_average_ratio), and the
//! identical-particle factor is that of the real process on both sides.
//!
//! The formulae are read from MadGraph5_aMC@NLO 3.7.1,
//! `Template/NLO/SubProcesses/montecarlocounter.f` and `fks_singular.f`; each function
//! names its routine.
//!
//! [`point`] puts them together with an FKS point into contributions to S and to H
//! events, and [`integrand`] these into what events are drawn from.

pub mod colour;
pub mod integrand;
pub mod kernel;
pub mod modulation;
pub mod point;
pub mod run_card;
pub mod scale;
pub mod shower;
pub mod start;

#[cfg(test)]
mod integrand_tests;
#[cfg(test)]
mod point_tests;
#[cfg(test)]
pub(in crate::nlo) mod reference_tests;
#[cfg(test)]
mod start_tests;
#[cfg(test)]
mod tests;

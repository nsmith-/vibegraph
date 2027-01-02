//! Subtraction in FKS sectors, in the conventions of aMC@NLO.
//!
//! The real-emission matrix element is split into sectors by a partition of
//! unity, `1 = Σ S_ij`, one term for each pair of legs that can become soft or
//! collinear. In the sector `(i, j)` only `i` can be soft and only the pair
//! `(i, j)` collinear, so one phase-space map per sector resolves both limits:
//! it takes a Born configuration and three radiation variables to a real one,
//! and the soft, collinear and soft-collinear counter-events all sit on that
//! same Born configuration.
//!
//! # Variables
//!
//! In the partonic centre of mass of the real event, `ξ = 2E_i/√ŝ` and
//! `y = cos θ_ij`; `φ` is the azimuth of `i` about the splitting leg (an
//! outgoing `j`) or about the beam (an incoming `j`).
//!
//! # Legs
//!
//! `i` is always outgoing and always the **last** leg of a real subprocess; the
//! other legs are the Born's in the Born's order, with `j` in the place of the
//! leg that splits. Positions count from 0 with the two incoming legs first.
//!
//! aMC@NLO counts from 1 and inserts `i` among the outgoing legs: with `i` at
//! its position `i'`, its leg `l'` is the leg `l' − 1` here for `l' < i'`, the
//! last one for `l' = i'` and `l' − 2` for `l' > i'`.
//!
//! # Scope and sources
//!
//! Two incoming legs and massless partons. The method is that of Frixione,
//! Kunszt and Signer (hep-ph/9512328) as automated by Frederix, Frixione,
//! Maltoni and Stelzer (arXiv:0908.4272), whose equations are cited by the
//! labels of its LaTeX source. Files and routines named without a path are
//! those of MadGraph5_aMC@NLO's `Template/NLO/SubProcesses/`.

pub mod copies;
pub mod integrand;
pub mod limits;
pub mod map;
pub mod nbody;
pub mod point;
pub mod remnant;
pub mod sectors;
pub mod sfunction;

#[cfg(test)]
mod census_tests;
#[cfg(test)]
mod integrand_tests;
#[cfg(test)]
pub(super) mod jet_tests;
#[cfg(test)]
pub(in crate::nlo) mod point_tests;
#[cfg(test)]
mod radiation_tests;
#[cfg(test)]
mod reference_tests;
#[cfg(test)]
mod term_reference_tests;
#[cfg(test)]
pub(in crate::nlo) mod test_support;
#[cfg(test)]
mod two_jet_tests;

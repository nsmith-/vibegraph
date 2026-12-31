//! FxFx merging of next-to-leading-order samples of different multiplicity, as
//! MadGraph5_aMC@NLO implements it.
//!
//! * [`cluster`] undoes an event's emissions one at a time, over the topologies
//!   of its own process, down to a `2 → 1` core.
//! * [`scales`] reads the clustering: which partons are to be matched to shower
//!   jets, the nodal scales, the renormalisation and factorisation scales, and
//!   the lines and intervals that receive a Sudakov factor.
//! * [`sudakov`] evaluates those factors and their first-order term.
//! * [`cut`] is the merging cut on the matrix elements.
//! * [`weights`] puts all of it on the contributions of a subtracted point, and hands
//!   the shower scales to the matching.
//! * [`sample`] runs several Born multiplicities side by side.
//!
//! The method is Frederix and Frixione, JHEP 12 (2012) 061 (arXiv:1209.6215);
//! the rules are those of `Template/NLO/SubProcesses/cluster.f`, which differ
//! from the paper's, and each function names the routine it follows.

pub mod cluster;
pub mod cut;
pub mod sample;
pub mod scales;
pub mod sudakov;
pub mod weights;

#[cfg(test)]
mod integrand_tests;
#[cfg(test)]
mod matched_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod weight_tests;

//! Next-to-leading-order QCD cross sections by FKS subtraction, for massless partons.
//!
//! The formulae are those of Frederix, Frixione, Maltoni and Stelzer
//! (arXiv:0908.4272) as MadGraph5_aMC@NLO implements them.

pub mod limits;
pub mod nbody;
pub mod remnant;

#[cfg(test)]
mod reference_tests;
#[cfg(test)]
mod test_support;

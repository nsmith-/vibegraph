//! The leading-order cross section of a process whose first diagrams have a loop:
//! `g g > a a`, `g g > h g`.
//!
//! [`process`] finds the subprocesses of a `[noborn=QCD]` card, the coupling orders each is
//! computed at, and its [squared amplitude](crate::oneloop::amplitude::induced).
//! [`integrand`] integrates them over the densities of two protons and a two-body phase
//! space, whose one channel is drawn from the cuts and not from diagrams.
//!
//! The power of `αs` in the squared amplitude is that of the loop amplitude's own
//! couplings, `αs²` for `g g > a a` and `αs³` for `g g > h g`, and the coupling is taken at
//! each event's renormalisation scale.

pub mod integrand;
pub mod process;

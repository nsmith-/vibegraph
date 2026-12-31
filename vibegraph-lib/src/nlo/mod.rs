//! Next-to-leading-order QCD cross sections by Catani–Seymour dipole subtraction.
//!
//! The real-emission matrix element is made integrable by subtracting, for each
//! soft or collinear limit, a dipole built from the Born matrix element on a
//! mapped phase-space point; the dipoles' integrals over the emission are added
//! back analytically, where their poles cancel those of the one-loop amplitude.
//! Formulae follow Catani and Seymour, Nucl. Phys. B485 (1997) 291
//! (hep-ph/9605323), for massless partons.

pub mod born_draw;
pub mod dipole;
pub mod events;
pub mod fks;
pub mod fxfx;
pub mod insertion;
pub mod integrand;
pub mod mcatnlo;
pub mod subtraction;
pub mod virtuals;

#[cfg(test)]
mod dipole_cut_tests;

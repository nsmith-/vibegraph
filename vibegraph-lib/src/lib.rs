pub mod amplitude_probe;
pub mod artifact;
pub mod budget;
pub mod cache;
pub mod config;
pub mod config_share;
pub mod coupling;
pub mod cuts;
pub mod diagrams;
pub mod generate;
pub mod hadronic;
pub mod helas;
pub mod jets;
#[cfg(test)]
mod lane_close;
pub mod lhef;
pub mod loop_induced;
pub mod multiplicity;
pub mod nlo;
pub mod oneloop;
pub mod onshell;
pub mod pairing;
pub mod pdf;
pub mod phasespace;
pub mod progress;
pub mod proton;
pub mod reweight;
pub mod runcard;
pub mod sampler;
pub mod select;
pub mod stats;
pub mod support;
pub mod systematics;
#[cfg(test)]
mod test_capture;
pub mod ufo;
pub mod unweight;
// Test support for the banked validation layer, shared by the integration tests
// of both crates; absent from a default build. Its rules that need no banked
// input are also compiled under `test`, so the hermetic layer pins them.
#[cfg(any(test, feature = "extended-validation"))]
pub mod validation;
pub mod vegas;
pub mod widths;

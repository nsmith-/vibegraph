//! The n-body part with the one-loop engine's amplitudes.
//!
//! Needs `loop_sm` of the MadGraph submodule.

use std::collections::BTreeMap;
use std::path::Path;

use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

use super::super::limits::partons;
use super::super::test_support::{close, towards};
use super::*;
use crate::helas::eval::{BoundAmplitude, ScratchSpace};
use crate::nlo::subtraction::{Legs, Subprocesses};
use crate::nlo::virtuals::VirtualProvider;
use crate::oneloop::amplitude::provider::OneLoopProvider;
use crate::phasespace::rambo_massless;
use crate::ufo::loop_model::LoopModel;
use crate::ufo::EvaluatedModel;

/// The n-body part with a true virtual does not depend on the Ellis–Sexton scale.
///
/// Catches a virtual evaluated at the renormalisation scale instead of `Q`, or one whose
/// logarithms are of another `N_f` or power of `α_s` than those of the integrated
/// counterterms. Blind to the constant in the virtual.
#[test]
fn the_ellis_sexton_scale_drops_out_of_engine_amplitudes() {
    const N_F: u32 = 5;
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../research/refs/mg5amcnlo/models/loop_sm");
    let loop_model = LoopModel::load(&path, None).unwrap();
    let model = EvaluatedModel::from_model(loop_model.model().clone());
    let provider = OneLoopProvider::new(loop_model);
    let mut rng = ChaCha8Rng::seed_from_u64(7);
    let cases: [(&[i64], &[i64], u32); 3] = [
        (&[2, -2], &[-11, 11], 0),
        (&[21, 2], &[-11, 11, 2], 1),
        (&[2, -2], &[-11, 11, 21], 1),
    ];
    for (incoming, outgoing, power) in cases {
        let orders = BTreeMap::from([("QCD".into(), power), ("QED".into(), 2)]);
        let legs = Legs::new(incoming, outgoing);
        let mut subprocesses = Subprocesses::new(&model, &orders);
        let born = subprocesses.born(&legs).unwrap().unwrap();
        let amplitude = provider.amplitude(born.diagrams(), &model).unwrap();
        let bound = BoundAmplitude::<f64>::bind(born.evaluator(), &model);
        let pairs = born.correlations().pairs();
        for _ in 0..3 {
            let mut momenta = vec![towards(0.0, 0.0) * 250.0, towards(2.0, 0.0) * 250.0];
            momenta.extend(rambo_massless(500.0, outgoing.len(), &mut rng));
            let mut linked = vec![0.0; pairs.len()];
            let mut scratch = ScratchSpace::default();
            let b = bound.eval_color_correlated_m2(
                born.correlations(),
                &momenta,
                &mut scratch,
                &mut linked,
            );
            let point = LinkedBorn {
                momenta: &momenta,
                n_in: 2,
                partons: &partons(pairs, legs.pdg().len()),
                born: b,
                linked: &linked,
            };
            let parameters = Subtraction::default();
            let at = |q2: f64| {
                let sum = integrated(&point, &parameters, q2, N_F, power).at(8315.0, 2.1e4, q2)
                    + one_loop(amplitude.as_ref(), &momenta, b, q2);
                sum / (b * ALPHA_S_OVER_2PI)
            };
            println!("{legs}: {:.10} {:.10}", at(400.0), at(2.5e5));
            close(at(400.0), at(2.5e5), 1e-8, &legs.to_string());
        }
    }
}

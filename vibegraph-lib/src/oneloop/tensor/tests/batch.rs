//! Many numerators on one reduction: what the shared contraction agrees with, and when a
//! batch moves to another first propagator.

use super::super::batch::integrate_all;
use super::super::contraction::{fold, Covariants, Integrand};
use super::super::rotation::{integrate, Accuracy};
use super::rotation::{random_numerator, vectors};
use super::*;
use crate::oneloop::scalar::ClosedForm;

/// The covariants met by numerators of every rank up to their own give the value and the
/// bound of a contraction by itself, from each first propagator.
///
/// Catches a factorial, a metric sign or a repetition wrong in the linear forms, and a
/// bound that leaves the size of the terms out.
#[test]
fn shared_covariants_contract_as_single_numerators_do() {
    let mut rng = ChaCha8Rng::seed_from_u64(0x9301);
    let scalars = ClosedForm::new(MU2);
    for point in massless_boxes() {
        let offsets = vectors(&point);
        for first in 0..4 {
            let propagators = point.propagators().beginning_with(first);
            let coefficients = reduce(&scalars, 1e-15, &propagators, 4).unwrap();
            let measured = |n: &Numerator| Integrand::measured_from(&offsets, n, first);
            let covariants = Covariants::new(&coefficients, &measured(&Numerator::zero(4)));
            for rank in 0..=4 {
                let integrand = measured(&random_numerator(&mut rng, rank));
                let (shared, single) =
                    (covariants.fold(&integrand), fold(&coefficients, &integrand));
                assert!(deviation(shared.value, single.value) <= shared.error + single.error);
                assert!(relative_deviation(shared.value, single.value) < 1e-10);
                assert!((shared.error / single.error - 1.0).abs() < 1e-6);
            }
        }
    }
}

/// A batch has the values of its numerators by themselves.
#[test]
fn a_batch_is_its_numerators_one_by_one() {
    let mut rng = ChaCha8Rng::seed_from_u64(0x9302);
    let scalars = ClosedForm::new(MU2);
    let accuracy = Accuracy {
        target: 1e-9,
        cut: 1e-2,
    };
    for point in massless_boxes() {
        let offsets = vectors(&point);
        let numerators: Vec<_> = [4, 2, 0, 3].map(|r| random_numerator(&mut rng, r)).into();
        let propagators = point.propagators();
        let batch =
            integrate_all(&scalars, 1e-15, &propagators, &offsets, &numerators, 1e-9).unwrap();
        for (value, numerator) in batch.iter().zip(&numerators) {
            let single = integrate(&scalars, 1e-15, &propagators, &offsets, numerator, accuracy);
            let single = single.unwrap().estimate;
            assert!(deviation(value.value, single.value) <= value.error + single.error);
            assert!(relative_deviation(value.value, single.value) < 1e-9);
        }
    }
}

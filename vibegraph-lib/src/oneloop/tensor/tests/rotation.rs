//! The choice of the first propagator: that every choice is the same integral,
//! and which one is taken.

use std::cell::RefCell;

use super::super::contraction::Integrand;
use super::super::rotation::{
    integrate, integrate_from, Accuracy, IntegrationError, StableIntegral,
};
use super::*;
use crate::oneloop::scalar::ClosedForm;

/// Passes the calls on, and keeps the arguments of the triangles and boxes.
struct Recorder<'a> {
    scalars: &'a dyn ScalarIntegrals,
    triangles: RefCell<Vec<[f64; 3]>>,
    boxes: RefCell<Vec<[f64; 6]>>,
}

impl Recorder<'_> {
    fn new(scalars: &dyn ScalarIntegrals) -> Recorder<'_> {
        Recorder {
            scalars,
            triangles: RefCell::default(),
            boxes: RefCell::default(),
        }
    }
}

impl ScalarIntegrals for Recorder<'_> {
    fn mu2(&self) -> f64 {
        self.scalars.mu2()
    }

    fn a0(&self, m0: f64) -> Result<Laurent, ScalarIntegralError> {
        self.scalars.a0(m0)
    }

    fn b0(&self, p10: f64, m0: f64, m1: f64) -> Result<Laurent, ScalarIntegralError> {
        self.scalars.b0(p10, m0, m1)
    }

    fn c0(&self, p: [f64; 3], masses: [f64; 3]) -> Result<Laurent, ScalarIntegralError> {
        self.triangles.borrow_mut().push(p);
        self.scalars.c0(p, masses)
    }

    fn d0(&self, p: [f64; 6], masses: [f64; 4]) -> Result<Laurent, ScalarIntegralError> {
        self.boxes.borrow_mut().push(p);
        self.scalars.d0(p, masses)
    }
}

/// The closed forms, with a box whose finite part is no number although its poles
/// are.
struct NoNumber(ClosedForm);

impl ScalarIntegrals for NoNumber {
    fn mu2(&self) -> f64 {
        self.0.mu2()
    }

    fn a0(&self, m0: f64) -> Result<Laurent, ScalarIntegralError> {
        self.0.a0(m0)
    }

    fn b0(&self, p10: f64, m0: f64, m1: f64) -> Result<Laurent, ScalarIntegralError> {
        self.0.b0(p10, m0, m1)
    }

    fn c0(&self, p: [f64; 3], masses: [f64; 3]) -> Result<Laurent, ScalarIntegralError> {
        self.0.c0(p, masses)
    }

    fn d0(&self, p: [f64; 6], masses: [f64; 4]) -> Result<Laurent, ScalarIntegralError> {
        let value = self.0.d0(p, masses)?;
        Ok(Laurent {
            finite: real(f64::NAN),
            ..value
        })
    }
}

pub(super) fn vectors(point: &Point) -> Vec<LorentzVector<f64>> {
    let vector = |p: &[f64; 4]| LorentzVector::new(p[0], p[1], p[2], p[3]);
    point.offsets[1..].iter().map(vector).collect()
}

/// A polynomial with every coefficient up to `rank` drawn at random, so not a
/// product of linear factors.
pub(super) fn random_numerator(rng: &mut ChaCha8Rng, rank: usize) -> Numerator {
    let mut numerator = Numerator::zero(rank);
    for degree in 0..=rank {
        for monomial in sorted_lists(degree, 0, 3) {
            *numerator.coefficient_mut(&monomial) =
                Complex64::new(rng.random_range(-1.0..1.0), rng.random_range(-1.0..1.0));
        }
    }
    numerator
}

/// `q^{μ1} q^{μ2} …` summed from the public coefficients.
fn value_at(numerator: &Numerator, q: &[f64; 4]) -> Complex64 {
    (0..=numerator.rank())
        .flat_map(|degree| sorted_lists(degree, 0, 3))
        .map(|m| numerator.coefficient(&m) * m.iter().map(|&mu| q[mu]).product::<f64>())
        .sum()
}

/// The box of two light-like legs, one of squared mass `m3` and a light-like
/// one, at `y = (1 + cos θ)/2`, the two incoming legs first.
fn one_mass_box(root_s: f64, m3: f64, y: f64) -> Point {
    let (e, s) = (0.5 * root_s, root_s * root_s);
    let (e3, k) = ((s + m3) / (2.0 * root_s), (s - m3) / (2.0 * root_s));
    let (cos, sin) = (2.0 * y - 1.0, 2.0 * (y * (1.0 - y)).sqrt());
    let k3 = [e3, k * sin, 0.0, k * cos];
    let offsets = vec![
        [0.0; 4],
        [e, 0.0, 0.0, e],
        [2.0 * e, 0.0, 0.0, 0.0],
        difference(&[2.0 * e, 0.0, 0.0, 0.0], &k3),
    ];
    // (k2 − k3)² for k2 = (e, 0, 0, −e).
    let t = -(s - m3) * y;
    let mut invariants = vec![vec![0.0; 4]; 4];
    for (j, k, p) in [(2, 0, s), (3, 1, t), (3, 2, m3)] {
        (invariants[j][k], invariants[k][j]) = (p, p);
    }
    Point {
        masses: vec![0.0; 4],
        offsets,
        invariants,
    }
}

/// Whichever propagator is first, the integral is the same: within the two
/// bounds, and within a tolerance at the size of the error, which the bounds
/// overstate. Bubbles, triangles and boxes, massive and massless, with every rank a
/// numerator can have.
///
/// Sees a wrong shift of the numerator, a rank it fails to feed, an offset or
/// an invariant moved to the wrong place. Blind to what no shift can change: the
/// metric tensor's terms, and an error of the reduction common to all choices.
#[test]
fn every_first_propagator_gives_the_same_integral() {
    let quadrature = Quadrature::new(28);
    let closed = ClosedForm::new(MU2);
    let mut cases: Vec<(Point, &dyn ScalarIntegrals)> = vec![];
    for count in 2..=4 {
        for point in generic_points(count) {
            cases.push((point, &quadrature));
        }
    }
    for point in massless_boxes()
        .into_iter()
        .chain([one_mass_box(3.0, 2.0, 0.3), one_mass_box(1.7, 0.4, 0.55)])
    {
        // Triangles and bubbles of the box's own propagators, those with an
        // invariant to give them a scale and a Gram determinant.
        cases.push((point.select(&[0, 2]), &closed));
        cases.push((point.select(&[1, 3]), &closed));
        for removed in 0..4 {
            let kept: Vec<_> = (0..4).filter(|&k| k != removed).collect();
            cases.push((point.select(&kept), &closed));
        }
        cases.push((point, &closed));
    }
    let mut rng = ChaCha8Rng::seed_from_u64(0x5EED_4);
    let mut worst = [[0.0_f64; 5]; 5];
    for (point, scalars) in &cases {
        let (propagators, offsets) = (point.propagators(), vectors(point));
        for rank in 0..=point.count() {
            for _ in 0..5 {
                let numerator = random_numerator(&mut rng, rank);
                let from = |first| {
                    integrate_from(
                        *scalars,
                        ClosedForm::PRECISION,
                        &propagators,
                        &offsets,
                        &numerator,
                        first,
                    )
                    .unwrap()
                };
                let reference = from(0);
                let direct = reduce(*scalars, ClosedForm::PRECISION, &propagators, rank).unwrap();
                assert_eq!(reference, contract(&direct, &offsets, &numerator));
                for first in 1..point.count() {
                    let other = from(first);
                    let error = deviation(other.value, reference.value);
                    let relative = error / magnitude(reference.value);
                    let worst = &mut worst[point.count()][rank];
                    *worst = worst_of([*worst, relative]);
                    assert!(
                        relative < 3e-11 && error <= other.error + reference.error,
                        "{point:?} rank {rank} from {first}: {relative:e}, bounds {:e} {:e}",
                        other.error,
                        reference.error
                    );
                }
            }
        }
    }
    println!("worst relative difference by N and rank:");
    for (count, row) in worst.iter().enumerate().skip(2) {
        println!("{count}: {}", row.map(|x| format!("{x:.1e}")).join(" "));
    }
}

/// The shifted polynomial at `l = q + p` against the given one at `q`, for
/// every rank, with the difference held to the rounding that the terms' sizes
/// allow. The sizes are checked on the way: a coefficient smaller than its
/// terms must say so.
///
/// Sees the sign of the shift and any missing or misweighted term. Blind to a
/// shift by another vector than the reduction is told; the comparison of
/// integrals sees that.
#[test]
fn the_shifted_numerator_is_the_same_function() {
    let mut rng = ChaCha8Rng::seed_from_u64(0x5EED_5);
    let point = &generic_points(4)[0];
    let offsets = vectors(point);
    for rank in 0..=4 {
        for _ in 0..50 {
            let numerator = random_numerator(&mut rng, rank);
            let q: [f64; 4] = std::array::from_fn(|_| rng.random_range(-3.0..3.0));
            let expected = value_at(&numerator, &q);
            for (first, p) in point.offsets.iter().enumerate() {
                let l = std::array::from_fn(|mu| q[mu] + p[mu]);
                let shifted = Integrand::measured_from(&offsets, &numerator, first);
                let (value, scale) = shifted.numerator_at(&l);
                let error = (value - expected).norm();
                assert!(
                    error <= 4.0 * f64::EPSILON * scale,
                    "rank {rank} from {first}: {value} for {expected}, scale {scale}"
                );
                assert!(scale < 1e6, "a scale of {scale}");
            }
        }
    }
}

/// The rounding of the shift is in the bound. The numerator is `1` once measured
/// from propagator 1, but written around an origin far away it is a sum of large
/// terms there; the bound of the exact scalar integral, tiny by itself, has to
/// carry what they lost.
#[test]
fn the_error_bound_covers_the_rounding_of_the_shift() {
    let point = &generic_points(2)[0];
    let (propagators, offsets) = (point.propagators(), vectors(point));
    let p = point.offsets[1];
    let mut rng = ChaCha8Rng::seed_from_u64(0x5EED_6);
    let quadrature = Quadrature::new(28);
    let scalar =
        integrate_from(&quadrature, 0.0, &propagators, &offsets, &product(&[]), 1).unwrap();
    let mut seen = 0.0_f64;
    for _ in 0..100 {
        // 1 + a·(q + p) with a·p large, so its constant term after the shift is
        // 1 up to the rounding of a·p. The integral of the rest is a·(−p) B_1.
        let size = 1e8;
        let a = std::array::from_fn(|_| size * rng.random_range(-1.0..1.0));
        let numerator = product(&[Linear {
            a,
            b: real(1.0 + dot(&a, &p)),
        }]);
        let ours = integrate_from(&quadrature, 0.0, &propagators, &offsets, &numerator, 1).unwrap();
        let first = Integrand::measured_from(&offsets, &numerator, 1);
        let (constant, scale) = first.numerator_at(&[0.0; 4]);
        let lost = (constant - 1.0).norm() * magnitude(scalar.value);
        assert!(
            scale > 1e6 && lost <= ours.error,
            "{lost:e} {:e}",
            ours.error
        );
        seen = worst_of([seen, lost]);
    }
    assert!(seen > 1e-9, "nothing was lost: {seen:e}");
}

/// An invariant that is exactly zero is exactly zero in the arguments of every
/// scalar integral of every choice, and no other value than the given ones
/// appears: a box's arguments are the given ones in the cyclic order.
///
/// A massless leg replaced by its rounding error would turn double poles into
/// large logarithms. Blind to the momenta, which are not looked at.
#[test]
fn every_choice_keeps_the_invariants_exact() {
    let point = one_mass_box(3.0, 2.0, 0.3);
    let closed = ClosedForm::new(MU2);
    let numerator = random_numerator(&mut ChaCha8Rng::seed_from_u64(1), 4);
    let (s, t, m3) = (
        point.invariants[2][0],
        point.invariants[3][1],
        point.invariants[3][2],
    );
    let mut boxes = [[0.0; 6]; 4];
    for (first, arguments) in boxes.iter_mut().enumerate() {
        let recorder = Recorder::new(&closed);
        integrate_from(
            &recorder,
            SCALAR_PRECISION,
            &point.propagators(),
            &vectors(&point),
            &numerator,
            first,
        )
        .unwrap();
        *arguments = recorder
            .boxes
            .into_inner()
            .try_into()
            .map(|[b]: [_; 1]| b)
            .unwrap();
        let mut triangles: Vec<_> = recorder
            .triangles
            .into_inner()
            .into_iter()
            .map(|mut p| {
                p.sort_by(f64::total_cmp);
                p
            })
            .collect();
        triangles.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert_eq!(
            triangles,
            [[t, 0.0, 0.0], [t, 0.0, m3], [0.0, 0.0, s], [0.0, m3, s]],
            "from {first}"
        );
    }
    // p10, p21, p32, p30, p20, p31.
    assert_eq!(
        boxes,
        [
            [0.0, 0.0, m3, 0.0, s, t],
            [0.0, m3, 0.0, 0.0, t, s],
            [m3, 0.0, 0.0, 0.0, s, t],
            [0.0, 0.0, 0.0, m3, t, s],
        ]
    );
}

/// The number of reductions the search takes, and what it returns.
///
/// Sees a search that does not stop, stops too early, or returns another than
/// the best choice.
#[test]
fn the_search_stops_at_the_target_and_otherwise_returns_the_best() {
    let closed = ClosedForm::new(MU2);
    let numerator = random_numerator(&mut ChaCha8Rng::seed_from_u64(2), 4);
    let search = |point: &Point, target: f64, cut: f64| {
        let recorder = Recorder::new(&closed);
        let accuracy = Accuracy { target, cut };
        let result = integrate(
            &recorder,
            ClosedForm::PRECISION,
            &point.propagators(),
            &vectors(point),
            &numerator,
            accuracy,
        );
        (result, recorder.boxes.into_inner().len())
    };
    let each = |point: &Point| -> Vec<Estimate> {
        (0..4)
            .map(|first| {
                integrate_from(
                    &closed,
                    ClosedForm::PRECISION,
                    &point.propagators(),
                    &vectors(point),
                    &numerator,
                    first,
                )
                .unwrap()
            })
            .collect()
    };

    let good = one_mass_box(3.0, 2.0, 0.3);
    let (result, reductions) = search(&good, 1e-2, 1e-2);
    assert_eq!((result.unwrap().first, reductions), (0, 1));
    let (result, reductions) = search(&good, 0.0, 1e-2);
    let bounds = each(&good);
    let best = result.unwrap();
    assert_eq!((best.estimate, reductions), (bounds[best.first], 4));
    assert!(bounds
        .iter()
        .all(|other| best.estimate.error <= other.error));

    // Half a per cent above threshold, the massive leg next to propagator 0.
    let threshold = one_mass_box(1.0, 0.99, 0.5).select(&[2, 3, 0, 1]);
    let estimates = each(&threshold);
    let bounds: Vec<_> = estimates.iter().map(Estimate::relative_error).collect();
    println!("bounds near threshold: {bounds:?}");
    assert!(bounds[0] > 1.0 && bounds[1] < 1e-8 && bounds[2] < 1e-8);
    let (result, reductions) = search(&threshold, 1e-6, 1e-2);
    assert_eq!((result.unwrap().first, reductions), (1, 2));
    // A target out of reach: all are tried and the best is returned.
    let smallest = (0..4).min_by(|&a, &b| bounds[a].total_cmp(&bounds[b]));
    let (result, reductions) = search(&threshold, 1e-30, 1e-2);
    let best = result.unwrap();
    assert_eq!((Some(best.first), reductions), (smallest, 4));
    assert_eq!(best.estimate, estimates[best.first]);
    // A target above the cut lets nothing past the cut.
    let (result, reductions) = search(&threshold, f64::INFINITY, 1e-6);
    assert_eq!((result.unwrap().first, reductions), (1, 2));
}

/// Next to the beam where the box itself has no small invariant to grow with, no
/// choice helps, and there is no value without the word
/// "unstable"; the best attempt is inside the error. A value that is no number
/// is refused at any cut.
#[test]
fn an_integral_no_choice_rescues_is_unstable() {
    let closed = ClosedForm::new(MU2);
    let point = Point::massless_box(1.0, 1.0 - 1e-5, 0.4);
    let search = |numerator: &Numerator, cut: f64| {
        integrate(
            &closed,
            ClosedForm::PRECISION,
            &point.propagators(),
            &vectors(&point),
            numerator,
            Accuracy { target: cut, cut },
        )
    };
    let numerator = random_numerator(&mut ChaCha8Rng::seed_from_u64(3), 4);
    let Err(IntegrationError::Unstable { best, cut }) = search(&numerator, 1e-2) else {
        panic!("a value where none is known");
    };
    assert_eq!(cut, 1e-2);
    assert!(best.estimate.relative_error() >= cut);
    // Lower ranks survive at the same point.
    let linear = random_numerator(&mut ChaCha8Rng::seed_from_u64(3), 1);
    assert!(search(&linear, 1e-2).is_ok());

    let result = integrate(
        &NoNumber(closed),
        ClosedForm::PRECISION,
        &point.propagators(),
        &vectors(&point),
        &linear,
        Accuracy {
            target: f64::INFINITY,
            cut: f64::INFINITY,
        },
    );
    let Err(IntegrationError::Unstable { best, .. }) = result else {
        panic!("a value that is no number passes");
    };
    assert!(best.estimate.error.is_nan());
}

/// Among useless choices the one with the smallest absolute bound counts as the
/// best, however large a wrong value makes another look good; but a choice below
/// the cut goes before one that is not. The numerators are those, out of
/// many at one point beside the beam, for which the two orders differ.
#[test]
fn choices_are_ranked_by_the_absolute_bound_within_the_cut() {
    let closed = ClosedForm::new(MU2);
    let point = Point::massless_box(1.0, 1.0 - 1e-4, 0.4);
    let (propagators, offsets) = (point.propagators(), vectors(&point));
    let mut rng = ChaCha8Rng::seed_from_u64(0x5EED_8);
    let mut differing = 0;
    for _ in 0..500 {
        let numerator = random_numerator(&mut rng, 4);
        let estimates: Vec<_> = (0..4)
            .map(|first| {
                integrate_from(
                    &closed,
                    ClosedForm::PRECISION,
                    &propagators,
                    &offsets,
                    &numerator,
                    first,
                )
                .unwrap()
            })
            .collect();
        let smallest = |size: fn(&Estimate) -> f64| {
            (0..4)
                .min_by(|&a, &b| size(&estimates[a]).total_cmp(&size(&estimates[b])))
                .unwrap()
        };
        let absolute = smallest(|estimate| estimate.error);
        let relative = smallest(Estimate::relative_error);
        if absolute == relative {
            continue;
        }
        differing += 1;
        let search = |cut| {
            integrate(
                &closed,
                ClosedForm::PRECISION,
                &propagators,
                &offsets,
                &numerator,
                Accuracy { target: 0.0, cut },
            )
        };
        let Err(IntegrationError::Unstable { best, .. }) = search(1e-30) else {
            panic!("a bound below 1e-30");
        };
        assert_eq!(best.first, absolute);
        // Only the relatively best one is below this.
        let cut = estimates[relative].relative_error() * (1.0 + 1e-12);
        assert_eq!(search(cut).unwrap().first, relative);
    }
    println!("the orders differ for {differing} of 500 numerators");
    assert!(differing > 0);
}

/// On a line of offsets some first propagators find an exactly singular Gram
/// matrix and others, by rounding, an invertible one. Those are tried, and what
/// they give is known to be worthless.
#[test]
fn a_singular_choice_is_passed_over() {
    let quadrature = Quadrature::new(4);
    let numerator = random_numerator(&mut ChaCha8Rng::seed_from_u64(5), 1);
    let accuracy = Accuracy {
        target: 1e-2,
        cut: 1e-2,
    };
    let mut mixed = 0;
    for step in 1..100 {
        let x = 0.013 * step as f64;
        let line = Point::euclidean(&[1.0; 3], &[[0.7, 0.0, 0.0], [0.7 + x, 0.0, 0.0]]);
        let (propagators, offsets) = (line.propagators(), vectors(&line));
        let singular = (0..3)
            .map(|first| {
                integrate_from(
                    &quadrature,
                    1e-14,
                    &propagators,
                    &offsets,
                    &numerator,
                    first,
                )
            })
            .filter(Result::is_err)
            .count();
        let result = integrate(
            &quadrature,
            1e-14,
            &propagators,
            &offsets,
            &numerator,
            accuracy,
        );
        match result {
            Err(IntegrationError::Tensor(TensorError::SingularGram { .. })) => {
                assert_eq!(singular, 3)
            }
            Err(IntegrationError::Unstable { .. }) => {
                assert!(singular < 3);
                mixed += usize::from(singular > 0);
            }
            other => panic!("{other:?} for {x}"),
        }
    }
    println!("{mixed} of 99 lines are singular from some propagators only");
    assert!(mixed > 0);
}

/// The errors of the reduction, in the caller's numbering of the propagators.
#[test]
fn errors_name_the_propagators_as_given() {
    let quadrature = Quadrature::new(4);
    let accuracy = Accuracy {
        target: 1e-2,
        cut: 1e-2,
    };
    let numerator = random_numerator(&mut ChaCha8Rng::seed_from_u64(4), 2);
    // Offsets 0, 2 and 3 lie on a line.
    let nested = Point::euclidean(
        &[1.0; 4],
        &[[0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0]],
    );
    let singular = TensorError::SingularGram {
        propagators: vec![0, 2, 3],
    };
    let (propagators, offsets) = (nested.propagators(), vectors(&nested));
    for first in 0..4 {
        let result = integrate_from(&quadrature, 0.0, &propagators, &offsets, &numerator, first);
        assert_eq!(result, Err(singular.clone()), "from {first}");
    }
    let search = |scalars: &dyn ScalarIntegrals| -> Result<StableIntegral, IntegrationError> {
        integrate(scalars, 0.0, &propagators, &offsets, &numerator, accuracy)
    };
    assert_eq!(search(&quadrature), Err(singular.into()));
    assert!(matches!(
        search(&Massless),
        Err(IntegrationError::Tensor(TensorError::Scalar(_)))
    ));
}

//! Hand-built clusterings and the properties a jet algorithm must have. The comparison
//! with FastJet is `tests/jet_fastjet_reference.rs`.

use std::f64::consts::PI;

use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

use super::*;

const ALL: [Algorithm; 3] = [Algorithm::Kt, Algorithm::CambridgeAachen, Algorithm::AntiKt];

fn massless(pt: f64, y: f64, phi: f64) -> Momentum {
    Momentum::new(pt * y.cosh(), pt * phi.cos(), pt * phi.sin(), pt * y.sinh())
}

fn cluster(algorithm: Algorithm, radius: f64, particles: &[Momentum]) -> ClusterSequence {
    JetDefinition::new(algorithm, radius)
        .unwrap()
        .cluster(particles)
}

fn components(p: &Momentum) -> [f64; 4] {
    [p.e(), p.px(), p.py(), p.pz()]
}

/// The largest difference of two momenta's components.
fn distance(a: &Momentum, b: &Momentum) -> f64 {
    let (a, b) = (components(a), components(b));
    a.iter()
        .zip(b)
        .fold(0.0, |max, (a, b)| max.max((a - b).abs()))
}

fn constituents(jets: &[Jet]) -> Vec<Vec<usize>> {
    jets.iter().map(|j| j.constituents.clone()).collect()
}

fn random_event(rng: &mut ChaCha8Rng) -> Vec<Momentum> {
    let n = rng.random_range(2..=5);
    (0..n)
        .map(|_| {
            massless(
                rng.random_range(5.0..200.0),
                rng.random_range(-2.0..2.0),
                rng.random_range(-PI..PI),
            )
        })
        .collect()
}

/// Two particles are one jet below the radius and two above it, across the `±π` seam of
/// the azimuth too, and each step's distance is the one worked out by hand.
///
/// Catches a radius that is not squared, an azimuth difference above `π`, the wrong power
/// of the transverse momentum, and `min` taken for `max`.
#[test]
fn two_particles_merge_within_the_radius() {
    for algorithm in ALL {
        let [soft, hard]: [f64; 2] = match algorithm {
            Algorithm::Kt => [9.0, 1600.0],
            Algorithm::CambridgeAachen => [1.0, 1.0],
            Algorithm::AntiKt => [1.0 / 9.0, 1.0 / 1600.0],
        };
        for (dy, dphi, merged) in [(0.3, 0.5, true), (0.4, 0.6, false)] {
            let pair = [
                massless(40.0, 1.0, PI - 0.1),
                massless(3.0, 1.0 + dy, -PI - 0.1 + dphi),
            ];
            let sequence = cluster(algorithm, 0.7, &pair);
            let jets = sequence.jets(0.0);
            assert_eq!(jets.len(), if merged { 1 } else { 2 }, "{algorithm:?}");
            let first = sequence.steps()[0].distance;
            let want = if merged {
                soft.min(hard) * (dy * dy + dphi * dphi) / 0.49
            } else {
                soft.min(hard)
            };
            assert!((first / want - 1.0).abs() < 1e-12, "{first} against {want}");
        }
    }
}

/// Four particles in a row, whose first merging, and in one case number of jets, tells
/// the three algorithms apart.
///
/// Catches two algorithms exchanged, and distances not recomputed after a merging.
#[test]
fn the_algorithms_differ_in_what_they_merge_first() {
    let at = |pt, y| massless(pt, y, 0.3);
    let first_pair =
        |algorithm, event: &[Momentum]| match cluster(algorithm, 1.0, event).steps()[0].kind {
            StepKind::Merge { first, second, .. } => [first, second],
            other => panic!("{other:?}"),
        };
    // Two soft ones 0.5 apart, two hard ones 0.3 apart, one hard and one soft 0.4 apart.
    let row = [at(1.0, 0.0), at(1.1, 0.5), at(100.0, 0.9), at(90.0, 1.2)];
    assert_eq!(first_pair(Algorithm::Kt, &row), [1, 2]);
    assert_eq!(first_pair(Algorithm::CambridgeAachen, &row), [2, 3]);
    assert_eq!(first_pair(Algorithm::AntiKt, &row), [2, 3]);

    // The soft pair is merged first by all but anti-kT, and drags its far member in.
    let chain = [at(1.0, 0.0), at(2.0, 0.6), at(100.0, 1.3)];
    let jets = |algorithm| constituents(&cluster(algorithm, 1.0, &chain).jets(0.0));
    assert_eq!(jets(Algorithm::Kt), [vec![0, 1, 2]]);
    assert_eq!(jets(Algorithm::CambridgeAachen), [vec![0, 1, 2]]);
    assert_eq!(jets(Algorithm::AntiKt), [vec![1, 2], vec![0]]);
}

/// The `kT` distances of three separated particles are their `kT²`, softest first, and of
/// a merging the relative transverse momentum.
///
/// Catches the distance of a step attributed to the wrong multiplicity, which the
/// comparison of jets alone does not see, and a running maximum that is not one.
#[test]
fn distances_are_indexed_by_the_multiplicity_they_lead_to() {
    let apart = [
        massless(30.0, -2.0, 0.0),
        massless(10.0, 0.0, 2.0),
        massless(20.0, 2.0, -2.0),
    ];
    let kt = cluster(Algorithm::Kt, 0.5, &apart);
    for (n, want) in [(0, 900.0), (1, 400.0), (2, 100.0), (3, 0.0), (7, 0.0)] {
        assert!((kt.distance_to(n) - want).abs() < 1e-9, "to {n}");
        assert!((kt.max_distance_to(n) - want).abs() < 1e-9, "to {n}");
    }
    let anti = cluster(Algorithm::AntiKt, 0.5, &apart);
    assert!((anti.distance_to(2) - 1.0 / 900.0).abs() < 1e-12);

    // Balanced momenta: their sum has a smaller transverse momentum than either.
    let falling = [massless(10.0, 0.0, 0.0), massless(9.0, 0.0, 3.0)];
    let kt = cluster(Algorithm::Kt, 3.2, &falling);
    assert!(kt.distance_to(0) < 0.1 * kt.distance_to(1));
    assert_eq!(kt.max_distance_to(0), kt.distance_to(1));
}

/// Jets are ordered by transverse momentum, cut on it, share out the particles, and add
/// up to them; their order does not depend on that of the particles, nor does a boost
/// along the beam change them.
///
/// Catches a particle lost or counted twice, a cut on anything but the transverse
/// momentum, and pseudorapidity or an angle in the place of rapidity.
#[test]
fn jets_partition_the_particles_in_any_frame_along_the_beam() {
    let mut rng = ChaCha8Rng::seed_from_u64(41);
    for _ in 0..200 {
        let event = random_event(&mut rng);
        let n = event.len();
        let shifted: Vec<Momentum> = event.iter().map(|p| p.boost([0.0, 0.0, 0.7])).collect();
        let reversed: Vec<Momentum> = event.iter().rev().copied().collect();
        for algorithm in ALL {
            let sequence = cluster(algorithm, 0.8, &event);
            assert_eq!(sequence.steps().len(), n);
            let jets = sequence.jets(0.0);
            let mut all: Vec<usize> = jets.iter().flat_map(|j| j.constituents.clone()).collect();
            all.sort_unstable();
            assert_eq!(all, (0..n).collect::<Vec<_>>());
            assert_eq!(sequence.jet_momenta().count(), jets.len());
            for jet in &jets {
                let sum = (jet.constituents.iter().map(|&i| event[i]))
                    .reduce(|a, b| a + b)
                    .unwrap();
                assert!(distance(&sum, &jet.momentum) < 1e-11);
            }
            assert!(jets.windows(2).all(|w| w[0].pt() >= w[1].pt()));
            let hard = sequence.jets(50.0);
            assert_eq!(hard.len(), jets.iter().filter(|j| j.pt() >= 50.0).count());
            assert_eq!(hard[..], jets[..hard.len()]);

            let boosted = cluster(algorithm, 0.8, &shifted).jets(0.0);
            assert_eq!(constituents(&boosted), constituents(&jets));
            let mut mirrored = constituents(&cluster(algorithm, 0.8, &reversed).jets(0.0));
            for jet in &mut mirrored {
                jet.iter_mut().for_each(|i| *i = n - 1 - *i);
                jet.sort_unstable();
            }
            assert_eq!(mirrored, constituents(&jets));
        }
    }
}

/// A particle along the beam is a jet of no transverse momentum and leaves the others
/// alone; so does one with no momentum at all.
///
/// Catches a `NaN` that makes the clustering lose an object or never end.
#[test]
fn particles_along_the_beam_do_not_disturb_the_others() {
    let hard = massless(50.0, 0.4, 1.0);
    let event = [
        Momentum::new(100.0, 0.0, 0.0, 100.0),
        hard,
        Momentum::new(80.0, 0.0, 0.0, 80.0),
        Momentum::new(0.0, 0.0, 0.0, 0.0),
        Momentum::new(70.0, 0.0, 0.0, -70.0),
    ];
    for algorithm in ALL {
        let sequence = cluster(algorithm, 1.0, &event);
        assert_eq!(sequence.jets(0.0).len(), 5, "{algorithm:?}");
        let jets = sequence.jets(1e-3);
        assert_eq!(constituents(&jets), [vec![1]]);
        assert_eq!(distance(&jets[0].momentum, &hard), 0.0);
    }
    assert!(cluster(Algorithm::Kt, 1.0, &[]).jets(0.0).is_empty());
}

/// The rapidity of a massive jet is not its pseudorapidity, and a momentum within
/// `1e-9` of the beam direction has both right.
#[test]
fn rapidity_and_pseudorapidity_are_told_apart() {
    let jet = |momentum| Jet {
        momentum,
        constituents: vec![0],
    };
    let (mt, y) = (5.0_f64, 1.3_f64);
    let massive = jet(Momentum::new(mt * y.cosh(), 3.0, 0.0, mt * y.sinh()));
    assert!((massive.rapidity() - y).abs() < 1e-14);
    assert!((massive.pseudorapidity() - (mt * y.sinh() / 3.0).asinh()).abs() < 1e-14);
    assert!(massive.pseudorapidity() > y + 0.3);
    for y in [-20.0, -3.0, 0.0, 20.0] {
        let forward = jet(massless(1.0, y, 0.2));
        assert!((forward.rapidity() - y).abs() < 1e-13);
        assert!((forward.pseudorapidity() - y).abs() < 1e-13);
    }
    for radius in [0.0, -0.4, f64::NAN, f64::INFINITY] {
        assert!(JetDefinition::new(Algorithm::Kt, radius).is_err());
    }
}

/// The hard jets of `event` and of `perturbed`, the same up to an emission of size
/// `epsilon`, agree in number and to a few times `epsilon` in every component.
fn assert_same_jets(
    definition: JetDefinition,
    event: &[Momentum],
    perturbed: &[Momentum],
    epsilon: f64,
) {
    const PT_MIN: f64 = 4.0;
    let [before, after] = [event, perturbed].map(|e| definition.cluster(e).jets(PT_MIN));
    let what = format!("{definition:?}, ε = {epsilon:e}: {before:?} against {after:?}");
    assert_eq!(before.len(), after.len(), "{what}");
    for (a, b) in before.iter().zip(&after) {
        assert!(
            distance(&a.momentum, &b.momentum) <= 20.0 * epsilon * 200.0,
            "{what}"
        );
    }
}

/// Infrared and collinear safety: with a particle of relative transverse momentum `ε`
/// added anywhere, or one split in two an angle `ε` apart, the hard jets are those of the
/// original event up to terms of order `ε`, which goes down to `1e-9`.
///
/// Catches a soft particle that decides what two hard ones do, a collinear pair told
/// from its sum, and a recombination that loses momentum. Blind to a wrong but safe
/// distance, such as another power of the transverse momentum.
#[test]
fn soft_and_collinear_emissions_do_not_change_the_jets() {
    let mut rng = ChaCha8Rng::seed_from_u64(7);
    let mut merged = 0;
    for _ in 0..400 {
        let event = random_event(&mut rng);
        let radius = rng.random_range(0.3..1.2);
        let [y, phi] = [rng.random_range(-3.0..3.0), rng.random_range(-PI..PI)];
        let (split, z) = (
            rng.random_range(0..event.len()),
            rng.random_range(0.02..0.98),
        );
        let around = rng.random_range(0.0..2.0 * PI);
        for epsilon in [1e-5, 1e-7, 1e-9] {
            let mut soft = event.clone();
            soft.insert(split, massless(100.0 * epsilon, y, phi));

            let parent = event[split];
            let (pt, y0) = (transverse_momentum(&parent), rapidity(&parent));
            let phi0 = parent.py().atan2(parent.px());
            let half = |fraction: f64, sign: f64| {
                let shift = sign * epsilon * (1.0 - fraction);
                massless(
                    fraction * pt,
                    y0 + shift * around.sin(),
                    phi0 + shift * around.cos(),
                )
            };
            let mut collinear = event.clone();
            collinear[split] = half(z, 1.0);
            collinear.push(half(1.0 - z, -1.0));

            for algorithm in ALL {
                let definition = JetDefinition::new(algorithm, radius).unwrap();
                assert_same_jets(definition, &event, &soft, epsilon);
                assert_same_jets(definition, &event, &collinear, epsilon);
                merged += usize::from(definition.cluster(&event).jets(0.0).len() < event.len());
            }
        }
    }
    assert!(
        merged > 400,
        "only {merged} events have a jet of several particles"
    );
}

use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

use super::*;
use crate::nlo::fks::map::{Born, Emission, RadiationMap};
use crate::nlo::fks::sectors::{sectors, BornSectors};
use crate::nlo::subtraction::Legs;
use crate::phasespace::rambo::rambo_massless;

const FLAVOURS: [i64; 2] = [1, 2];

fn beams(sqrt_s: f64) -> [Momentum; 2] {
    let e = 0.5 * sqrt_s;
    [
        Momentum::new(e, 0.0, 0.0, e),
        Momentum::new(e, 0.0, 0.0, -e),
    ]
}

/// Every flavour assignment of `p p > e- e+` and `n` partons with two flavours
/// and at least one quark line.
fn borns(n: usize) -> Vec<Legs> {
    let partons = [21, 1, -1, 2, -2];
    let mut found: Vec<Legs> = Vec::new();
    let total = partons.len().pow(n as u32 + 2);
    for code in 0..total {
        let mut code = code;
        let flavours: Vec<i64> = (0..n + 2)
            .map(|_| {
                let parton = partons[code % partons.len()];
                code /= partons.len();
                parton
            })
            .collect();
        let (incoming, outgoing) = flavours.split_at(2);
        let conserved = FLAVOURS.iter().all(|&q| {
            let net = |legs: &[i64]| -> i64 {
                legs.iter()
                    .filter(|pdg| pdg.abs() == q)
                    .map(|pdg| pdg.signum())
                    .sum()
            };
            net(incoming) == net(outgoing)
        });
        if conserved && flavours.iter().any(|&pdg| pdg != 21) && outgoing.is_sorted() {
            found.push(Legs::new(incoming, &[&[11, -11], outgoing].concat()));
        }
    }
    found
}

/// Every assignment of the legs of `canonical` to those of `order`.
fn assignments(order: &[i64], canonical: &[i64]) -> Vec<Vec<usize>> {
    let Some((&first, rest)) = order.split_first() else {
        return vec![Vec::new()];
    };
    let mut found = Vec::new();
    for (leg, &pdg) in canonical.iter().enumerate() {
        if pdg == first {
            // 0 matches no leg.
            let mut left = canonical.to_vec();
            left[leg] = 0;
            for mut tail in assignments(rest, &left) {
                tail.insert(0, leg);
                found.push(tail);
            }
        }
    }
    found
}

/// The sectors of a real subprocess, those of every Born that reaches it, with
/// their symmetry factors and averaged over the exchange of identical legs, add
/// to one at any point.
///
/// Catches a sector missing or counted twice, a wrong `ς`, a denominator that
/// differs between the Borns of one real subprocess, and a gluon pair without
/// `h`. Cannot see the exponent of the distance, nor the plateaus of `h`, whose
/// symmetry they respect.
#[test]
fn the_sectors_of_a_real_process_add_to_one() {
    let mut rng = ChaCha8Rng::seed_from_u64(11);
    for (list, n_partons, n_reals) in [
        (borns(0), 1, 12),
        (borns(1), 2, 34),
        (borns(2), 3, 50),
        // One Born generated alone: the denominators shrink with the list.
        (vec![Legs::new(&[2, -2], &[11, -11, 21, 21])], 3, 5),
    ] {
        let all: Vec<_> = sectors(&list, &FLAVOURS)
            .expect("massless Borns")
            .into_iter()
            .flat_map(|BornSectors { sectors, .. }| sectors)
            .collect();
        let mut reals: Vec<Vec<i64>> = all
            .iter()
            .map(|sector| {
                let (incoming, outgoing) = sector.real.pdg().split_at(2);
                let mut outgoing = outgoing.to_vec();
                outgoing.sort_unstable();
                [incoming, &outgoing].concat()
            })
            .collect();
        reals.sort_unstable();
        reals.dedup();
        assert_eq!(reals.len(), n_reals);
        for real in &reals {
            for _ in 0..3 {
                let mut momenta = beams(1000.0).to_vec();
                momenta.extend(rambo_massless(1000.0, n_partons + 2, &mut rng));
                let mut sum = 0.0;
                for sector in &all {
                    let pdg = sector.real.pdg();
                    if pdg[..2] != real[..2] {
                        continue;
                    }
                    let orders = assignments(&pdg[2..], &real[2..]);
                    let function = SectorFunction::new(sector);
                    for order in &orders {
                        let mut placed = momenta[..2].to_vec();
                        placed.extend(order.iter().map(|&leg| momenta[2 + leg]));
                        sum += sector.multiplicity * function.event(&placed) / orders.len() as f64;
                    }
                }
                assert!((sum - 1.0).abs() < 1e-11, "{real:?}: {sum}");
            }
        }
    }
}

/// `h` at points worked out by hand: catches missing plateaus and a wrong
/// power, neither of which the partition sees.
#[test]
fn h_has_plateaus_and_its_values_between() {
    assert_eq!(h(0.0), 1.0);
    assert_eq!(h(0.0099), 1.0);
    assert_eq!(h(0.9901), 0.0);
    assert_eq!(h(1.0), 0.0);
    // x = 1/4: 9/16 over 10/16.
    assert!((h(0.255) - 0.9).abs() < 1e-14);
    assert!((h(0.745) - 0.1).abs() < 1e-14);
}

/// `S` for a gluon between two beams, by hand: at `cos θ = 3/5` its distances
/// to them are in the ratio `(1/4)^{3/2} = 1/8`. Catches the exponent, and
/// which of the two distances is in the numerator.
#[test]
fn the_distance_has_the_power_three_halves() {
    let born = Legs::new(&[2, -2], &[11, -11]);
    let list = sectors(std::slice::from_ref(&born), &FLAVOURS).expect("massless Borns");
    let mut momenta = beams(10.0).to_vec();
    momenta.extend([Momentum::new(0.0, 0.0, 0.0, 0.0); 2]);
    momenta.push(Momentum::new(1.0, 0.8, 0.0, 0.6));
    for (j, want) in [(0, 8.0 / 9.0), (1, 1.0 / 9.0)] {
        let sector = list[0]
            .sectors
            .iter()
            .find(|sector| sector.j == j && sector.is_soft_singular())
            .expect("a gluon from either beam");
        let function = SectorFunction::new(sector);
        assert!((function.event(&momenta) - want).abs() < 1e-14);
        assert!((function.soft(&momenta, &momenta[4]) - want).abs() < 1e-14);
    }
}

/// Each analytic limit against `S` near it, along the sector's own map, for
/// every sector of one and of two partons in the Born: each difference must end
/// small, and their sum fall with the distance to the limit.
///
/// Catches a pair kept or dropped wrongly in a limit, `h` applied in the soft
/// limit or left out of the collinear one, and a limit evaluated on the wrong
/// momenta. Cannot see an error common to the function and its limit.
#[test]
fn limits_are_approached() {
    let mut rng = ChaCha8Rng::seed_from_u64(12);
    let mut damped = 0;
    let mut differences = [[0.0; 2]; 3];
    for list in [borns(1), borns(2)] {
        for BornSectors { born, sectors } in sectors(&list, &FLAVOURS).expect("massless Borns") {
            let mut momenta = beams(500.0).to_vec();
            momenta.extend(rambo_massless(500.0, born.pdg().len() - 2, &mut rng));
            let point = Born {
                momenta: &momenta,
                fractions: [0.1, 0.2],
            };
            for sector in &sectors {
                let function = SectorFunction::new(sector);
                let map = RadiationMap::new(point, sector.j);
                let phi = 6.0 * rng.random::<f64>();
                let real = |xi: f64, one_minus_y: f64| {
                    map.real(&Emission {
                        xi,
                        one_minus_y,
                        phi,
                    })
                };
                let xi = 0.4 * map.xi_max(0.0).min(map.xi_max(0.7));
                let soft = real(0.0, 0.7);
                let soft = function.soft(&soft.momenta, &soft.direction);
                let collinear = function.collinear(&real(xi, 0.0).momenta);
                damped += usize::from(collinear < 0.999);
                let at_corner = real(0.0, 0.0);
                assert_eq!(function.soft(&at_corner.momenta, &at_corner.direction), 1.0);
                for (n, (limit, near)) in [
                    (soft, [(1e-3, 0.7), (1e-6, 0.7)]),
                    (collinear, [(xi, 1e-3), (xi, 1e-6)]),
                    (function.soft_collinear(), [(1e-3, 1e-3), (1e-6, 1e-6)]),
                ]
                .into_iter()
                .enumerate()
                {
                    let [far, close] = near.map(|(xi, one_minus_y)| {
                        (function.event(&real(xi, one_minus_y).momenta) - limit).abs()
                    });
                    assert!(close < 1e-3, "{} limit {n}: {far}, {close}", sector.real);
                    differences[n][0] += far;
                    differences[n][1] += close;
                }
            }
        }
    }
    for [far, close] in differences {
        assert!(close < 1e-2 * far, "{far} then {close}");
    }
    assert!(damped > 0, "no collinear limit with h below one");
}

/// Where a pair other than the sector's own becomes collinear or soft, `S`
/// vanishes. Catches a singular pair missing from the denominators.
#[test]
fn other_singularities_are_suppressed() {
    let list = borns(1);
    let mut rng = ChaCha8Rng::seed_from_u64(13);
    let mut checked = 0;
    for BornSectors { sectors, .. } in sectors(&list, &FLAVOURS).expect("massless Borns") {
        for sector in &sectors {
            let function = SectorFunction::new(sector);
            for &(k, l) in &sector.singular_pairs {
                if (k, l) == (sector.j, sector.i()) {
                    continue;
                }
                let mut momenta = beams(500.0).to_vec();
                momenta.extend(rambo_massless(500.0, 4, &mut rng));
                // Not on the energy-momentum shell of the event, which S does
                // not ask for.
                let tilt = Momentum::new(0.0, 1e-5, 1e-5, 0.0);
                let p = momenta[k] * 0.3 + tilt;
                momenta[l] = Momentum::new(p.p3(), p.px(), p.py(), p.pz());
                assert!(
                    function.event(&momenta) < 1e-6,
                    "{} ({k}, {l})",
                    sector.real
                );
                checked += 1;
            }
        }
    }
    assert!(checked > 100);
}

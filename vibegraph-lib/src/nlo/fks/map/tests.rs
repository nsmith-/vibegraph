use nalgebra::DMatrix;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

use super::*;
use crate::phasespace::rambo::{rambo_massive, rambo_massless};

const SQRT_S: f64 = 300.0;

fn beams() -> [Momentum; 2] {
    let e = 0.5 * SQRT_S;
    [
        Momentum::new(e, 0.0, 0.0, e),
        Momentum::new(e, 0.0, 0.0, -e),
    ]
}

fn with_beams(outgoing: Vec<Momentum>) -> Vec<Momentum> {
    beams().into_iter().chain(outgoing).collect()
}

/// `X j j` with `X` of mass 91 at leg 2.
fn born_momenta(rng: &mut ChaCha8Rng) -> Vec<Momentum> {
    with_beams(rambo_massive(SQRT_S, &[91.0, 0.0, 0.0], rng))
}

fn distance(p: &Momentum, q: &Momentum) -> f64 {
    let d = *p + *q * -1.0;
    d.e().hypot(d.p3())
}

fn sum<'a>(momenta: impl IntoIterator<Item = &'a Momentum>) -> Momentum {
    momenta
        .into_iter()
        .fold(Momentum::new(0.0, 0.0, 0.0, 0.0), |a, &b| a + b)
}

fn assert_close(got: f64, want: f64, tolerance: f64, what: &str) {
    assert!(
        (got - want).abs() <= tolerance * want.abs(),
        "{what}: {got} against {want}"
    );
}

/// Emissions over the whole range, half of them within `1e-6` of a limit.
fn emission(map: &RadiationMap, rng: &mut ChaCha8Rng) -> Emission {
    let mut fraction = |smallest: f64| {
        if rng.random::<bool>() {
            rng.random::<f64>()
        } else {
            smallest.powf(rng.random::<f64>())
        }
    };
    let one_minus_y = 2.0 * fraction(1e-6);
    Emission {
        xi: map.xi_max(one_minus_y) * fraction(1e-6),
        one_minus_y,
        phi: 2.0 * PI * rng.random::<f64>(),
    }
}

const FRACTIONS: [[f64; 2]; 3] = [[0.02, 0.3], [0.6, 0.004], [0.9, 0.5]];

/// Real points are physical and have the variables they were made from: on
/// shell, momentum conserved, `ξ`, `y` and `φ` recovered in the partonic centre
/// of mass, the legs other than `(i, j)` with their mass kept, and `x₁x₂`
/// scaling with `ŝ`.
///
/// Catches a wrong angle, energy or boost in either map. Cannot see which Born
/// configuration belongs to a real one: any boost of the right size passes.
#[test]
fn real_points_have_their_variables() {
    let mut rng = ChaCha8Rng::seed_from_u64(21);
    for draw in 0..2000 {
        let momenta = born_momenta(&mut rng);
        let fractions = FRACTIONS[draw % 3];
        for j in [0, 1, 3, 4] {
            let map = RadiationMap::new(
                Born {
                    momenta: &momenta,
                    fractions,
                },
                j,
            );
            let emission = emission(&map, &mut rng);
            let point = map.real(&emission);
            let real = &point.momenta;
            let total = real[0] + real[1];
            assert!(distance(&total, &sum(&real[2..])) < 1e-9 * total.e());
            assert_close(total.m2(), point.s_hat, 1e-11, "ŝ");
            assert_close(
                point.fractions[0] * point.fractions[1] / point.s_hat,
                fractions[0] * fractions[1] / (SQRT_S * SQRT_S),
                1e-12,
                "x₁x₂/ŝ",
            );
            for (leg, k) in real.iter().enumerate() {
                let mass = if leg == 2 { 91.0 } else { 0.0 };
                assert!((k.m2() - mass * mass).abs() < 1e-10 * total.e() * total.e());
            }
            // Energies in the partonic centre of mass, by invariants.
            let root_s = point.s_hat.sqrt();
            let energy =
                |k: &Momentum| (massless_dot(&real[0], k) + massless_dot(&real[1], k)) / root_s;
            let (k_i, k_j) = (&real[5], &real[j]);
            assert_close(2.0 * energy(k_i) / root_s, emission.xi, 1e-9, "ξ");
            let one_minus_y = massless_dot(k_i, k_j) / (energy(k_i) * energy(k_j));
            assert_close(one_minus_y, emission.one_minus_y, 1e-6, "1 − y");
        }
    }
}

/// [`project`] undoes [`RadiationMap::real`] to rounding, close to the limits
/// too, and in a frame boosted along the beam. Catches a sign or a frame in
/// either that the other does not share.
#[test]
fn projection_undoes_the_map() {
    let mut rng = ChaCha8Rng::seed_from_u64(22);
    for draw in 0..2000 {
        let momenta = born_momenta(&mut rng);
        let fractions = FRACTIONS[draw % 3];
        let boost = (2.0 * rng.random::<f64>() - 1.0).exp();
        for j in [0, 1, 3, 4] {
            let map = RadiationMap::new(
                Born {
                    momenta: &momenta,
                    fractions,
                },
                j,
            );
            let emission = emission(&map, &mut rng);
            let point = map.real(&emission);
            let boosted: Vec<_> = point
                .momenta
                .iter()
                .map(|k| boost_along_beam(k, boost))
                .collect();
            for real in [&point.momenta, &boosted] {
                let back = project(real, point.fractions, j);
                assert_close(back.emission.xi, emission.xi, 1e-8, "ξ");
                assert_close(
                    back.emission.one_minus_y,
                    emission.one_minus_y,
                    1e-6,
                    "1 − y",
                );
                let turn = (back.emission.phi - emission.phi).rem_euclid(2.0 * PI);
                assert!(turn.min(2.0 * PI - turn) < 1e-5, "φ off by {turn}");
                for (got, want) in back.fractions.iter().zip(fractions) {
                    assert_close(*got, want, 1e-8, "x̄");
                }
                for (leg, (got, want)) in back.momenta.iter().zip(&momenta).enumerate() {
                    assert!(
                        distance(got, want) < 1e-7 * SQRT_S,
                        "j = {j}, leg {leg}: {got} against {want}, {emission:?}"
                    );
                }
            }
        }
    }
}

/// At `ξ = 0`, at `y = 1` and at both, the point is the Born with the leg that
/// splits shared between `i` and `j`, the event's momenta tend to it, and an
/// incoming `j` alone has its momentum fraction raised, by `1/(1−ξ)`. Catches a
/// counter-event over another Born than the event's, and a not-a-number at a
/// limit.
#[test]
fn limits_sit_on_the_born() {
    let mut rng = ChaCha8Rng::seed_from_u64(23);
    for draw in 0..200 {
        let momenta = born_momenta(&mut rng);
        let fractions = FRACTIONS[draw % 3];
        for j in [0, 1, 3, 4] {
            let map = RadiationMap::new(
                Born {
                    momenta: &momenta,
                    fractions,
                },
                j,
            );
            let xi = 0.7 * map.xi_max(0.0);
            let wide = 2.0 * rng.random::<f64>();
            let phi = 2.0 * PI * rng.random::<f64>();
            for (xi, one_minus_y) in [(0.0, wide), (xi, 0.0), (0.0, 0.0)] {
                let point = map.real(&Emission {
                    xi,
                    one_minus_y,
                    phi,
                });
                let mut merged = point.momenta.clone();
                let k_i = merged.pop().expect("i is the last leg");
                let mut want = fractions;
                if j < 2 {
                    merged[j] = merged[j] + k_i * -1.0;
                    // The incoming energies need not balance at y = 1; the
                    // invariant mass is the Born's.
                    assert_close(
                        2.0 * massless_dot(&merged[0], &merged[1]),
                        SQRT_S * SQRT_S,
                        1e-10,
                        "s̄",
                    );
                    want[j] /= 1.0 - xi;
                } else {
                    merged[j] = merged[j] + k_i;
                }
                for (got, want) in point.fractions.iter().zip(want) {
                    assert_close(*got, want, 1e-12, "x");
                }
                for (got, want) in merged.iter().zip(&momenta).skip(2) {
                    assert!(distance(got, want) < 1e-10 * SQRT_S, "j = {j}");
                }
                assert_close(point.direction.e(), 1.0, 1e-14, "n⁰");
                assert!(distance(&(point.direction * k_i.e()), &k_i) < 1e-10 * SQRT_S);
                assert_close(point.transverse.p3(), 1.0, 1e-14, "|q̂|");
                assert!(point.jacobian.is_finite() && point.jacobian > 0.0);

                let near = map.real(&Emission {
                    xi: xi.max(1e-9),
                    one_minus_y: one_minus_y.max(1e-14),
                    phi,
                });
                for (got, want) in near.momenta.iter().zip(&point.momenta) {
                    assert!(distance(got, want) < 1e-5 * SQRT_S, "j = {j}");
                }
                assert_close(near.jacobian, point.jacobian, 1e-6, "J");
            }
        }
    }
}

/// `|det ∂f/∂v|` by central differences.
fn determinant(v: &[f64], f: impl Fn(&[f64]) -> Vec<f64>) -> f64 {
    let n = v.len();
    let mut matrix = DMatrix::zeros(n, n);
    for column in 0..n {
        let step = 1e-5 * v[column].abs().max(1e-3);
        let shifted = |by: f64| {
            let mut v = v.to_vec();
            v[column] += by;
            f(&v)
        };
        let (up, down) = (shifted(step), shifted(-step));
        assert_eq!(up.len(), n);
        for row in 0..n {
            matrix[(row, column)] = (up[row] - down[row]) / (2.0 * step);
        }
    }
    matrix.determinant().abs()
}

fn massless(p: &[f64]) -> Momentum {
    on_shell(Momentum::new(0.0, p[0], p[1], p[2]))
}

/// `1/((2π)³ 2E)`.
fn one_particle(k: &Momentum) -> f64 {
    1.0 / (2.0 * k.e() * (2.0 * PI).powi(3))
}

/// The Jacobian at a point against the determinant of the map between the
/// momenta of the two configurations, by finite differences.
///
/// Outgoing `j`, total momentum at rest: `dΦ_n` is `Π d³k/2E(2π)³` over all
/// legs but one, whose momentum is fixed, times a function of `√ŝ` alone, which
/// the map keeps. Incoming `j`: `dx₁dx₂ dΦ_n` is the product over all outgoing
/// legs with the transverse momentum of one fixed, times `2(2π)⁴/S`.
///
/// Catches any factor of the measure point by point: `E_j/Ē_m`, the `1/(1−ξ)`,
/// `ŝ` against `s̄`, and the constant. Cannot see the edges of the region.
#[test]
fn the_jacobian_is_that_of_the_momenta() {
    let mut rng = ChaCha8Rng::seed_from_u64(24);
    for _ in 0..20 {
        let legs = rambo_massless(SQRT_S, 3, &mut rng);
        let radiation = [
            0.1 + 0.6 * rng.random::<f64>(),
            0.2 + 1.6 * rng.random::<f64>(),
            1.0 + 4.0 * rng.random::<f64>(),
        ];

        let born_of = |v: &[f64]| {
            let first = massless(&v[..3]);
            let second = massless(&v[3..6]);
            let third = on_shell((first + second) * -1.0);
            let e = 0.5 * (first.e() + second.e() + third.e());
            vec![
                Momentum::new(e, 0.0, 0.0, e),
                Momentum::new(e, 0.0, 0.0, -e),
                first,
                second,
                third,
            ]
        };
        let real_of = |v: &[f64], j: usize| {
            let momenta = born_of(v);
            let map = RadiationMap::new(
                Born {
                    momenta: &momenta,
                    fractions: [0.1, 0.1],
                },
                j,
            );
            let one_minus_y = v[7];
            map.real(&Emission {
                xi: v[6],
                one_minus_y,
                phi: v[8],
            })
        };
        let mut v: Vec<f64> = legs[..2]
            .iter()
            .flat_map(|k| [k.px(), k.py(), k.pz()])
            .chain(radiation)
            .collect();
        for j in 2..5 {
            v[6] = radiation[0] * 2.0 * legs[j - 2].e() / SQRT_S;
            let point = real_of(&v, j);
            let spatial = |v: &[f64]| -> Vec<f64> {
                // Leg 2 is left out: momentum conservation fixes it.
                real_of(v, j).momenta[3..]
                    .iter()
                    .flat_map(|k| [k.px(), k.py(), k.pz()])
                    .collect()
            };
            let real: f64 = point.momenta[2..].iter().map(one_particle).product();
            let born: f64 = legs.iter().map(one_particle).product();
            assert_close(
                point.jacobian * v[6],
                determinant(&v, spatial) * real / born,
                1e-5,
                "outgoing j",
            );
        }

        // Laboratory momenta of two outgoing legs with total transverse
        // momentum zero, at a proton energy that makes the fractions small.
        let beam_energy = 6500.0;
        let on_beams = |v: &[f64], j: usize| {
            let first = massless(&v[..3]);
            let second = massless(&[-v[0], -v[1], v[3]]);
            let total = first + second;
            let fractions = [
                (total.e() + total.pz()) / (2.0 * beam_energy),
                (total.e() - total.pz()) / (2.0 * beam_energy),
            ];
            let to_lab = (fractions[0] / fractions[1]).sqrt();
            let e = 0.5 * total.m();
            let momenta = [
                Momentum::new(e, 0.0, 0.0, e),
                Momentum::new(e, 0.0, 0.0, -e),
                boost_along_beam(&first, to_lab.recip()),
                boost_along_beam(&second, to_lab.recip()),
            ];
            let point = RadiationMap::new(
                Born {
                    momenta: &momenta,
                    fractions,
                },
                j,
            )
            .real(&Emission {
                xi: v[4],
                one_minus_y: v[5],
                phi: v[6],
            });
            let lab: Vec<_> = point
                .momenta
                .iter()
                .map(|k| boost_along_beam(k, to_lab))
                .collect();
            (point, lab)
        };
        let v = [
            legs[0].px(),
            legs[0].py(),
            legs[0].pz(),
            legs[1].pz() + 200.0,
            radiation[0],
            radiation[1],
            radiation[2],
        ];
        for j in 0..2 {
            let (point, lab) = on_beams(&v, j);
            for (k, x) in lab.iter().zip(point.fractions) {
                assert_close(
                    k.e(),
                    x * beam_energy,
                    1e-10,
                    "x E = energy in the laboratory",
                );
            }
            let coordinates = |v: &[f64]| -> Vec<f64> {
                let (_, lab) = on_beams(v, j);
                let mut found: Vec<f64> = lab[3..]
                    .iter()
                    .flat_map(|k| [k.px(), k.py(), k.pz()])
                    .collect();
                found.push(lab[2].pz());
                found
            };
            let real: f64 = lab[2..].iter().map(one_particle).product();
            let first = massless(&v[..3]);
            let second = massless(&[-v[0], -v[1], v[3]]);
            let born = one_particle(&first) * one_particle(&second);
            assert_close(
                point.jacobian * v[4],
                determinant(&v, coordinates) * real / born,
                1e-5,
                "incoming j",
            );
        }
    }
}

/// The outgoing map covers the whole phase space of the real event once: from
/// a leg of mass `M` and a massless one to that leg and two massless ones,
/// through the sampling of [`RadiationMap::point`] with its measure. With
/// `ρ = M²/ŝ` the volumes are `(1−ρ)/8π` and `ŝ(1 − ρ² + 2ρ ln ρ)/256π³`.
///
/// Catches a wrong `ξ_max` and a wrong derivative of the sampling. Cannot see an
/// error that depends on `φ`.
#[test]
fn outgoing_sampling_fills_the_volume() {
    let rho: f64 = 0.25;
    let p = 0.5 * SQRT_S * (1.0 - rho);
    let momenta = with_beams(vec![
        Momentum::new(p, p, 0.0, 0.0),
        Momentum::new(SQRT_S - p, -p, 0.0, 0.0),
    ]);
    let map = RadiationMap::new(
        Born {
            momenta: &momenta,
            fractions: [0.1, 0.1],
        },
        2,
    );
    let n = 400;
    let mut volume = 0.0;
    for a in 0..n {
        for b in 0..n {
            let r = [
                (a as f64 + 0.5) / n as f64,
                (b as f64 + 0.5) / n as f64,
                0.3,
            ];
            let event = map.point(r, 0.0).event.expect("no cut on the event");
            volume += event.measure * 2.0 * event.real.s_hat * event.width * event.emission.xi;
        }
    }
    volume *= (1.0 - rho) / (8.0 * PI) / (n * n) as f64;
    let want = SQRT_S * SQRT_S * (1.0 - rho * rho + 2.0 * rho * rho.ln()) / (256.0 * PI.powi(3));
    assert_close(volume, want, 1e-4, "Φ₃");
}

/// The incoming map covers every real event above a bound on `τ` once, from
/// Borns on both sides of it:
/// `∫dx̄₁dx̄₂ Φ₂ ∫ dξ dy dφ ξ J = ∫_{τ_min}^1 dτ ln(1/τ) Φ₃(τS)`.
///
/// Catches a wrong `ξ_max(y)`, a wrong `ξ_min` or range of `y`, and Borns below
/// the bound left out. Cannot see an error in the momenta.
#[test]
fn incoming_sampling_fills_the_volume_above_a_cut() {
    let tau_min: f64 = 0.2;
    // Φ₂ = 1/8π and Φ₃ = ŝ/256π³ at S = 1.
    let want = {
        let primitive = |tau: f64| -0.5 * tau * tau * tau.ln() + 0.25 * tau * tau;
        (primitive(1.0) - primitive(tau_min)) / (256.0 * PI.powi(3))
    };
    let n = 24;
    let node = |k: usize| (k as f64 + 0.5) / n as f64;
    for j in 0..2 {
        let (mut total, mut from_below, mut without_collinear) = (0.0, 0.0, 0);
        for (a, b) in (0..n).flat_map(|a| (0..n).map(move |b| (a, b))) {
            let fractions = [node(a), node(b)];
            let tau = fractions[0] * fractions[1];
            let e = 0.5 * tau.sqrt();
            let momenta = [
                Momentum::new(e, 0.0, 0.0, e),
                Momentum::new(e, 0.0, 0.0, -e),
                Momentum::new(e, e, 0.0, 0.0),
                Momentum::new(e, -e, 0.0, 0.0),
            ];
            let map = RadiationMap::new(
                Born {
                    momenta: &momenta,
                    fractions,
                },
                j,
            );
            for (c, d) in (0..n).flat_map(|c| (0..n).map(move |d| (c, d))) {
                let point = map.point([node(c), node(d), 0.3], tau_min);
                let event = point.event.expect("every Born has events above the cut");
                let x = event.real.fractions;
                assert!(x[0] < 1.0 && x[1] < 1.0 && x[0] * x[1] > tau_min.min(tau));
                let weight =
                    event.measure * 2.0 * event.real.s_hat * event.width * event.emission.xi;
                total += weight;
                if tau < tau_min {
                    assert!(x[0] * x[1] > tau_min);
                    assert!(point.soft.is_none() && point.soft_collinear.is_none());
                    // The collinear counter-event keeps the other fraction, and
                    // exists where the raised one can lift τ over the bound.
                    let reachable = fractions[1 - j] > tau_min;
                    assert_eq!(point.collinear.is_some(), reachable);
                    without_collinear += usize::from(!reachable);
                    from_below += weight;
                } else {
                    assert!(point.soft.is_some() && point.collinear.is_some());
                }
            }
        }
        let scale = 1.0 / (8.0 * PI) / (n as f64).powi(4);
        assert_close(total * scale, want, 2e-3, "volume");
        assert!(from_below > 0.05 * total && without_collinear > 0);
    }
}

/// At `ξ_max` one momentum fraction is 1 and the other is not above it, for
/// every angle and both beams; at `y = 1` it is `1 − x̄_j`. Catches the two
/// beams exchanged in `ξ_max`.
#[test]
fn xi_max_is_where_a_fraction_reaches_one() {
    let momenta = with_beams(vec![
        Momentum::new(150.0, 150.0, 0.0, 0.0),
        Momentum::new(150.0, -150.0, 0.0, 0.0),
    ]);
    for fractions in FRACTIONS {
        for j in 0..2 {
            let map = RadiationMap::new(
                Born {
                    momenta: &momenta,
                    fractions,
                },
                j,
            );
            assert_close(map.xi_max(0.0), 1.0 - fractions[j], 1e-13, "ξ_max at y = 1");
            for step in 0..=40 {
                let one_minus_y = 0.05 * step as f64;
                let point = map.real(&Emission {
                    xi: map.xi_max(one_minus_y),
                    one_minus_y,
                    phi: 0.0,
                });
                let [x1, x2] = point.fractions;
                assert_close(x1.max(x2), 1.0, 1e-10, "largest fraction");
            }
        }
    }
}

/// The four kinematics of a point share the Born and the uniforms: catches a
/// counter-event given the event's `ξ` in place of its `ξ̂`, or its `ŝ` in the
/// flux.
#[test]
fn counter_events_share_the_draw() {
    let mut rng = ChaCha8Rng::seed_from_u64(25);
    for draw in 0..200 {
        let momenta = born_momenta(&mut rng);
        let fractions = FRACTIONS[draw % 3];
        for j in [0, 1, 3, 4] {
            let map = RadiationMap::new(
                Born {
                    momenta: &momenta,
                    fractions,
                },
                j,
            );
            let r = [rng.random(), rng.random(), rng.random()];
            let point = map.point(r, 0.0);
            let [event, soft, collinear, both] = [
                point.event,
                point.soft,
                point.collinear,
                point.soft_collinear,
            ]
            .map(|kinematics| kinematics.expect("no cut on the event"));
            let xi_hat = XI_HAT_MIN + (1.0 - XI_HAT_MIN) * r[0] * r[0];
            for (kinematics, soft, on_axis) in [
                (&event, false, false),
                (&soft, true, false),
                (&collinear, false, true),
                (&both, true, true),
            ] {
                let Emission {
                    xi, one_minus_y, ..
                } = kinematics.emission;
                assert_eq!(kinematics.xi_max, map.xi_max(one_minus_y));
                assert_eq!(kinematics.width, kinematics.xi_max);
                assert_eq!(one_minus_y == 0.0, on_axis);
                if soft {
                    assert_eq!(xi, 0.0);
                    assert_close(kinematics.real.s_hat, SQRT_S * SQRT_S, 1e-14, "s̄");
                } else {
                    assert_close(xi, xi_hat * kinematics.xi_max, 1e-14, "ξ̂");
                }
                assert_close(
                    kinematics.measure,
                    8.0 * r[0] * r[1] * 2.0 * PI * kinematics.real.jacobian
                        / (2.0 * kinematics.real.s_hat),
                    1e-14,
                    "measure",
                );
            }
        }
    }
}

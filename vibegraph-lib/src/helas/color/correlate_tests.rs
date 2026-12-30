use std::sync::Arc;

use num_complex::Complex64 as C64;
use num_rational::Ratio;

use super::*;
use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
use crate::helas::color::{colorize_process, ColorBasis};
use crate::ufo::sm::{sm_model, SMRestrict};

/// Subprocesses with two to five coloured legs: every direction a quark, an
/// antiquark and a gluon can take, and bases of chains, traces and products of
/// chains.
const PROCESSES: &[&str] = &[
    "e+ e- > u u~",
    "u u~ > e+ e-",
    "e+ e- > u u~ g",
    "u u~ > e+ e- g",
    "g u > e+ e- u",
    "g u~ > e+ e- u~",
    "u u~ > g g",
    "g g > u u~",
    "u g > u g",
    "g g > g g",
    "u u~ > d d~",
    "u d > u d",
    "u d~ > u d~",
    "u~ d~ > u~ d~",
    "u u~ > u u~",
    "e+ e- > u u~ g g",
    "u u~ > d d~ g",
];

struct Subprocess {
    basis: ColorBasis,
    keys: Vec<ImmutableString>,
    legs: Vec<LegColor>,
}

fn subprocess(process: &str) -> Subprocess {
    let model = sm_model(SMRestrict::Default);
    let card = parse_proc_card(&format!("generate {process}"), &ParsingOptions::default()).unwrap();
    let set = generate_from_proc_card(&card, Arc::as_ref(&model))
        .unwrap()
        .remove(0);
    let basis = colorize_process(&model, &set.diagrams).unwrap();
    let legs = set
        .particles_in
        .iter()
        .map(|p| (p, true))
        .chain(set.particles_out.iter().map(|p| (p, false)))
        .map(|(name, incoming)| LegColor {
            rep: rep_of(name),
            incoming,
        })
        .collect();
    let keys = basis.elements.iter().map(|e| e.structure.clone()).collect();
    Subprocess { basis, keys, legs }
}

fn rep_of(name: &str) -> ColorRep {
    match name {
        "u" | "d" => ColorRep::Triplet,
        "u~" | "d~" => ColorRep::AntiTriplet,
        "g" => ColorRep::Octet,
        "e+" | "e-" => ColorRep::Singlet,
        _ => panic!("no colour listed for {name}"),
    }
}

fn r(n: i64, d: i64) -> Ratio<i64> {
    Ratio::new(n, d)
}

fn chain(adj: &[Idx], i: Idx, j: Idx) -> (TensorKind, Vec<Idx>) {
    let mut idx = adj.to_vec();
    idx.extend([i, j]);
    (TensorKind::T, idx)
}

fn leg(rep: ColorRep, incoming: bool) -> LegColor {
    LegColor { rep, incoming }
}

/// The charge of each kind of leg on `(t^{a3})_{12}`, written out by hand: `+` at the
/// `3` end with the new gluon outermost, `−` at the `3̄` end, and the commutator
/// `t^{a3} t^c − t^c t^{a3}` on the gluon.
///
/// Catches a wrong relative sign between any two kinds of leg, a wrong ordering of
/// the new gluon in the chain and a wrong sign of `f`, each on its own; the matrix
/// tests see them only through products of two charges.
#[test]
fn charges_on_a_quark_line_with_one_gluon() {
    let legs = [
        leg(ColorRep::Triplet, false),
        leg(ColorRep::AntiTriplet, false),
        leg(ColorRep::Octet, false),
    ];
    let key = vec![chain(&[3], 1, 2)];
    let after = vec![chain(&[4, 3], 1, 2)];
    let before = vec![chain(&[3, 4], 1, 2)];
    let sorted = |leg| {
        let mut terms = apply_charge(&key, 0, leg, &legs).unwrap();
        terms.sort();
        terms
    };
    assert_eq!(sorted(0), vec![(after.clone(), r(1, 1))]);
    assert_eq!(sorted(1), vec![(before.clone(), r(-1, 1))]);
    assert_eq!(sorted(2), vec![(before, r(1, 1)), (after, r(-1, 1))]);
}

/// An incoming quark stands where an outgoing antiquark does and has its charge.
///
/// Catches a crossing applied to neither or to both of the index position and the
/// sign: with the particle's own representation used for an incoming leg the
/// generator meets no matching index, which is an error and not a number.
#[test]
fn an_incoming_leg_has_the_charge_of_the_crossed_outgoing_one() {
    let key = vec![chain(&[3], 2, 1)];
    let gluon = leg(ColorRep::Octet, false);
    let crossed = [
        leg(ColorRep::Triplet, true),
        leg(ColorRep::AntiTriplet, true),
        gluon,
    ];
    let outgoing = [
        leg(ColorRep::AntiTriplet, false),
        leg(ColorRep::Triplet, false),
        gluon,
    ];
    for i in 0..3 {
        assert_eq!(
            apply_charge(&key, 0, i, &crossed).unwrap(),
            apply_charge(&key, 0, i, &outgoing).unwrap()
        );
    }
    let uncrossed = [
        leg(ColorRep::Triplet, false),
        leg(ColorRep::AntiTriplet, false),
        gluon,
    ];
    for i in 0..2 {
        assert_eq!(
            apply_charge(&key, 0, i, &uncrossed),
            Err(ColorCorrelationError::MisplacedIndex {
                flow: 0,
                leg: i,
                rep: uncrossed[i].rep
            })
        );
    }
}

/// `Σ_k T_k|f⟩ = 0` flow by flow, as an identity between colour strings and before
/// any squaring.
///
/// Catches any wrong relative sign or weight between two charges acting on one
/// flow. Blind to a common factor on every charge, which
/// [`the_charge_squared_is_the_casimir`] fixes up to a sign that no `T_i·T_k` sees.
#[test]
fn the_charges_of_every_flow_sum_to_zero() {
    for process in PROCESSES {
        let s = subprocess(process);
        for (f, key) in s.keys.iter().enumerate() {
            let mut sum: HashMap<ImmutableString, Ratio<i64>> = HashMap::new();
            for (i, color) in s.legs.iter().enumerate() {
                if color.rep == ColorRep::Singlet {
                    continue;
                }
                for (k, q) in apply_charge(key, f, i, &s.legs).unwrap() {
                    *sum.entry(k).or_insert_with(Ratio::zero) += q;
                }
            }
            assert!(!sum.is_empty(), "{process}: no charge acted on flow {f}");
            assert!(
                sum.values().all(Ratio::is_zero),
                "{process} flow {f}: {sum:?}"
            );
        }
    }
}

/// `⟨f|T_i·T_i|f'⟩ = C_i CF_ff'`, exactly.
///
/// Catches a wrong normalisation of a charge, which colour conservation passes when
/// every charge shares it, and a colour-factor matrix that is not the one the
/// overlaps use.
#[test]
fn the_charge_squared_is_the_casimir() {
    for process in PROCESSES {
        let s = subprocess(process);
        let pairs = ColoredLegPairs::of(&s.legs).unwrap();
        for &i in pairs.legs() {
            let mut overlaps = Overlaps::default();
            let charged: Vec<Vec<_>> = s
                .keys
                .iter()
                .enumerate()
                .map(|(f, key)| {
                    apply_charge(key, f, i, &s.legs)
                        .unwrap()
                        .into_iter()
                        .map(|(k, q)| (overlaps.intern(k), q))
                        .collect()
                })
                .collect();
            for f in 0..s.keys.len() {
                for g in 0..s.keys.len() {
                    assert_eq!(
                        overlaps.of(&charged[f], &charged[g]),
                        pairs.casimir(i).unwrap() * s.basis.cf(f, g),
                        "{process}: leg {i}, flows ({f}, {g})"
                    );
                }
            }
        }
    }
}

/// `Σ_{k≠i} ⟨f|T_i·T_k|f'⟩ = −C_i CF_ff'` exactly for every coloured leg, and the
/// matrices are symmetric in the flows.
///
/// Catches a pair stored at another pair's index and any error the row sums see.
/// Blind to one that preserves every row sum: with four coloured legs the six pairs
/// obey four relations, so two combinations are free (exchanging two disjoint pairs
/// of pairs is an example). [`matrices_match_explicit_generators`] covers those.
#[test]
fn matrices_conserve_colour_exactly() {
    for process in PROCESSES {
        let s = subprocess(process);
        let c = ColorCorrelations::build(&s.keys, &s.legs).unwrap();
        let n = c.n_flows();
        assert_eq!(n, s.basis.ncolor());
        for &i in c.pairs().legs() {
            for f in 0..n {
                for g in 0..n {
                    let row: Ratio<i64> = c
                        .pairs()
                        .legs()
                        .iter()
                        .filter_map(|&k| c.pairs().index(i, k))
                        .map(|p| c.matrix(p)[f * n + g])
                        .sum();
                    assert_eq!(
                        row,
                        -c.pairs().casimir(i).unwrap() * s.basis.cf(f, g),
                        "{process}: leg {i}, flows ({f}, {g})"
                    );
                }
            }
        }
        for p in 0..c.pairs().len() {
            for f in 0..n {
                for g in 0..n {
                    assert_eq!(c.matrix(p)[f * n + g], c.matrix(p)[g * n + f]);
                }
            }
        }
    }
}

/// The Gell-Mann matrices over two, `t[a][row][col]`.
fn generators() -> [[[C64; 3]; 3]; 8] {
    let zero = C64::new(0.0, 0.0);
    let mut t = [[[zero; 3]; 3]; 8];
    let h = C64::new(0.5, 0.0);
    let ih = C64::new(0.0, 0.5);
    for (a, (i, j)) in [(0, (0, 1)), (3, (0, 2)), (5, (1, 2))] {
        t[a][i][j] = h;
        t[a][j][i] = h;
        t[a + 1][i][j] = -ih;
        t[a + 1][j][i] = ih;
    }
    t[2][0][0] = h;
    t[2][1][1] = -h;
    let s = C64::new(1.0 / (2.0 * 3f64.sqrt()), 0.0);
    t[7][0][0] = s;
    t[7][1][1] = s;
    t[7][2][2] = -2.0 * s;
    t
}

type Matrix3 = [[C64; 3]; 3];

fn matmul(a: &Matrix3, b: &Matrix3) -> Matrix3 {
    std::array::from_fn(|i| std::array::from_fn(|j| (0..3).map(|k| a[i][k] * b[k][j]).sum()))
}

fn trace(a: &Matrix3) -> C64 {
    a[0][0] + a[1][1] + a[2][2]
}

/// `f_abc` from the commutators of the explicit generators.
fn structure_constants(t: &[Matrix3; 8]) -> Vec<f64> {
    let mut f = vec![0.0; 512];
    for a in 0..8 {
        for b in 0..8 {
            let ab = matmul(&t[a], &t[b]);
            let ba = matmul(&t[b], &t[a]);
            let comm: Matrix3 =
                std::array::from_fn(|i| std::array::from_fn(|j| ab[i][j] - ba[i][j]));
            for c in 0..8 {
                // Tr([t^a, t^b] t^c) = (i/2) f_abc
                f[64 * a + 8 * b + c] = 2.0 * trace(&matmul(&comm, &t[c])).im;
            }
        }
    }
    f
}

/// `⟨f|T_i·T_k|f'⟩` against explicit SU(3) matrices: every flow becomes an array over
/// the colours of the external legs, and the charge matrices are the paper's own,
/// chosen by particle and direction (`t`, `−tᵀ`, `i f`, exchanged for an incoming
/// quark and antiquark).
///
/// Shares nothing with the symbolic algebra but the reading of a basis key, so it
/// catches what colour conservation cannot: an error that preserves every row sum.
/// Blind to the evaluator's JAMPs being indexed by other flows than these keys, which
/// the kinematic closed forms in `tests/color_correlations.rs` see.
#[test]
fn matrices_match_explicit_generators() {
    let t = generators();
    let f = structure_constants(&t);
    let i_unit = C64::new(0.0, 1.0);
    // `(T^c)_{ba}` of a leg.
    let charge = |color: LegColor, c: usize, b: usize, a: usize| match (color.rep, color.incoming) {
        (ColorRep::Triplet, false) | (ColorRep::AntiTriplet, true) => t[c][b][a],
        (ColorRep::AntiTriplet, false) | (ColorRep::Triplet, true) => -t[c][a][b],
        (ColorRep::Octet, _) => i_unit * f[64 * b + 8 * c + a],
        _ => unreachable!(),
    };

    for process in PROCESSES {
        let s = subprocess(process);
        let correlations = ColorCorrelations::build(&s.keys, &s.legs).unwrap();
        let pairs = correlations.pairs();
        let dims: Vec<usize> = s
            .legs
            .iter()
            .map(|l| match l.rep {
                ColorRep::Singlet => 1,
                ColorRep::Octet => 8,
                _ => 3,
            })
            .collect();
        let size: usize = dims.iter().product();
        let stride = |leg: usize| -> usize { dims[leg + 1..].iter().product() };
        let color_of = |at: usize, leg: usize| at / stride(leg) % dims[leg];

        let arrays: Vec<Vec<C64>> = s
            .keys
            .iter()
            .map(|key| {
                (0..size)
                    .map(|at| {
                        let color = |idx: Idx| color_of(at, idx as usize - 1);
                        key.iter()
                            .map(|(kind, idx)| {
                                let (adj, ends) = match kind {
                                    TensorKind::T => idx.split_at(idx.len() - 2),
                                    TensorKind::Tr => (&idx[..], &[][..]),
                                    other => panic!("{other:?} in an SM basis key"),
                                };
                                let mut m: Matrix3 = std::array::from_fn(|i| {
                                    std::array::from_fn(|j| {
                                        C64::new(if i == j { 1.0 } else { 0.0 }, 0.0)
                                    })
                                });
                                for &a in adj {
                                    m = matmul(&m, &t[color(a)]);
                                }
                                match ends {
                                    [i, j] => m[color(*i)][color(*j)],
                                    _ => trace(&m),
                                }
                            })
                            .product()
                    })
                    .collect()
            })
            .collect();

        let act = |v: &[C64], leg: usize, c: usize| -> Vec<C64> {
            let step = stride(leg);
            (0..size)
                .map(|at| {
                    let b = color_of(at, leg);
                    (0..dims[leg])
                        .map(|a| {
                            let w = charge(s.legs[leg], c, b, a);
                            if w == C64::new(0.0, 0.0) {
                                w
                            } else {
                                w * v[at + a * step - b * step]
                            }
                        })
                        .sum()
                })
                .collect()
        };

        let n = correlations.n_flows();
        for (p, (i, k)) in pairs.iter().enumerate() {
            for g in 0..n {
                let mut acted = vec![C64::new(0.0, 0.0); size];
                for c in 0..8 {
                    for (acc, x) in acted.iter_mut().zip(act(&act(&arrays[g], k, c), i, c)) {
                        *acc += x;
                    }
                }
                for f in 0..n {
                    let want: C64 = arrays[f]
                        .iter()
                        .zip(&acted)
                        .map(|(x, y)| x.conj() * y)
                        .sum();
                    let got = correlations.matrix(p)[f * n + g];
                    let got = *got.numer() as f64 / *got.denom() as f64;
                    assert!(
                        (want - got).norm() < 1e-10,
                        "{process}: legs ({i}, {k}), flows ({f}, {g}): {got} against {want}"
                    );
                }
            }
        }
    }
}

/// Pairs are numbered lexicographically over the coloured legs, `index` inverts the
/// iteration in either order of its arguments, and a leg with itself or a
/// colourless leg has no pair.
#[test]
fn pair_numbering() {
    let g = leg(ColorRep::Octet, false);
    let l = leg(ColorRep::Singlet, false);
    let pairs = ColoredLegPairs::of(&[g, l, g, g, l, g]).unwrap();
    let listed: Vec<_> = pairs.iter().collect();
    assert_eq!(
        listed,
        [(0, 2), (0, 3), (0, 5), (2, 3), (2, 5), (3, 5)],
        "pairs in order"
    );
    assert_eq!(pairs.len(), listed.len());
    for (p, &(i, k)) in listed.iter().enumerate() {
        assert_eq!(pairs.index(i, k), Some(p));
        assert_eq!(pairs.index(k, i), Some(p));
    }
    assert_eq!(pairs.index(2, 2), None);
    assert_eq!(pairs.index(0, 1), None);
    assert_eq!(pairs.casimir(1), None);
    assert!(ColoredLegPairs::of(&[l, l]).unwrap().is_empty());
}

/// Colour the charges do not cover is refused by name, not given a value.
#[test]
fn sextet_legs_and_baryonic_flows_are_refused() {
    let q = leg(ColorRep::Triplet, false);
    let sextet = leg(ColorRep::Sextet, false);
    assert_eq!(
        ColorCorrelations::build(&[vec![chain(&[], 1, 2)]], &[q, sextet]).unwrap_err(),
        ColorCorrelationError::UnsupportedLeg {
            leg: 1,
            rep: ColorRep::Sextet
        }
    );
    let baryon = vec![(TensorKind::Epsilon, vec![1, 2, 3])];
    assert_eq!(
        ColorCorrelations::build(&[baryon], &[q, q, q]).unwrap_err(),
        ColorCorrelationError::UnsupportedStructure {
            flow: 0,
            kind: TensorKind::Epsilon
        }
    );
}

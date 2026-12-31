use std::fmt::Write as _;

use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

use super::cluster::{Clustering, FxfxError, Species, Topologies};
use super::scales::{with_soft_parton, FxfxScales, Kinematics, Matching};
use super::sudakov::ColouredLine;
use crate::coupling::cluster::configs::derive_channels;
use crate::coupling::cluster::graph::{ChannelSet, ConfigForest, ForestLine};
use crate::coupling::cluster::kt::TIE_BREAK;
use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
use crate::phasespace::rambo::rambo_massive;
use crate::ufo::particles::ParticleId;
use crate::ufo::sm::{sm_model, SMRestrict};
use crate::ufo::EvaluatedModel;

type P4 = [f64; 4];

const MZ: f64 = 91.188;

fn evaluated() -> EvaluatedModel {
    EvaluatedModel::from_model(sm_model(SMRestrict::Default))
}

fn species() -> Species {
    Species::new(&evaluated(), 4)
}

fn channels(process: &str) -> ChannelSet {
    let evaluated = evaluated();
    let model = evaluated.model();
    let card = parse_proc_card(&format!("generate {process}"), &ParsingOptions::default())
        .expect("proc card parses");
    let sets = generate_from_proc_card(&card, model).expect("enumerate");
    let set = sets
        .iter()
        .find(|s| !s.diagrams.is_empty())
        .expect("a non-empty subprocess");
    let externals: Vec<ParticleId> = set
        .particles_in
        .iter()
        .chain(set.particles_out.iter())
        .map(|name| model.particle_id(name).expect("external in model"))
        .collect();
    derive_channels(&set.diagrams, &externals, 2, model, &evaluated)
        .expect("channel forests")
        .set
}

fn topologies(process: &str) -> Topologies {
    Topologies::new(&channels(process), species(), 15.0).expect("topologies")
}

fn dot(a: &P4, b: &P4) -> f64 {
    a[0] * b[0] - a[1] * b[1] - a[2] * b[2] - a[3] * b[3]
}

fn add(a: &P4, b: &P4) -> P4 {
    std::array::from_fn(|i| a[i] + b[i])
}

fn sub(a: &P4, b: &P4) -> P4 {
    std::array::from_fn(|i| a[i] - b[i])
}

fn kt(p: &P4) -> f64 {
    p[1].hypot(p[2])
}

fn close(a: f64, b: f64, tolerance: f64) -> bool {
    (a - b).abs() <= tolerance * a.abs().max(b.abs())
}

/// An event `beams → V(→ ℓ⁺ℓ⁻) + partons` in the partonic centre-of-mass frame: flat in the
/// phase space of `V` and the partons, `V` of mass `m_ll` decaying isotropically.
fn drell_yan_event(sqrt_s: f64, m_ll: f64, partons: usize, rng: &mut impl Rng) -> Vec<P4> {
    let mut p = vec![
        [sqrt_s / 2.0, 0.0, 0.0, sqrt_s / 2.0],
        [sqrt_s / 2.0, 0.0, 0.0, -sqrt_s / 2.0],
    ];
    let out: Vec<P4> = if partons == 0 {
        vec![[sqrt_s, 0.0, 0.0, 0.0]]
    } else {
        let mut masses = vec![0.0; partons + 1];
        masses[0] = m_ll;
        rambo_massive(sqrt_s, &masses, rng)
            .iter()
            .map(|q| [q.e(), q.px(), q.py(), q.pz()])
            .collect()
    };
    let v = out[0];
    let (cos, phi) = (
        rng.random_range(-1.0..1.0f64),
        rng.random_range(0.0..std::f64::consts::TAU),
    );
    let sin = (1.0 - cos * cos).sqrt();
    let mass = dot(&v, &v).sqrt();
    let half = mass / 2.0;
    let l = [
        half,
        half * sin * phi.cos(),
        half * sin * phi.sin(),
        half * cos,
    ];
    let vl = v[1] * l[1] + v[2] * l[2] + v[3] * l[3];
    let along = vl / (mass * (mass + v[0])) + half / mass;
    let l1 = [
        (v[0] * half + vl) / mass,
        l[1] + along * v[1],
        l[2] + along * v[2],
        l[3] + along * v[3],
    ];
    p.push(l1);
    p.push(sub(&v, &l1));
    p.extend_from_slice(&out[1..]);
    p
}

fn random_drell_yan(partons: usize, rng: &mut impl Rng) -> Vec<P4> {
    let m_ll = rng.random_range(60.0..120.0);
    let sqrt_s = if partons == 0 {
        m_ll
    } else {
        m_ll * rng.random_range(1.05..8.0f64)
    };
    drell_yan_event(sqrt_s, m_ll, partons, rng)
}

fn read(topologies: &Topologies, p: &[P4], kinematics: Kinematics) -> (Clustering, FxfxScales) {
    let clustering = topologies.cluster(p, None).expect("clusters");
    let scales = FxfxScales::new(topologies, &clustering, kinematics).expect("scales");
    (clustering, scales)
}

/// The beam a lone parton is taken back into, by the topologies of the process:
/// a quark only into the gluon beam, a gluon into the beam it follows.
/// Returns the beam and the parton's transverse momentum with the preference
/// factor for a parton that goes against that beam.
fn emitting_beam(process_beams: [i64; 2], parton: i64, p: &P4) -> (usize, f64) {
    let follows = usize::from(p[3] < 0.0);
    let beam = if parton == 21 {
        follows
    } else {
        usize::from(process_beams[1] == 21)
    };
    let scale = kt(p) * if beam == follows { 1.0 } else { TIE_BREAK };
    (beam, scale)
}

/// Without a parton there is one merge, the pair, and every scale is its mass.
/// Catches a wrong core vertex (`√ŝ` from the two beams, `m_T` of the pair) only
/// through their number, since all of them are equal here.
#[test]
fn drell_yan_without_partons_has_the_pair_mass_for_every_scale() {
    let mut rng = ChaCha8Rng::seed_from_u64(1);
    let t = topologies("u u~ > e+ e-");
    for _ in 0..200 {
        let p = random_drell_yan(0, &mut rng);
        let m_ll = p[0][0] * 2.0;
        let (c, s) = read(&t, &p, Kinematics::S);
        assert_eq!(c.merges.len(), 1);
        assert_eq!(c.merges[0].legs, 0b1100);
        assert_eq!(s.matching, [Matching::Colourless; 2]);
        assert!(s.nodes.is_empty() && s.sudakov.is_empty());
        for scale in [
            s.renormalisation_scale(0),
            s.factorisation_scale(),
            s.lowest(),
            c.core.scale,
        ] {
            assert!(close(scale, m_ll, 1e-12), "{scale} {m_ll}");
        }
    }
}

/// One parton against its closed forms, in S and in H kinematics, for the
/// parton taken back into a beam and for the quark the pair is merged onto.
///
/// Catches the wrong branch (the pair goes onto the quark when both its mass and
/// `½√(p_q·(p_q + p_V))` are below the quark's `p_T`), the wrong beam, a hard scale other than
/// `√(m² − t)`, the `H` start vertex not being skipped, and the two quark lines
/// or their interval being wrong. Cannot see a gluon line, a second emission or
/// any quantity after a change of frame other than the pair's `m_T`.
#[test]
fn drell_yan_with_one_parton_has_the_closed_form_scales() {
    let mut rng = ChaCha8Rng::seed_from_u64(2);
    let mut unmatched = 0;
    for (process, beams, parton) in [
        ("u u~ > e+ e- g", [2, -2], 21),
        ("u g > e+ e- u", [2, 21], 2),
        ("g u > e+ e- u", [21, 2], 2),
        ("g d~ > e+ e- d~", [21, -1], -1),
    ] {
        let t = topologies(process);
        for _ in 0..500 {
            let p = random_drell_yan(1, &mut rng);
            let v = add(&p[2], &p[3]);
            let m2 = dot(&v, &v);
            let root_s = 2.0 * p[0][0];
            let (beam, mu1) = emitting_beam(beams, parton, &p[4]);
            let (c, s) = read(&t, &p, Kinematics::S);
            let (_, h) = read(&t, &p, Kinematics::H);
            let pair_first = m2.sqrt() < mu1;
            let at = usize::from(pair_first);
            assert_eq!(c.merges[1 - at].legs, 0b01100);
            let onto_quark = dot(&p[4], &add(&p[4], &v)).sqrt() / 2.0;
            if parton != 21 && pair_first && onto_quark < mu1 {
                unmatched += 1;
                for s in [&s, &h] {
                    assert_eq!(s.matching[2], Matching::Unmatched);
                    assert!(s.nodes.is_empty() && s.sudakov.is_empty());
                    assert!(s.start.is_none() && s.skipped.is_none());
                    assert!(close(s.central, root_s, 1e-10));
                    assert!(close(s.renormalisation_scale(1), root_s, 1e-10));
                    assert!(close(s.factorisation_scale(), root_s, 1e-10));
                }
                continue;
            }
            assert_eq!(s.matching[2], Matching::Matched);
            assert_eq!(c.merges[at].legs, 1 << 4 | 1 << beam);
            let hard = (m2 + 2.0 * dot(&p[beam], &p[4])).sqrt();
            assert!(close(c.core.scale, hard, 1e-9));

            assert_eq!((s.start, s.skipped), (Some(at), None));
            assert_eq!(s.nodes.len(), 1);
            assert!(close(s.nodes[0], mu1, 1e-10));
            assert!(close(s.renormalisation_scale(1), mu1.max(2.0), 1e-10));
            assert!(close(s.factorisation_scale(), mu1.max(2.0), 1e-10));
            assert!(close(s.central, hard.max(mu1), 1e-9));
            assert!(close(s.lowest(), mu1.min(hard.max(mu1)), 1e-10));
            assert_eq!(s.sudakov.len(), if hard > mu1 { 2 } else { 0 });
            for i in &s.sudakov {
                assert_eq!(i.line, ColouredLine::Quark);
                assert_eq!((i.lowest, i.lower), (s.nodes[0], s.nodes[0]));
                assert!(close(i.upper, hard, 1e-9));
            }

            assert_eq!((h.start, h.skipped), (None, Some(at)));
            assert!(h.nodes.is_empty() && h.sudakov.is_empty());
            for scale in [
                h.renormalisation_scale(0),
                h.factorisation_scale(),
                h.lowest(),
            ] {
                assert!(close(scale, hard.max(mu1), 1e-9));
            }
        }
    }
    assert!(unmatched > 100, "{unmatched}");
}

/// The transverse momentum of `k` against the axis of `a` and `b` in their rest
/// frame, from Gram determinants: no boost and no rotation.
fn kt_against(a: &P4, b: &P4, k: &P4) -> f64 {
    let (aa, bb, ab) = (dot(a, a), dot(b, b), dot(a, b));
    let (ak, bk, kk) = (dot(a, k), dot(b, k), dot(k, k));
    let g2 = aa * bb - ab * ab;
    let g3 = aa * (bb * kk - bk * bk) - ab * (ab * kk - bk * ak) + ak * (ab * bk - bb * ak);
    (-g3 / g2).max(0.0).sqrt()
}

/// Two gluons in S kinematics, each taken back into a beam: `μ_1` the first
/// one's transverse momentum, `μ_2` the larger of it and the second one's
/// against the new beam axis, then the hard scale from the virtual quarks.
///
/// Catches a wrong or missing change of frame after a merge with a beam, `μ_2`
/// not being a running maximum, and the lines of an interval: the gluon runs
/// from `μ_1` to `μ_2` with the quarks and is gone above. The second gluon's
/// transverse momentum comes from Gram determinants, which share nothing with
/// the boost.
#[test]
fn two_gluons_off_the_beams_give_running_maxima_and_a_gluon_line() {
    let mut rng = ChaCha8Rng::seed_from_u64(3);
    let t = topologies("u u~ > e+ e- g g");
    let (mut seen, mut disordered) = (0, 0);
    for _ in 0..2000 {
        let p = random_drell_yan(2, &mut rng);
        let (c, s) = read(&t, &p, Kinematics::S);
        assert_eq!(s.matching[2..], [Matching::Matched; 2]);
        let gluons: Vec<_> = c.merges.iter().filter(|m| m.legs & 0b110000 != 0).collect();
        if gluons.len() != 2
            || gluons[0].legs.count_ones() != 2
            || !gluons.iter().all(|m| m.takes_beam())
        {
            continue;
        }
        // The pair may also be taken into a beam before the last gluon.
        if gluons.iter().any(|m| m.legs & 0b1100 != 0) {
            continue;
        }
        seen += 1;
        let mut beams = [p[0], p[1]];
        let mut expected = Vec::new();
        let mut taken = 0u32;
        for merge in &gluons {
            let k = (merge.legs & 0b110000 & !taken).trailing_zeros() as usize;
            taken |= 1 << k;
            let beam = usize::from(merge.legs & 0b10 != 0);
            expected.push(kt_against(&beams[0], &beams[1], &p[k]));
            beams[beam] = sub(&beams[beam], &p[k]);
        }
        let (d2, d1) = (expected[0], expected[0].max(expected[1]));
        disordered += usize::from(expected[1] < expected[0]);
        assert_eq!(s.nodes.len(), 2);
        assert!(close(s.nodes[0], d2, 2e-6), "{} {d2}", s.nodes[0]);
        assert!(close(s.nodes[1], d1, 2e-6), "{} {d1}", s.nodes[1]);
        assert!(close(
            s.renormalisation_scale(2),
            (d1 * d2).sqrt().max(2.0),
            2e-6
        ));
        assert!(close(s.factorisation_scale(), d2.max(2.0), 2e-6));
        let hard = (2.0 * dot(&beams[0], &beams[1]).abs()).sqrt();
        assert!(close(c.core.scale, hard, 1e-7));
        let kinds: Vec<_> = s
            .sudakov
            .iter()
            .map(|i| (i.line, i.lower, i.upper))
            .collect();
        let mut want = Vec::new();
        if s.nodes[1] > s.nodes[0] {
            for kind in [
                ColouredLine::Gluon,
                ColouredLine::Quark,
                ColouredLine::Quark,
            ] {
                want.push((kind, s.nodes[0], s.nodes[1]));
            }
        }
        if c.core.scale > s.nodes[1] {
            want.extend([(ColouredLine::Quark, s.nodes[1], c.core.scale); 2]);
        }
        assert_eq!(kinds.len(), want.len());
        for w in want {
            assert!(kinds.contains(&w), "{w:?} not in {kinds:?}");
        }
    }
    assert!(seen > 500 && disordered > 5, "{seen} {disordered}");
}

/// A gluon of energy `λ` added to a Born event leaves H scales that tend to the
/// Born's S scales: the splitting H kinematics skip is the unresolved one.
///
/// Catches a start vertex counted or skipped once too often, and a boost that
/// spoils a soft emission. It says nothing about hard emissions, and it leaves
/// out the Born events whose last two partons tie: a gluon however soft gives
/// one of them a mass and so decides the tie.
#[test]
fn a_soft_gluon_takes_h_scales_to_s_scales() {
    let mut rng = ChaCha8Rng::seed_from_u64(4);
    for (born, real) in [
        ("u u~ > e+ e- g", "u u~ > e+ e- g g"),
        ("u g > e+ e- u", "u g > e+ e- u g"),
        ("u u~ > e+ e- g g", "u u~ > e+ e- g g g"),
    ] {
        let (tb, tr) = (topologies(born), topologies(real));
        let mut compared = 0;
        for _ in 0..200 {
            let p = random_drell_yan(tb.external_pdg().len() - 4, &mut rng);
            let (c, s) = read(&tb, &p, Kinematics::S);
            if c.tied() {
                continue;
            }
            let mut with_gluon = p.clone();
            let soft = 10f64.powi(-rng.random_range(5..10));
            with_gluon.push([soft, 0.6 * soft, 0.0, 0.8 * soft]);
            let (_, h) = read(&tr, &with_gluon, Kinematics::H);
            assert_eq!(h.matching.last(), Some(&Matching::Matched));
            assert_eq!(h.matching[..s.matching.len()], s.matching);
            assert_eq!(h.nodes.len(), s.nodes.len(), "{real}");
            assert_eq!(h.sudakov.len(), s.sudakov.len());
            let numbers = |s: &FxfxScales| {
                let mut all = vec![s.central, s.factorisation];
                all.extend(&s.nodes);
                all.extend(s.sudakov.iter().flat_map(|i| [i.lower, i.upper]));
                all
            };
            for (a, b) in numbers(&h).iter().zip(&numbers(&s)) {
                assert!(close(*a, *b, 1e-4), "{real}: {a} {b}");
            }
            compared += 1;
        }
        assert!(compared > 150, "{real}: {compared}");
    }
}

fn same_up_to(a: &FxfxScales, b: &FxfxScales, tolerance: f64) {
    assert_eq!(a.nodes.len(), b.nodes.len());
    assert_eq!(a.sudakov.len(), b.sudakov.len());
    assert!(close(a.central, b.central, tolerance));
    assert!(close(a.factorisation, b.factorisation, tolerance));
    for (x, y) in a.nodes.iter().zip(&b.nodes) {
        assert!(close(*x, *y, tolerance), "{x} {y}");
    }
    for (x, y) in a.sudakov.iter().zip(&b.sudakov) {
        assert_eq!(x.line, y.line);
        assert!(close(x.lower, y.lower, tolerance));
        assert!(close(x.upper, y.upper, tolerance));
    }
}

/// Exchanging two identical outgoing partons changes no scale and exchanges
/// their matching. Catches a measure or a table entry that reads a leg's number.
#[test]
fn identical_partons_can_be_exchanged() {
    let mut rng = ChaCha8Rng::seed_from_u64(5);
    for (process, pairs) in [
        ("u u~ > e+ e- g g g", vec![(4, 5), (5, 6), (4, 6)]),
        ("u u > e+ e- u u", vec![(4, 5)]),
        ("u g > e+ e- u g g", vec![(5, 6)]),
    ] {
        let t = topologies(process);
        for _ in 0..200 {
            let p = random_drell_yan(t.external_pdg().len() - 4, &mut rng);
            for kinematics in [Kinematics::S, Kinematics::H] {
                let (_, s) = read(&t, &p, kinematics);
                for &(i, j) in &pairs {
                    let mut q = p.clone();
                    q.swap(i, j);
                    let (_, mut r) = read(&t, &q, kinematics);
                    r.matching.swap(i - 2, j - 2);
                    assert_eq!(r.matching, s.matching);
                    same_up_to(&s, &r, 1e-9);
                }
            }
        }
    }
}

/// A boost along the beams that turns no line around changes nothing. Catches a
/// measure that is not invariant along the beams. Boosts that turn one around
/// are skipped: they change which beam it prefers.
#[test]
fn a_longitudinal_boost_that_turns_no_line_around_changes_nothing() {
    let mut rng = ChaCha8Rng::seed_from_u64(6);
    let mut compared = 0;
    for process in ["u g > e+ e- u", "u u~ > e+ e- g g", "u g > e+ e- u g g"] {
        let t = topologies(process);
        for _ in 0..400 {
            let p = random_drell_yan(t.external_pdg().len() - 4, &mut rng);
            let q = boosted(&p, rng.random_range(-0.3..0.3f64));
            let along = |p: &[P4], set: u32| -> f64 {
                let inside = (2..p.len()).filter(|i| set & (1 << i) != 0);
                inside.map(|i| p[i][3]).sum()
            };
            let turned = |set: u32| along(&p, set) * along(&q, set) < 0.0;
            if (4..1u32 << p.len()).step_by(4).any(turned) {
                continue;
            }
            compared += 1;
            for kinematics in [Kinematics::S, Kinematics::H] {
                let ((c, s), (d, r)) = (read(&t, &p, kinematics), read(&t, &q, kinematics));
                let legs = |c: &Clustering| c.merges.iter().map(|m| m.legs).collect::<Vec<_>>();
                assert_eq!(legs(&c), legs(&d));
                assert_eq!(s.matching, r.matching);
                same_up_to(&s, &r, 1e-8);
            }
        }
    }
    assert!(compared > 100, "{compared}");
}

fn boosted(p: &[P4], y: f64) -> Vec<P4> {
    p.iter()
        .map(|p| {
            [
                y.cosh() * p[0] + y.sinh() * p[3],
                p[1],
                p[2],
                y.cosh() * p[3] + y.sinh() * p[0],
            ]
        })
        .collect()
}

/// A gluon between two quarks goes to the beam it follows in the frame given.
/// Catches a walk that chooses a frame of its own, which for H kinematics would
/// not be MadGraph's.
#[test]
fn the_frame_given_decides_the_beam_of_a_gluon() {
    let mut rng = ChaCha8Rng::seed_from_u64(10);
    let t = topologies("u u~ > e+ e- g");
    for _ in 0..200 {
        let p = random_drell_yan(1, &mut rng);
        let rapidity = (p[4][3] / p[4][0]).atanh();
        for (y, beam) in [(0.1, 0b01), (-0.1, 0b10)] {
            let c = t.cluster(&boosted(&p, y - rapidity), None).unwrap();
            assert!(c.merges.iter().any(|m| m.legs == 0b10000 | beam));
        }
    }
}

/// How often more than one topology is left, and that the choice among them
/// moves neither a scale nor a flag for a lepton pair with up to three partons:
/// they differ in the photon or `Z` that makes the pair. Catches a process where
/// taking the first topology would be a physical choice.
#[test]
fn the_choice_of_topology_changes_no_drell_yan_scale() {
    let mut rng = ChaCha8Rng::seed_from_u64(7);
    let mut chosen = 0;
    let mut by_channel = [0, 0];
    for process in [
        "u u~ > e+ e-",
        "u g > e+ e- u",
        "u u~ > e+ e- g g",
        "u u~ > e+ e- d d~",
        "u u > e+ e- u u",
        "u g > e+ e- u g g",
        "u g > e+ e- u u u~",
    ] {
        let t = topologies(process);
        for _ in 0..200 {
            let m_ll = rng.random_range(20.0..300.0);
            let partons = t.external_pdg().len() - 4;
            let root_s = m_ll * rng.random_range(1.05..8.0);
            let root_s = if partons == 0 { m_ll } else { root_s };
            let p = drell_yan_event(root_s, m_ll, partons, &mut rng);
            for kinematics in [Kinematics::S, Kinematics::H] {
                let (c, s) = read(&t, &p, kinematics);
                for channel in 0..t.len() {
                    let d = t.cluster(&p, Some(channel)).expect("clusters");
                    let r = FxfxScales::new(&t, &d, kinematics).expect("scales");
                    let moved = |a: f64, b: f64| !close(a, b, 1e-9);
                    by_channel[0] += 1;
                    by_channel[1] += usize::from(
                        r.matching != s.matching
                            || moved(r.lowest(), s.lowest())
                            || moved(r.central, s.central)
                            || moved(r.factorisation, s.factorisation),
                    );
                }
                assert_eq!(c.topology, c.remaining[0]);
                chosen += usize::from(c.remaining.len() > 1);
                for &other in &c.remaining[1..] {
                    let d = t.relabel(&c, other).expect("a remaining topology");
                    let r = FxfxScales::new(&t, &d, kinematics).expect("scales");
                    assert_eq!(r.matching, s.matching);
                    same_up_to(&s, &r, 0.0);
                }
            }
        }
    }
    println!("{chosen} events with a choice; {by_channel:?} moved by the channel");
    assert!(chosen > 200, "{chosen}");
}

/// The pair's mass decides whether the `Z` is required, and with it which
/// topologies are left. Catches a cutoff in the wrong unit, or none.
#[test]
fn the_z_is_required_within_the_cutoff_only() {
    let mut rng = ChaCha8Rng::seed_from_u64(8);
    let t = topologies("u u~ > e+ e- g");
    let width = 2.441404;
    for (m_ll, required) in [
        (MZ + 14.9 * width, true),
        (MZ + 15.1 * width, false),
        (MZ - 14.9 * width, true),
        (MZ - 15.1 * width, false),
    ] {
        let p = drell_yan_event(400.0, m_ll, 1, &mut rng);
        let c = t.cluster(&p, None).expect("clusters");
        assert_eq!(c.resonances == [(0b01100, 23)], required, "{m_ll}");
        assert_eq!(c.remaining.len(), if required { 1 } else { 2 });
    }
}

/// The renormalisation scale for each relation of the Born's power to the number
/// of nodes, and the floors. The generic process has more powers than nodes.
#[test]
fn the_renormalisation_scale_follows_the_power_of_the_born() {
    let scales = |central: f64, nodes: &[f64]| FxfxScales {
        matching: vec![],
        central,
        nodes: nodes.to_vec(),
        factorisation: nodes.first().copied().unwrap_or(central),
        sudakov: vec![],
        start: None,
        skipped: None,
    };
    assert!(close(
        scales(90.0, &[]).renormalisation_scale(0),
        90.0,
        1e-14
    ));
    assert!(close(
        scales(90.0, &[]).renormalisation_scale(2),
        90.0,
        1e-14
    ));
    assert!(close(
        scales(90.0, &[10.0, 40.0]).renormalisation_scale(2),
        20.0,
        1e-14
    ));
    let mixed = scales(80.0, &[10.0]).renormalisation_scale(3);
    assert!(close(mixed, (80.0f64 * 80.0 * 10.0).cbrt(), 1e-14));
    assert_eq!(scales(1.0, &[]).renormalisation_scale(0), 2.0);
    assert_eq!(scales(90.0, &[1.5]).factorisation_scale(), 2.0);
    assert_eq!(scales(90.0, &[1.5]).lowest(), 1.5);
    assert_eq!(scales(30.0, &[50.0]).lowest(), 30.0);
}

/// The FKS parton goes back to its place in the real process with no momentum,
/// matched whatever the Born says about its neighbours.
#[test]
fn the_soft_parton_is_put_back_in_its_place() {
    let momenta: Vec<P4> = (1..=5).map(|i| [f64::from(i); 4]).collect();
    let born = [
        Matching::Colourless,
        Matching::Colourless,
        Matching::Unmatched,
    ];
    for i_fks in 2..=5 {
        let (p, m) = with_soft_parton(&momenta, &born, i_fks);
        assert_eq!((p.len(), m.len()), (6, 4));
        assert_eq!((p[i_fks], m[i_fks - 2]), ([0.0; 4], Matching::Matched));
        let (mut p, mut m) = (p, m);
        p.remove(i_fks);
        m.remove(i_fks - 2);
        assert_eq!((p, m.as_slice()), (momenta.clone(), born.as_slice()));
    }
}

#[test]
fn bad_input_is_refused() {
    let t = topologies("u u~ > e+ e- g");
    let p = random_drell_yan(1, &mut ChaCha8Rng::seed_from_u64(9));
    assert_eq!(
        t.cluster(&p[..4], None).unwrap_err(),
        FxfxError::Momenta { got: 4, want: 5 }
    );
    assert_eq!(
        t.cluster(&p, Some(9)).unwrap_err(),
        FxfxError::Channel {
            channel: 9,
            n: t.len()
        }
    );
    let mut nan = p.clone();
    nan[4][0] = f64::NAN;
    assert!(t.cluster(&nan, None).is_err());
    let set = ChannelSet {
        n_external: 3,
        ..channels("u u~ > e+ e-")
    };
    assert_eq!(
        Topologies::new(&set, species(), 15.0).unwrap_err(),
        FxfxError::Legs { n_in: 2, n_out: 1 }
    );
}

/// Processes of the comparison with MadGraph's own routines, and whether the
/// outgoing state is one lepton pair and partons. The others have massive
/// coloured lines, a core that is `s`-channel QCD, no lepton at all, or two
/// resonances whose merged masses enter a later measure.
const PIN_PROCESSES: [(&str, bool); 14] = [
    ("u u~ > e+ e-", true),
    ("u u~ > e+ e- g", true),
    ("g d~ > e+ e- d~", true),
    ("u u~ > e+ e- g g", true),
    ("u g > e+ e- u g", true),
    ("g g > e+ e- u u~", true),
    ("u u~ > e+ e- d d~", true),
    ("u u > e+ e- u u", true),
    ("u~ g > e+ e- u~ g g", true),
    ("u g > e+ e- u d d~", true),
    ("u u~ > g g g", false),
    ("g g > t t~ g", false),
    ("u u~ > t t~ d d~", false),
    ("u u~ > e+ e- mu+ mu-", false),
];

const PIN_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/fxfx_clustering/");

fn pin_file(name: &str) -> String {
    std::fs::read_to_string(format!("{PIN_DIR}{name}")).expect("the comparison's data")
}

/// Writes the topologies and events that
/// `tests/data/fxfx_clustering/regenerate.sh` runs MadGraph's routines on.
#[test]
#[ignore = "writes tests/data/fxfx_clustering/input.txt"]
fn write_the_pin_input() {
    let mut rng = ChaCha8Rng::seed_from_u64(20_261_231);
    let mut out = String::new();
    for (process, drell_yan) in PIN_PROCESSES {
        let set = channels(process);
        let n = set.n_external;
        writeln!(
            out,
            "PROCESS {} {n} {}",
            process.replace(' ', "_"),
            set.configs.len()
        )
        .unwrap();
        let pdg: Vec<String> = set.external_pdg[0].iter().map(i64::to_string).collect();
        writeln!(out, "PDG {}", pdg.join(" ")).unwrap();
        for (c, forest) in set.configs.iter().enumerate() {
            for (k, l) in forest.lines.iter().enumerate() {
                writeln!(
                    out,
                    "LINE {} {} {} {} {} {} {} {}",
                    c + 1,
                    k + 1,
                    l.daughters[0],
                    l.daughters[1],
                    l.tprid,
                    l.sprop[0],
                    l.mass,
                    l.width
                )
                .unwrap();
            }
        }
        let events = if n == 7 { 40 } else { 30 };
        for i in 0..events {
            let p = if drell_yan {
                random_drell_yan(n - 4, &mut rng)
            } else {
                let masses: Vec<f64> = set.external_pdg[0][2..]
                    .iter()
                    .map(|pdg| if pdg.abs() == 6 { 173.0 } else { 0.0 })
                    .collect();
                let least = masses.iter().sum::<f64>().max(60.0);
                let root_s = least * rng.random_range(1.05..6.0);
                let half = root_s / 2.0;
                let mut p = vec![[half, 0.0, 0.0, half], [half, 0.0, 0.0, -half]];
                p.extend(
                    rambo_massive(root_s, &masses, &mut rng)
                        .iter()
                        .map(|q| [q.e(), q.px(), q.py(), q.pz()]),
                );
                p
            };
            let channel = rng.random_range(1..=set.configs.len());
            writeln!(out, "EVENT {} {channel}", i % 2).unwrap();
            for p in p {
                writeln!(out, "{:e} {:e} {:e} {:e}", p[0], p[1], p[2], p[3]).unwrap();
            }
        }
    }

    std::fs::write(format!("{PIN_DIR}input.txt"), out).unwrap();
}

/// The number `get_type` gives a line.
fn line_type(line: ColouredLine) -> f64 {
    match line {
        ColouredLine::Quark => 1.0,
        ColouredLine::MassiveQuark { .. } => 2.0,
        ColouredLine::Gluon => 3.0,
        ColouredLine::HeavyTriplet { .. } => 4.0,
        ColouredLine::HeavyOctet { .. } => 5.0,
    }
}

struct PinProcess {
    name: String,
    set: ChannelSet,
    /// (H kinematics, channel from 0, momenta)
    events: Vec<(bool, usize, Vec<P4>)>,
}

fn pin_input() -> Vec<PinProcess> {
    fn numbers<T: std::str::FromStr>(fields: &[&str]) -> Vec<T> {
        fields
            .iter()
            .map(|f| f.parse().ok().expect("a number"))
            .collect()
    }
    let mut processes: Vec<PinProcess> = Vec::new();
    for line in pin_file("input.txt").lines() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields[0] == "PROCESS" {
            let sizes = numbers::<usize>(&fields[2..]);
            processes.push(PinProcess {
                name: fields[1].replace('_', " "),
                set: ChannelSet {
                    n_external: sizes[0],
                    n_incoming: 2,
                    configs: vec![ConfigForest::default(); sizes[1]],
                    external_pdg: vec![],
                    contributes: vec![vec![true; sizes[1]]],
                },
                events: vec![],
            });
            continue;
        }
        let process = processes.last_mut().expect("a process first");
        match fields[0] {
            "PDG" => process.set.external_pdg.push(numbers(&fields[1..])),
            "LINE" => {
                let codes = numbers::<i64>(&fields[1..7]);
                let widths = numbers::<f64>(&fields[7..]);
                process.set.configs[codes[0] as usize - 1]
                    .lines
                    .push(ForestLine {
                        index: -codes[1] as i32,
                        daughters: [codes[2] as i32, codes[3] as i32],
                        tprid: codes[4],
                        sprop: vec![codes[5]],
                        mass: widths[0],
                        width: widths[1],
                        forced: false,
                    });
            }
            "EVENT" => {
                let codes = numbers::<usize>(&fields[1..]);
                process.events.push((codes[0] == 1, codes[1] - 1, vec![]));
            }
            _ => {
                let p = numbers::<f64>(&fields);
                let event = process.events.last_mut().expect("an event first");
                event.2.push([p[0], p[1], p[2], p[3]]);
            }
        }
    }
    processes
}

/// Every event against MadGraph's own `cluster` and `Reweighting`, compiled
/// from the pinned source by `tests/data/fxfx_clustering/regenerate.sh`: the
/// merges in order with their flavours and scales, the core, the matching flags,
/// `μ_0 … μ_n`, `μ_F` and the line, mass and interval of every Sudakov factor.
///
/// It reaches what the closed forms do not: final-state splittings, gluon lines,
/// up to three partons, massive lines, required resonances of a given channel.
/// It cannot see an error in the topologies, which both sides are given. Where
/// MadGraph's counter chose among several topologies left, its choice has to be
/// among ours and the event is compared under it; where two merges tie up to
/// round-off and MadGraph took the other one, the event is left out.
#[test]
fn the_walk_and_its_scales_are_those_of_the_pinned_routines() {
    let output = pin_file("output.txt");
    let mut output = output.lines().peekable();
    let (mut events, mut by_counter) = (0, 0);
    let (mut tied, mut otherwise) = (0, 0);
    let mut seen = std::collections::BTreeMap::<String, usize>::new();
    for process in pin_input() {
        let t = Topologies::new(&process.set, species(), 15.0).expect("topologies");
        for (k, (h, channel, p)) in process.events.iter().enumerate() {
            let context = format!("{} event {k}", process.name);
            let kinematics = if *h { Kinematics::H } else { Kinematics::S };
            let conf = output
                .next()
                .expect("a record")
                .strip_prefix("CONF ")
                .unwrap();
            let conf = conf.parse::<usize>().unwrap() - 1;
            let ours = t.cluster(p, Some(*channel)).expect(&context);
            if ours.tied() {
                tied += 1;
                let theirs = output.clone();
                let legs = theirs
                    .take_while(|l| !l.starts_with("CONF"))
                    .filter_map(|l| {
                        l.strip_prefix("CL ")?
                            .split(' ')
                            .next()?
                            .parse::<u32>()
                            .ok()
                    });
                if !legs.eq(ours.merges.iter().map(|m| m.legs)) {
                    otherwise += 1;
                    while output.next_if(|l| !l.starts_with("CONF")).is_some() {}
                    events += 1;
                    continue;
                }
            }
            assert!(ours.remaining.contains(&conf), "{context}");
            let chosen_by_counter = ours.remaining.len() > 1 && !ours.remaining.contains(channel);
            if !chosen_by_counter {
                assert_eq!(ours.topology, conf, "{context}");
            }
            by_counter += usize::from(chosen_by_counter);
            let ours = t.relabel(&ours, conf).expect("remaining");
            let scales = FxfxScales::new(&t, &ours, kinematics).expect(&context);

            let mut merges = ours.merges.iter();
            // The driver does not print a line that ends below its mass.
            let mut sudakov = scales.sudakov.iter().filter(|i| i.upper > i.line.mass());
            while let Some(line) = output.next_if(|l| !l.starts_with("CONF")) {
                let (tag, rest) = line.split_once(' ').unwrap();
                *seen.entry(tag.into()).or_default() += 1;
                let theirs: Vec<f64> = rest
                    .split_whitespace()
                    .map(|f| f.parse().unwrap())
                    .collect();
                let mine: Vec<f64> = match tag {
                    "NEED" => scales.matching.iter().map(|m| m.code().into()).collect(),
                    "CL" => {
                        let m = merges.next().expect("as many merges");
                        let [a, b, c] = m.pdg.map(|p| p as f64);
                        vec![m.legs.into(), a, b, c, m.scale]
                    }
                    "CORE" => {
                        let [a, b, c] = ours.core.pdg.map(|p| p as f64);
                        vec![a, b, c, ours.core.scale]
                    }
                    "MUR" => std::iter::once(scales.central)
                        .chain(scales.nodes.iter().copied())
                        .collect(),
                    "MUF" => vec![scales.factorisation],
                    // An interval as long as the round-off of its ends.
                    "SUD" if close(theirs[3], theirs[4], 1e-9) => continue,
                    "SUD" => {
                        let i = sudakov.next().expect("as many factors");
                        let mass = i.line.mass();
                        vec![
                            line_type(i.line),
                            mass,
                            i.lowest,
                            i.lower.max(mass),
                            i.upper,
                        ]
                    }
                    other => panic!("record {other}"),
                };
                assert_eq!(mine.len(), theirs.len(), "{context}: {line}");
                for (a, b) in mine.iter().zip(&theirs) {
                    assert!(close(*a, *b, 1e-9), "{context}: {line} against {mine:?}");
                }
            }
            assert!(
                merges.next().is_none() && sudakov.next().is_none(),
                "{context}"
            );
            events += 1;
        }
    }
    assert!(output.next().is_none());
    assert_eq!(events, 440);
    assert!(by_counter > 0 && seen["SUD"] > 300, "{by_counter} {seen:?}");
    println!(
        "{events} events, {by_counter} by MadGraph's counter, {tied} tied of which \
         {otherwise} merged from the other end, {seen:?}"
    );
}

/// The topologies the comparison with MadGraph's routines ran on are the ones
/// derived from the diagrams now.
#[test]
fn the_pin_input_has_the_derived_topologies() {
    for process in pin_input() {
        let now = channels(&process.name);
        assert_eq!(now.external_pdg, process.set.external_pdg);
        assert_eq!(now.configs.len(), process.set.configs.len());
        for (a, b) in now.configs.iter().zip(&process.set.configs) {
            assert_eq!(a.lines, b.lines, "{}", process.name);
        }
    }
}

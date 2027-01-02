//! A census of the reciprocity between a channel's two weights, over the channels
//! a run really builds.
//!
//! The walk accumulates a point's weight from the invariants it drew; the density
//! rebuilds them from the momenta. A combiner weights by the density alone, so a
//! map that draws from one shape and prices another biases the estimate. The
//! dangerous case is a peripheral rung whose transfer edge `t_max` sits on its
//! propagator pole up to rounding: `t_pole_shapes` then picks the flat or the
//! pole-shaped draw on the sign of a residue, and the walk and the density can
//! pick differently.
//!
//! Each channel is [`MapChoices::channel`] under the maps the rule settles and
//! under the compiled cuts, as an integrand builds it. What the census cannot see:
//! an error the walk and the density share (the phase-space volume tests are for
//! those), a disagreement rarer than one in the points drawn, and the points a
//! channel gives no measure, which fail the cuts its floors were read from.

use rayon::prelude::*;

use super::*;
use crate::cuts::{Cuts, ExternalLeg};
use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
use crate::helas::eval::LaneField;
use crate::phasespace::maps::{
    ChannelBounds, MapChoices, MapOptions, ProcessShape, RungOrder, UnionBounds,
};
use crate::phasespace::rng::SubStream;
use crate::runcard::RunCard;
use crate::ufo::sm::{sm_model, SMRestrict};

type L = LaneField<4>;

/// A process as a run sees it: the process line, the run card, the collider
/// energy, whether the collision energy varies from point to point, and a rung
/// order other than the rule's.
#[derive(Clone, Copy)]
struct Case {
    process: &'static str,
    run_card: &'static str,
    sqrt_s: f64,
    scan: bool,
    order: Option<RungOrder>,
}

/// No cut at all on the final state, so no fiducial scale and no floor.
const UNCUT: &str = "0 = ptj\n0 = ptb\n0 = pta\n0 = ptl\n-1 = etaj\n-1 = etal\n-1 = etaa\n\
                     0 = drjj\n0 = drbb\n0 = drll\n0 = draa\n0 = drbj\n0 = draj\n0 = drjl\n\
                     0 = drab\n0 = drbl\n0 = dral\n0 = mmjj\n0 = mmll\n";

/// The distinct channels of a case, each at `f64` and on a lane pack, and the
/// range of collision energies to draw at.
struct Built {
    channels: Vec<(DiagramChannel<f64>, DiagramChannel<L>)>,
    roots: (f64, f64),
}

fn build(case: &Case) -> Built {
    let model = sm_model(SMRestrict::Default);
    let ev = EvaluatedModel::from_model(model.clone());
    let card = parse_proc_card(
        &format!("generate {}", case.process),
        &ParsingOptions::default(),
    )
    .expect("process line");
    let sets = generate_from_proc_card(&card, &model).expect("diagrams");
    let diagrams: Vec<Vec<Diagram>> = sets
        .into_iter()
        .map(|s| s.diagrams)
        .filter(|d| !d.is_empty())
        .collect();
    let run_card = RunCard::parse(case.run_card).expect("run card");
    let cuts: Vec<Cuts> = diagrams
        .iter()
        .map(|set| {
            let legs: Vec<ExternalLeg> = set[0]
                .legs
                .iter()
                .enumerate()
                .map(|(i, leg)| {
                    let pdg = model.particle(leg.particle).pdg_code as i32;
                    let mass = ev.mass(leg.particle);
                    if i < set[0].n_in {
                        ExternalLeg::incoming(pdg, mass)
                    } else {
                        ExternalLeg::outgoing(pdg, mass)
                    }
                })
                .collect();
            Cuts::compile(&run_card, &legs).expect("cuts")
        })
        .collect();
    let filters: Vec<&Cuts> = cuts.iter().collect();
    let bounds = UnionBounds(&filters);
    let shape = ProcessShape::of(diagrams.iter().flatten(), &ev, case.sqrt_s, &bounds);
    let maps: MapChoices = MapOptions {
        rung_order: case.order,
        ..MapOptions::default()
    }
    .resolve(&shape);

    let mut seen = std::collections::HashSet::new();
    let mut channels = Vec::new();
    for d in diagrams.iter().flatten() {
        let scalar = maps.channel(d, &ev, case.sqrt_s, &bounds);
        if scalar.rung_count() > 0 && seen.insert(scalar.map_identity()) {
            let lanes = maps.channel(d, &ev, L::from_array([case.sqrt_s; 4]), &bounds);
            channels.push((scalar, lanes));
        }
    }
    let first = &diagrams[0][0];
    let threshold: f64 = first.legs[first.n_in..]
        .iter()
        .map(|l| ev.mass(l.particle))
        .sum();
    let (tau_min, _) = bounds.tau_range(case.sqrt_s * case.sqrt_s);
    let lo = (tau_min.sqrt() * case.sqrt_s)
        .max(1.01 * threshold)
        .max(2.0);
    Built {
        channels,
        roots: if case.scan {
            (lo, case.sqrt_s)
        } else {
            (case.sqrt_s, case.sqrt_s)
        },
    }
}

/// What one channel's points showed.
#[derive(Clone, Copy, Debug)]
struct Reading {
    rungs: usize,
    points: usize,
    /// Points the walk gives no measure (a floor the energy cannot meet).
    empty: usize,
    /// Worst relative gap between the walk weight and `1/density`, and how many
    /// points exceed [`GAP`].
    worst: f64,
    over: usize,
    /// Points, scalar or lane, whose own channel's density is zero or not a number.
    lost: usize,
    /// Over the points past [`GAP`], the largest ratio of the gap to what a step of
    /// one rounding does to the density ([`density_step`]): of order the rounding
    /// operations behind a momentum where the gap is rounding, unbounded where the
    /// walk and the density are different maps.
    excess: f64,
    /// Points, scalar or lane, with a rung whose pole does not shape its draw.
    flat: usize,
    /// Least distance of any rung's transfer edge below its pole, scalar or lane,
    /// in units of the rounding of the terms that distance is a difference of.
    margin: f64,
    /// The same gap on the lane path, and the worst lane weight against the scalar
    /// one at the same coordinates.
    lane_worst: f64,
    lane_over: usize,
    lane_scalar: f64,
    /// Points where a one-ulp step of an input is taken, those where it moves the
    /// walk weight by more than [`GAP`], and the largest move.
    nudged: usize,
    unstable: usize,
    worst_nudge: f64,
    /// Largest [`density_step`] over the nudged points.
    worst_density_step: f64,
}

impl Reading {
    fn new(rungs: usize) -> Self {
        Reading {
            rungs,
            points: 0,
            empty: 0,
            worst: 0.0,
            over: 0,
            lost: 0,
            excess: 0.0,
            flat: 0,
            margin: f64::INFINITY,
            lane_worst: 0.0,
            lane_over: 0,
            lane_scalar: 0.0,
            nudged: 0,
            unstable: 0,
            worst_nudge: 0.0,
            worst_density_step: 0.0,
        }
    }

    fn join(self, o: Self) -> Self {
        Reading {
            rungs: self.rungs.max(o.rungs),
            points: self.points + o.points,
            empty: self.empty + o.empty,
            worst: self.worst.max(o.worst),
            over: self.over + o.over,
            lost: self.lost + o.lost,
            excess: self.excess.max(o.excess),
            flat: self.flat + o.flat,
            margin: self.margin.min(o.margin),
            lane_worst: self.lane_worst.max(o.lane_worst),
            lane_over: self.lane_over + o.lane_over,
            lane_scalar: self.lane_scalar.max(o.lane_scalar),
            nudged: self.nudged + o.nudged,
            unstable: self.unstable + o.unstable,
            worst_nudge: self.worst_nudge.max(o.worst_nudge),
            worst_density_step: self.worst_density_step.max(o.worst_density_step),
        }
    }
}

/// The relative gap a point is counted over.
const GAP: f64 = 1e-6;

/// The relative difference, infinite where either side is not finite: a zero
/// density must read as the largest gap there is, not as a NaN a maximum drops.
fn rel(a: f64, b: f64) -> f64 {
    if !a.is_finite() || !b.is_finite() {
        f64::INFINITY
    } else if a == b {
        0.0
    } else {
        (a - b).abs() / a.abs().max(b.abs())
    }
}

/// Whether every rung's pole shapes its draw at a configuration, and how far the
/// closest `t_max` lies below its pole in units of its rounding.
fn rung_edges<F: Real>(
    ch: &DiagramChannel<F>,
    sqrt_s: F,
    momenta: &[LorentzVector<F>],
) -> (LaneMask<F>, F) {
    let mut shaped = LaneMask::<F>::splat(true);
    let mut margin = F::infinity();
    let ChannelTopology::Spine(spine) = &ch.topology else {
        return (shaped, margin);
    };
    let beams = ch.beams_at(sqrt_s);
    let mut memo = SubsystemMemo::disabled();
    let mb2 = beams[1].m2();
    let (mut s_sys, mut t_prev) = (sqrt_s * sqrt_s, beams[0].m2());
    let mut emitted = LorentzVector::new(F::zero(), F::zero(), F::zero(), F::zero());
    for (i, rung) in spine.rungs.iter().enumerate() {
        let s_blob = node_invariant(&rung.emitted, momenta, &mut memo);
        let s_rest = spine.rest_invariant(i, momenta, &mut memo);
        let mut tk = t_kinematics(s_sys, t_prev, mb2, s_blob, s_rest);
        let noise = F::epsilon() * (tk.center.abs() + (tk.t_max - tk.t_min) + rung.t_mass2);
        apply_fiducial_t_max(&mut tk, rung.t_max_cap);
        let (a, b) = (rung.t_mass2 - tk.t_min, rung.t_mass2 - tk.t_max);
        shaped = shaped & (a.eq_mask(b) | t_pole_shapes(a, b));
        margin = margin.min(b / noise);
        let p = subtree_momentum(&rung.emitted, momenta, &mut memo);
        emitted = LorentzVector::new(
            emitted.e() + p.e(),
            emitted.px() + p.px(),
            emitted.py() + p.py(),
            emitted.pz() + p.pz(),
        );
        t_prev = transfer_invariant(beams[0], emitted);
        s_sys = s_rest;
    }
    (shaped, margin)
}

/// The largest relative move of `1/density` when one component of one leg steps by
/// one rounding of the hardest leg's energy, either way. A leg boosted out of a
/// fast system carries an error of that size however soft it is itself.
fn density_step(ch: &DiagramChannel<f64>, sqrt_s: f64, momenta: &[LorentzVector<f64>]) -> f64 {
    let recip = 1.0 / ch.density_at(sqrt_s, momenta);
    let ulp = f64::EPSILON * momenta.iter().map(|p| p.e()).fold(0.0, f64::max);
    let mut worst = 0.0f64;
    let mut stepped = momenta.to_vec();
    for leg in 0..momenta.len() {
        let p = momenta[leg];
        for c in 0..4 {
            for step in [-ulp, ulp] {
                let mut x = [p.e(), p.px(), p.py(), p.pz()];
                x[c] += step;
                stepped[leg] = LorentzVector::new(x[0], x[1], x[2], x[3]);
                // A step over the edge of a narrowed window reads density zero,
                // which says nothing about the size of the move inside it.
                let moved = 1.0 / ch.density_at(sqrt_s, &stepped);
                if moved.is_finite() {
                    worst = worst.max(rel(recip, moved));
                }
            }
        }
        stepped[leg] = p;
    }
    worst
}

/// Read one channel over `packs` packs of four points, stepping every input of
/// every twentieth point by one ulp either way.
fn read(
    (ch, lanes): &(DiagramChannel<f64>, DiagramChannel<L>),
    (lo, hi): (f64, f64),
    seed: u64,
    packs: usize,
) -> Reading {
    let mut r = Reading::new(ch.rung_count());
    let mut stream = SubStream::from_stream(seed, 0x4EC1);
    let ndim = ch.ndim();
    for pack in 0..packs {
        let roots: [f64; 4] =
            std::array::from_fn(|_| lo * (hi / lo).powf(stream.uniforms::<f64>(1)[0]));
        let us: [Vec<f64>; 4] = std::array::from_fn(|_| stream.uniforms::<f64>(ndim));
        let u: Vec<L> = (0..ndim)
            .map(|i| L::from_array(std::array::from_fn(|k| us[k][i])))
            .collect();
        let lane_root = L::from_array(roots);
        let lane_pt = lanes.sample_at(lane_root, &u);
        let lane_w = lane_pt.weight.to_array();
        let lane_g = lanes.density_at(lane_root, &lane_pt.momenta).to_array();
        let (lane_shaped, lane_margin) = rung_edges(lanes, lane_root, &lane_pt.momenta);
        for k in 0..4 {
            r.points += 1;
            let pt = ch.sample_at(roots[k], &us[k]);
            let w = pt.weight;
            assert!(w >= 0.0 && w.is_finite(), "weight {w}");
            if w == 0.0 {
                r.empty += 1;
                continue;
            }
            let recip = 1.0 / ch.density_at(roots[k], &pt.momenta);
            let gap = rel(w, recip);
            r.worst = r.worst.max(gap);
            let lane_recip = 1.0 / lane_g[k];
            r.lost += usize::from(!recip.is_finite() || !lane_recip.is_finite());
            if !(gap <= GAP) {
                r.over += 1;
                let excess = gap / density_step(ch, roots[k], &pt.momenta);
                r.excess = r.excess.max(if excess.is_nan() {
                    f64::INFINITY
                } else {
                    excess
                });
            }
            let lane_gap = rel(lane_w[k], lane_recip);
            r.lane_worst = r.lane_worst.max(lane_gap);
            r.lane_over += usize::from(!(lane_gap <= GAP));
            r.lane_scalar = r.lane_scalar.max(rel(w, lane_w[k]));
            let (shaped, margin) = rung_edges(ch, roots[k], &pt.momenta);
            r.flat += usize::from(!shaped || !lane_shaped.lane(k));
            r.margin = r.margin.min(margin).min(lane_margin.to_array()[k]);

            if (4 * pack + k) % 20 != 0 {
                continue;
            }
            r.nudged += 1;
            let mut moved = 0.0f64;
            for root in [roots[k].next_down(), roots[k].next_up()] {
                moved = moved.max(rel(w, ch.sample_at(root, &us[k]).weight));
            }
            for i in 0..ndim {
                for x in [us[k][i].next_down(), us[k][i].next_up()] {
                    let mut v = us[k].clone();
                    v[i] = x;
                    moved = moved.max(rel(w, ch.sample_at(roots[k], &v).weight));
                }
            }
            r.worst_nudge = r.worst_nudge.max(moved);
            r.unstable += usize::from(!(moved <= GAP));
            r.worst_density_step =
                r.worst_density_step
                    .max(density_step(ch, roots[k], &pt.momenta));
        }
    }
    r
}

/// One line a channel and one over the case.
fn census(case: &Case, packs: usize, verbose: bool) -> Reading {
    let built = build(case);
    assert!(
        !built.channels.is_empty(),
        "{}: no peripheral channel",
        case.process
    );
    let readings: Vec<Reading> = built
        .channels
        .par_iter()
        .enumerate()
        .map(|(i, ch)| read(ch, built.roots, 0xCE_0000 + i as u64, packs))
        .collect();
    let line = |label: String, r: &Reading| {
        eprintln!(
            "{label}: rungs {} points {} empty {} | gap {:.1e} over {} excess {:.1} lost {} | lanes {:.1e} over {} \
             vs scalar {:.1e} | flat {} margin {:.1e} ulp | nudge {:.1e} over {}/{} | \
             density step {:.1e}",
            r.rungs,
            r.points,
            r.empty,
            r.worst,
            r.over,
            r.excess,
            r.lost,
            r.lane_worst,
            r.lane_over,
            r.lane_scalar,
            r.flat,
            r.margin,
            r.worst_nudge,
            r.unstable,
            r.nudged,
            r.worst_density_step
        );
    };
    if verbose {
        for (i, r) in readings.iter().enumerate() {
            line(format!("  channel {i}"), r);
        }
    }
    let all = readings.into_iter().reduce(Reading::join).expect("read");
    line(
        format!(
            "{} ({}{}, {}, {:.0}..{:.0} GeV), {} channels",
            case.process,
            if case.run_card.is_empty() {
                "default cuts"
            } else {
                "uncut"
            },
            if case.order.is_some() {
                ", reversed rungs"
            } else {
                ""
            },
            if case.scan { "scan" } else { "fixed" },
            built.roots.0,
            built.roots.1,
            built.channels.len()
        ),
        &all,
    );
    all
}

/// The processes the census reads: two- and three-rung massless ladders, the
/// whole three-jet channel set, a five-body final state with chains of up to four
/// rungs, and chains whose exchanged lines are massive.
fn cases() -> Vec<Case> {
    let at = |process, sqrt_s, scan| {
        ["", UNCUT].map(|run_card| Case {
            process,
            run_card,
            sqrt_s,
            scan,
            order: None,
        })
    };
    let mut cases: Vec<Case> = [
        at("u u~ > g g g", 500.0, false),
        at("u u~ > g g g", 13_000.0, true),
        at("p p > j j j", 13_000.0, true),
        at("g g > t t~ g", 13_000.0, true),
        at("u d > h u d", 13_000.0, true),
        at("u d > u d g g g", 13_000.0, true),
    ]
    .into_iter()
    .flatten()
    .collect();
    let reversed: Vec<Case> = cases
        .iter()
        .filter(|c| c.process == "p p > j j j")
        .map(|&c| Case {
            order: Some(RungOrder::Reversed),
            ..c
        })
        .collect();
    cases.extend(reversed);
    cases
}

/// The census at a size set by `CENSUS_PACKS` (packs of four points a channel,
/// default 12 500) and narrowed to one process by `CENSUS_ONLY`: one line a case,
/// and one a channel under `CENSUS_VERBOSE`.
#[test]
#[ignore]
fn probe_the_reciprocity_of_production_ladders() {
    let packs = std::env::var("CENSUS_PACKS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(12_500);
    let only = std::env::var("CENSUS_ONLY").ok();
    for case in cases() {
        if only.as_deref().is_none_or(|p| case.process == p) {
            census(&case, packs, std::env::var_os("CENSUS_VERBOSE").is_some());
        }
    }
}

/// A massless chain whose last rung emits against a single massless leg with no
/// pole floor: its `t_max` is the pole up to rounding.
fn bare_ladder(t_mass: f64) -> (DiagramChannel<f64>, DiagramChannel<L>) {
    fn at<F: Real>(t_mass: f64) -> DiagramChannel<F> {
        let c = |x: f64| cast::<F>(x);
        let z = Resonance {
            mass: c(91.1876),
            width: c(2.4952),
        };
        DiagramChannel::from_topology_ladder(
            c(600.0),
            [c(0.0), c(0.0)],
            vec![c(0.0), c(0.0), c(0.0), c(4.7)],
            &[(vec![3], None, c(4.7)), (vec![0, 1], Some(z), c(t_mass))],
            (vec![2], None),
        )
        .with_mixed_remainders()
    }
    (at(t_mass), at(t_mass))
}

/// No rung of a production channel draws on the sign of a rounding residue, on
/// the scalar path or the lane one: every pole shapes its draw, every transfer
/// edge lies at least a million roundings below its pole, and the walk and the
/// density agree to what the rounding of the momenta does to the density.
///
/// The five-body channels reach gaps of `1e-4` and above at a few points in a
/// million, where a boosted system's mass lies so close to the edge of its window
/// that the rounding of a mass rebuilt at `√ŝ ≫ m` is not small beside what is
/// left of the window. They are bounded here in number and against that rounding;
/// a wrong branch moves the weight at order one, at a share of points no
/// rounding explains.
#[test]
fn production_ladders_never_draw_on_a_rounding_residue() {
    for case in cases() {
        let r = census(&case, 250, false);
        let what = case.process;
        assert_eq!(r.flat, 0, "{what}: a rung drew flat");
        assert_eq!(r.lost, 0, "{what}: a point its own channel cannot price");
        assert!(r.margin > 1e6, "{what}: margin {:.1e} ulp", r.margin);
        assert!(
            r.excess < 30.0,
            "{what}: a gap {:.1} times rounding",
            r.excess
        );
        assert!(r.worst < 0.1 && r.lane_worst < 0.1, "{what}: {r:?}");
        assert!(
            (r.over + r.lane_over) * 1000 < r.points,
            "{what}: {} and {} of {} points over {GAP:e}",
            r.over,
            r.lane_over,
            r.points
        );
    }
}

/// The census sees the defect it looks for: with a bare massless pole the ladder's
/// walk and density disagree at a large share of points and a one-ulp step moves
/// the weight, and the pole floor production applies without a fiducial scale
/// removes both.
#[test]
fn a_bare_massless_rung_draws_on_a_rounding_residue_and_a_floored_one_does_not() {
    let bare = read(&bare_ladder(0.0), (600.0, 600.0), 1, 1000);
    eprintln!("bare: {bare:?}");
    assert!(bare.flat > 1000 && bare.over > 1000 && bare.lane_over > 1000);
    assert!(bare.worst > 0.5 && bare.unstable * 2 > bare.nudged);
    let pole = (DEFAULT_POLE_SCALE * POLE_FRACTION_OF_FIDUCIAL_SCALE).sqrt();
    let floored = read(&bare_ladder(pole), (600.0, 600.0), 1, 1000);
    eprintln!("floored: {floored:?}");
    assert_eq!(
        (
            floored.flat,
            floored.over,
            floored.lane_over,
            floored.unstable
        ),
        (0, 0, 0, 0)
    );
}

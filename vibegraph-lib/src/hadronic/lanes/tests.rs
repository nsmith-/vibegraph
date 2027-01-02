//! A window of lane packs against the scalar path, point by point and bit for
//! bit, on every route a fixed-beam point takes: constant scales, a
//! closed-form scale with a running coupling, a clustered scale read at a
//! configuration drawn per point (the gathered route), a configuration split
//! weighted by `sde_strategy = 2`, a pairing-weighted or on-shell-vetoed
//! matrix element evaluated lane by lane, and the flat map drawn lane by lane.
//!
//! Each check holds the windowed evaluation against the scalar one at the same
//! points, on a second integrand built the same way, so the census, the kept
//! fault and the configuration-draw fallbacks of one are compared with the
//! other's. Windows whose tails are padding check that padding applies no side
//! effect; packs that mix carrying and zero points check that a dead lane's
//! kinematics never reach the pack's arithmetic as anything but a live lane's;
//! windows whose passing points are regrouped across packs check that each
//! point's second-stage value returns to that point.
//!
//! What it cannot see: a route that is not taken. Each check asserts the
//! integrand was set to its width and that the points exercise what the check
//! claims; each case asserts the route it names (a running coupling or not, a
//! configuration draw or not, a batched pack or not).

use super::*;
use crate::cuts::ForcedResonances;
use crate::diagrams::{
    forbidden_onshell_lists, generate_from_proc_card, parse_proc_card, ParsingOptions,
};
use crate::lane_close::{assert_all_rel, assert_rel};
use crate::onshell::{subprocess_vetoes, with_pairing_vetoes};
use crate::pairing::subprocess_pairing_splits;
use crate::ufo::sm::{sm_model, SMRestrict};
use crate::unweight::lane_values_by_point;

/// Lane against scalar, relative, on a point's integrand value and each
/// group's share: the scales, PDFs, couplings and phase space reach it through
/// the vector `exp`/`ln`/`powf`. Largest difference measured: 2.0e-11 (the
/// pairing-weighted matrix element), at most 5e-14 elsewhere. A
/// wrong lane, point, flavor or group differs at order one; an error below
/// this bound, or a systematic shift under it, passes.
const VALUE_REL: f64 = 1e-9;
/// A three-iteration integration at four lanes against the scalar one,
/// relative, on each channel's and the total σ and error. Largest difference
/// measured: 1.5e-14. A point that landed elsewhere (a flipped cut or bin)
/// moves σ by far more; a drift below this bound passes.
const RUN_REL: f64 = 1e-12;

/// The packs of `N` in a window the checks hand the integrand.
const WINDOW_PACKS: usize = 5;

fn width<const N: usize>() -> LaneWidth {
    LaneWidth::from_lanes(N).expect("a supported width")
}

/// A process at fixed `e+ e-` (or `g g`) beams under a run card, compiled
/// once; the integrands of a check borrow it.
struct Case {
    m: std::sync::Arc<UFOModel>,
    evaluated: EvaluatedModel,
    sets: Vec<DiagramSet>,
    evals: Vec<AmplitudeEvaluator>,
    diagrams: Vec<Diagram>,
    card: RunCard,
    cuts: Cuts,
    initial: InitialState,
    masses: Vec<f64>,
    avg: f64,
    vetoes: Vec<Option<OnShellVeto>>,
    pairings: Vec<Option<PairingSplit>>,
}

/// How an integrand of a [`Case`] is set up.
#[derive(Clone, Copy)]
struct Setup {
    running: bool,
    multichannel: bool,
}

const MULTI_RUNNING: Setup = Setup {
    running: true,
    multichannel: true,
};

fn case(proc: &str, card: &str) -> Case {
    let m = sm_model(SMRestrict::Default);
    let evaluated = EvaluatedModel::from_model(m.clone());
    let proc_card = parse_proc_card(proc, &ParsingOptions::default()).expect("proc card");
    let sets = generate_from_proc_card(&proc_card, &m).expect("enumeration");
    let evals = compile_subprocesses(&sets, &m, &evaluated).expect("subprocesses");
    let diagrams: Vec<Diagram> = sets
        .iter()
        .flat_map(|s| s.diagrams.iter().cloned())
        .collect();
    let card = RunCard::parse(&format!(
        "  0 = lpp1\n  0 = lpp2\n  250.0 = ebeam1\n  250.0 = ebeam2\n{card}"
    ))
    .expect("run card");
    let rep = &evals[0];
    let legs = process_external_legs(rep, &m, &evaluated);
    let cuts = Cuts::compile_with(&card, &legs, &ForcedResonances::of(&diagrams, &evaluated))
        .expect("cuts");
    let initial = InitialState::from_run_card(&card, &legs).expect("fixed beams");
    let masses = rep.external_particles()[rep.n_in()..]
        .iter()
        .map(|&id| evaluated.mass(id))
        .collect();
    let avg = initial_spin_color_average(rep, &m, &evaluated);
    let forbidden = forbidden_onshell_lists(&proc_card, &m).expect("forbidden lines");
    let vetoes = subprocess_vetoes(&sets, &evals, &forbidden, &evaluated, &card).expect("vetoes");
    let pairings = subprocess_pairing_splits(&sets, &cuts, &m, &evaluated).expect("pairings");
    let vetoes = with_pairing_vetoes(vetoes, &sets, &pairings, &cuts, &forbidden, &evaluated)
        .expect("pairing vetoes");
    Case {
        m,
        evaluated,
        sets,
        evals,
        diagrams,
        card,
        cuts,
        initial,
        masses,
        avg,
        vetoes,
        pairings,
    }
}

fn bounds(c: &Case) -> Vec<BoundAmplitude<'_, f64>> {
    c.evals
        .iter()
        .map(|e| BoundAmplitude::<f64>::bind(e, &c.evaluated))
        .collect()
}

/// An integrand of `c` at `width`, the width set before the multichannel map
/// is installed.
fn integrand<'a>(
    c: &'a Case,
    amps: &'a [BoundAmplitude<'a, f64>],
    lanes: LaneWidth,
    setup: Setup,
) -> FixedBeamIntegrand<'a> {
    let mut integ = FixedBeamIntegrand::new(
        amps.iter().collect(),
        &c.cuts,
        c.initial,
        c.masses.clone(),
        c.avg,
    );
    integ.use_onshell_veto(&c.vetoes, &c.evaluated);
    integ.use_pairing_weights(&c.pairings, &c.evaluated);
    integ.set_lane_width(lanes);
    if setup.running {
        integ
            .use_running_coupling(&subprocess_diagrams(&c.sets), &c.m, &c.evaluated, &c.card)
            .expect("the card's scales compile");
    }
    if setup.multichannel {
        integ.use_multichannel(&c.diagrams, &c.evaluated, 1_000, 2, 0x5EED_1A);
    }
    integ
}

/// A window of consecutive packs of `N` points of one channel, the last of
/// every channel's windows ending in a pack padded after `live` points, as the
/// driver pads a block's tail.
struct Window<const N: usize> {
    channel: usize,
    live: usize,
    points: Vec<Vec<f64>>,
}

impl<const N: usize> Window<N> {
    fn packs(&self) -> usize {
        self.live.div_ceil(N)
    }
}

fn point_windows<const N: usize>(
    integ: &FixedBeamIntegrand<'_>,
    per_channel: usize,
    seed: u64,
) -> Vec<Window<N>> {
    let mut stream = SubStream::from_stream(seed, 7);
    let ndim = integ.point_ndim();
    let mut out = Vec::new();
    for channel in 0..integ.channel_count() {
        for w in 0..per_channel {
            let live = if w + 1 == per_channel {
                2 * N + 1 + channel % (N - 1)
            } else {
                WINDOW_PACKS * N
            };
            let points = (0..live).map(|_| stream.uniforms::<f64>(ndim)).collect();
            out.push(Window {
                channel,
                live,
                points,
            });
        }
    }
    out
}

/// A window's pack-major lane array, padding lanes holding their pack's lane
/// 0 coordinates as the driver's do.
fn lanes_of<const N: usize>(w: &Window<N>) -> Vec<[f64; N]> {
    let d = w.points[0].len();
    (0..w.packs())
        .flat_map(|p| {
            (0..d).map(move |i| {
                std::array::from_fn(|k| {
                    let point = p * N + if p * N + k < w.live { k } else { 0 };
                    w.points[point][i]
                })
            })
        })
        .collect()
}

/// What a check saw, to assert it exercised something.
#[derive(Default, Debug)]
struct Seen {
    carrying: usize,
    /// Packs that mixed carrying and zero points.
    mixed_packs: usize,
    padded: usize,
    /// Windows whose carrying points, regrouped in point order, fill a pack
    /// from more than one of the window's packs.
    regrouped: usize,
    /// Points that passed the cuts and came to zero, as the scalar census
    /// counts them.
    zero_passing: usize,
}

/// The windowed values (plain and shared) of every window against the scalar
/// path on `scalar`, a twin of `lanes`, with each one's census, kept fault and
/// configuration-draw fallbacks.
fn check<const N: usize>(
    scalar: &mut FixedBeamIntegrand<'_>,
    lanes: &mut FixedBeamIntegrand<'_>,
    windows: &[Window<N>],
) -> Seen
where
    Lanes<N>: SupportedLanes<N>,
{
    assert_eq!(ChannelIntegrand::lane_width(&*lanes).lanes(), N);
    scalar.clear_census();
    lanes.clear_census();
    let n_shares = scalar.share_count();
    let mut seen = Seen::default();
    for shared in [false, true] {
        for w in windows {
            let u = lanes_of(w);
            let packs = w.packs();
            let mut out = vec![[f64::NAN; N]; packs];
            let mut shares = vec![[0.0; N]; packs * n_shares];
            if shared {
                ChannelIntegrand::value_in_channel_shared_lanes(
                    &*lanes,
                    w.channel,
                    &u,
                    w.live,
                    &mut shares,
                    &mut out,
                );
            } else {
                ChannelIntegrand::value_in_channel_lanes(&*lanes, w.channel, &u, w.live, &mut out);
            }
            let mut carrying_in = vec![0; packs];
            for (i, point) in w.points.iter().enumerate() {
                let (p, k) = (i / N, i % N);
                let mut want_shares = vec![0.0; n_shares];
                let before = scalar.census();
                let want = if shared {
                    scalar.value_in_channel_shared(w.channel, point, &mut want_shares)
                } else {
                    scalar.value_in_channel(w.channel, point)
                };
                assert_rel(
                    out[p][k],
                    want,
                    VALUE_REL,
                    format_args!(
                        "channel {}, point {i} of {} (shared: {shared})",
                        w.channel, w.live
                    ),
                );
                for (s, &v) in want_shares.iter().enumerate() {
                    assert_rel(
                        shares[p * n_shares + s][k],
                        v,
                        VALUE_REL,
                        format_args!("channel {}, point {i}, share {s}", w.channel),
                    );
                }
                let after = scalar.census();
                seen.zero_passing += usize::from(
                    after.passed_cuts > before.passed_cuts && after.nonzero == before.nonzero,
                );
                carrying_in[p] += usize::from(want != 0.0);
            }
            let last = packs - 1;
            for share in &shares[last * n_shares..] {
                for (k, v) in share.iter().enumerate().skip(w.live - last * N) {
                    assert_eq!(*v, 0.0, "padding lane {k} reached a share");
                }
            }
            for (p, &c) in carrying_in.iter().enumerate() {
                let pack_live = (w.live - p * N).min(N);
                seen.mixed_packs += usize::from(c > 0 && c < pack_live);
            }
            let with = carrying_in.iter().filter(|&&c| c > 0).count();
            seen.regrouped += usize::from(with > 1 && carrying_in.iter().any(|&c| c > 0 && c < N));
            seen.carrying += carrying_in.iter().sum::<usize>();
            seen.padded += usize::from(!w.live.is_multiple_of(N));
        }
    }
    assert_eq!(
        lanes.census(),
        scalar.census(),
        "the windowed census is not the scalar one"
    );
    assert_eq!(lanes.fault(), scalar.fault(), "the kept faults differ");
    assert_eq!(lanes.scale_draw_fallbacks(), scalar.scale_draw_fallbacks());
    seen
}

fn assert_exercised(seen: &Seen, what: &str) {
    assert!(
        seen.carrying > 50,
        "{what}: too few carrying points: {seen:?}"
    );
    assert!(
        seen.mixed_packs > 0,
        "{what}: no pack mixed carrying and zero lanes: {seen:?}"
    );
    assert!(seen.padded > 0, "{what}: no window was padded: {seen:?}");
    assert!(
        seen.regrouped > 0,
        "{what}: no window regrouped its passing points across packs: {seen:?}"
    );
}

fn check_case<const N: usize>(c: &Case, setup: Setup, per_channel: usize) -> Seen
where
    Lanes<N>: SupportedLanes<N>,
{
    let amps = bounds(c);
    let mut scalar = integrand(c, &amps, LaneWidth::One, setup);
    let mut lanes = integrand(c, &amps, width::<N>(), setup);
    let windows = point_windows::<N>(&scalar, per_channel, 0x1A_7E5);
    check(&mut scalar, &mut lanes, &windows)
}

fn check_widths(c: &Case, setup: Setup, per_channel: usize, what: &str) {
    assert_exercised(
        &check_case::<2>(c, setup, per_channel),
        &format!("{what}, N = 2"),
    );
    assert_exercised(
        &check_case::<4>(c, setup, per_channel),
        &format!("{what}, N = 4"),
    );
    assert_exercised(
        &check_case::<8>(c, setup, per_channel),
        &format!("{what}, N = 8"),
    );
}

const LEPTON_CUTS: &str = "  20.0 = ptl\n  1.5 = etal\n";

const JET_CUTS: &str = "  20.0 = ptj\n  2.0 = etaj\n  0.4 = drjj\n  4 = maxjetflavor\n";

fn ee_uuxg(scale: &str) -> Case {
    case(
        "generate e+ e- > u u~ g",
        &format!("{JET_CUTS}  False = fixed_ren_scale\n{scale}"),
    )
}

/// The route a check claims for `c` under `setup`.
fn route(c: &Case, setup: Setup) -> (bool, usize, bool) {
    let amps = bounds(c);
    let integ = integrand(c, &amps, LaneWidth::Four, setup);
    let batched = integ.vetoes.iter().all(Option::is_none) && !c.cuts.is_pairing_weighted();
    (integ.alpha_s_dependent, integ.scale_draw_ndim(), batched)
}

#[test]
fn constant_scale_lanes_are_the_scalar_values() {
    let c = case("generate e+ e- > mu+ mu-", LEPTON_CUTS);
    let setup = Setup {
        running: false,
        multichannel: true,
    };
    assert_eq!(route(&c, setup), (false, 0, true));
    check_widths(&c, setup, 10, "e+ e- > mu+ mu-");
}

#[test]
fn closed_form_scale_lanes_are_the_scalar_values() {
    let c = ee_uuxg("  3 = dynamical_scale_choice\n");
    assert_eq!(route(&c, MULTI_RUNNING), (true, 0, true));
    check_widths(&c, MULTI_RUNNING, 6, "closed form");
}

/// The kT clustering draws a configuration per point, and the point is
/// evaluated whole, lane by lane.
#[test]
fn clustered_scale_lanes_are_the_scalar_values() {
    let c = ee_uuxg("  -1 = dynamical_scale_choice\n");
    let (running, draws, _) = route(&c, MULTI_RUNNING);
    assert!(running && draws > 0, "a drawn configuration");
    assert_exercised(&check_case::<4>(&c, MULTI_RUNNING, 6), "N = 4");
    assert_exercised(&check_case::<8>(&c, MULTI_RUNNING, 6), "N = 8");
}

/// `sde_strategy = 2` weighs the configuration split by its channel-cut
/// forests rather than by `AMP2`.
#[test]
fn a_forest_weighted_split_is_the_scalar_split() {
    let c = ee_uuxg("  3 = dynamical_scale_choice\n  2 = sde_strategy\n");
    let amps = bounds(&c);
    assert!(integrand(&c, &amps, LaneWidth::Four, MULTI_RUNNING)
        .config_weights
        .is_some());
    assert_exercised(&check_case::<4>(&c, MULTI_RUNNING, 6), "N = 4");
}

/// The flat map: drawn lane by lane, the matrix element on the lanes. A
/// massive final state, so each point's RAMBO weight is its own.
#[test]
fn flat_map_lanes_are_the_scalar_values() {
    let c = case(
        "generate e+ e- > t t~ g",
        &format!("{JET_CUTS}  False = fixed_ren_scale\n  3 = dynamical_scale_choice\n"),
    );
    let setup = Setup {
        running: true,
        multichannel: false,
    };
    let amps = bounds(&c);
    assert!(matches!(
        integrand(&c, &amps, LaneWidth::Four, setup).sampler,
        Sampler::Flat(_)
    ));
    check_widths(&c, setup, 30, "flat map");
}

/// A pairing-weighted chain: its terms are taken lane by lane through the
/// scalar copy inside the pack.
#[test]
fn a_pairing_weighted_matrix_element_is_the_scalar_value_lane_by_lane() {
    let c = case(
        "generate g g > z u u~, z > u u~",
        "  F = cut_decays\n  20.0 = ptj\n  1.5 = etaj\n  0.4 = drjj\n  4 = maxjetflavor\n",
    );
    let setup = Setup {
        running: false,
        multichannel: true,
    };
    assert!(!route(&c, setup).2, "pairing-weighted");
    assert_exercised(&check_case::<4>(&c, setup, 2), "pairing-weighted");
}

/// Marked lines: each point's vetoed matrix element through the scalar copy.
/// Every diagram carries the `Z`, so where the radiative return puts it on its
/// pole the veto zeroes points that passed the cuts: the census counts a
/// passing point as nonzero only by its own value.
#[test]
fn an_onshell_vetoed_matrix_element_is_the_scalar_value_lane_by_lane() {
    let c = case(
        "generate e+ e- > vm vm~ a $ z",
        "  10.0 = pta\n  2.0 = etaa\n",
    );
    assert!(c.vetoes.iter().any(Option::is_some), "a marked line");
    // The flat map: the multichannel map's Breit–Wigner puts nearly every
    // point on the pole.
    let setup = Setup {
        running: false,
        multichannel: false,
    };
    assert!(!route(&c, setup).2);
    let seen = check_case::<4>(&c, setup, 30);
    assert_exercised(&seen, "vetoed");
    assert!(
        seen.zero_passing > 20,
        "too few vetoed passing points: {seen:?}"
    );
}

const ZEV_VETO: &str = "generate u d~ > z e+ ve $ w+, z > e+ e-";

/// The scalar flat-map value of `c` at each of `points`.
fn flat_values(c: &Case, points: &[Vec<f64>]) -> Vec<f64> {
    let amps = bounds(c);
    let setup = Setup {
        running: false,
        multichannel: false,
    };
    let integ = integrand(c, &amps, LaneWidth::One, setup);
    points.iter().map(|u| integ.value(u)).collect()
}

fn flat_points(c: &Case, n: usize, seed: u64) -> Vec<Vec<f64>> {
    let amps = bounds(c);
    let setup = Setup {
        running: false,
        multichannel: false,
    };
    let ndim = integrand(c, &amps, LaneWidth::One, setup).point_ndim();
    let mut stream = SubStream::from_stream(seed, 11);
    (0..n).map(|_| stream.uniforms::<f64>(ndim)).collect()
}

/// A pairing-weighted chain with marked lines: each point's weight and matrix
/// element, both vetoed, through the scalar copies.
#[test]
fn a_vetoed_pairing_weighted_matrix_element_is_the_scalar_value_lane_by_lane() {
    let c = case(
        ZEV_VETO,
        "  F = cut_decays\n  20.0 = ptl\n  1.5 = etal\n  0.4 = drll\n",
    );
    assert!(c.cuts.is_pairing_weighted());
    let veto = c.vetoes[0].as_ref().expect("a marked line");
    assert_eq!(veto.pairings().len(), 2);
    let setup = Setup {
        running: false,
        multichannel: true,
    };
    assert!(!route(&c, setup).2);
    assert_exercised(&check_case::<4>(&c, setup, 2), "vetoed, pairing-weighted");
}

/// A vetoed card's `cut_decays = F` value is a share of its unfiltered one, all
/// of it wherever `cut_decays = T`, which no decay product is exempt from and
/// which weighs nothing, accepts the point.
#[test]
fn a_vetoed_pairing_weighted_value_is_a_share_of_the_unweighted_one() {
    let cuts = |f: &str| format!("  {f} = cut_decays\n  20.0 = ptl\n  1.5 = etal\n");
    let exempt = case(ZEV_VETO, &cuts("F"));
    let strict = case(ZEV_VETO, &cuts("T"));
    let open = case(
        ZEV_VETO,
        "  T = cut_decays\n  0.0 = ptl\n  -1.0 = etal\n  0.0 = drll\n",
    );
    assert!(exempt.cuts.is_pairing_weighted());
    assert!(!strict.cuts.is_pairing_weighted() && strict.pairings.is_empty());
    let points = flat_points(&exempt, 6_000, 0xC105_ED);
    let values = [&exempt, &strict, &open].map(|c| flat_values(c, &points));
    let (mut accepted, mut shared) = (0, 0);
    for i in 0..points.len() {
        let [f, t, whole] = [values[0][i], values[1][i], values[2][i]];
        if t != 0.0 {
            accepted += 1;
            assert_rel(f, t, 1e-12, format_args!("point {i}"));
        }
        if f != 0.0 {
            assert!((0.0..=whole * (1.0 + 1e-12)).contains(&f), "{f} of {whole}");
            shared += usize::from(f < whole * (1.0 - 1e-6));
        }
    }
    eprintln!("{accepted} accepted by every filter, {shared} by some");
    assert!(accepted > 200 && shared > 200, "{accepted}, {shared}");
}

/// That share is `Σ_p Θ_p |M'_p|² / Σ_q |M'_q|²`, each `|M'_p|²` read here from a
/// veto built on pairing `p`'s diagrams alone: in the value, in the record
/// [`FixedBeamIntegrand::select_event`] draws, and whichever of the veto and the
/// pairings the integrand is given first.
#[test]
fn a_vetoed_pairing_weighted_share_is_the_vetoed_pairing_amplitudes() {
    use crate::diagrams::LineLists;
    use crate::onshell::{BwWindow, OnShellVeto};
    use crate::pairing::pairing_sets;
    let exempt = case(
        ZEV_VETO,
        "  F = cut_decays\n  20.0 = ptl\n  1.5 = etal\n  0.0 = drll\n",
    );
    let open = case(
        ZEV_VETO,
        "  T = cut_decays\n  0.0 = ptl\n  -1.0 = etal\n  0.0 = drll\n",
    );
    let c = &exempt;
    let split = pairing_sets(&c.sets[0], &c.cuts, &c.evaluated)
        .expect("pairing-weighted")
        .expect("every exemption has a filter");
    let parts: Vec<(u64, AmplitudeEvaluator, OnShellVeto)> = split
        .bits
        .iter()
        .zip(&split.sets)
        .map(|(&bit, set)| {
            let eval = compile_class(set, &c.m, &c.evaluated).unwrap();
            let window = BwWindow::from_run_card(&c.card);
            let veto = OnShellVeto::new(set, &eval, &LineLists::core(&[24]), &c.evaluated, window)
                .unwrap();
            (bit, eval, veto.expect("a W+ line"))
        })
        .collect();
    let m2 = |eval: &AmplitudeEvaluator, ext: &[V]| {
        let bound = BoundAmplitude::<f64>::bind(eval, &c.evaluated);
        bound.eval_m2(ext, &mut bound.scratch_space())
    };
    let amps = bounds(c);
    let setup = Setup {
        running: false,
        multichannel: false,
    };
    let veto_first = integrand(c, &amps, LaneWidth::One, setup);
    let mut pairings_first = FixedBeamIntegrand::new(
        amps.iter().collect(),
        &c.cuts,
        c.initial,
        c.masses.clone(),
        c.avg,
    );
    pairings_first.use_pairing_weights(&c.pairings, &c.evaluated);
    pairings_first.use_onshell_veto(&c.vetoes, &c.evaluated);

    let points = flat_points(c, 6_000, 0x5_4A6E);
    let whole = flat_values(&open, &points);
    let (mut worst, mut moved, mut momenta) = (0.0f64, 0usize, Vec::new());
    for (i, u) in points.iter().enumerate() {
        let value = veto_first.event_in_channel(0, u, &mut momenta);
        assert_eq!(value, pairings_first.value(u), "point {i}");
        if value == 0.0 {
            continue;
        }
        let ext = veto_first.externals(&momenta);
        let passed = c.cuts.pass_pairings(&ext);
        // `[vetoed, unvetoed]` share of the pairings that pass.
        let share = [true, false].map(|vetoed| {
            let squares = parts
                .iter()
                .map(|(_, eval, veto)| match veto.pattern(&ext) {
                    pattern if vetoed && pattern != 0 => veto
                        .amplitude(pattern)
                        .map_or(0.0, |(part, _)| m2(part, &ext)),
                    _ => m2(eval, &ext),
                });
            crate::pairing::kept_share(&squares.collect::<Vec<_>>(), &split.bits, passed)
        });
        let record = veto_first
            .select_event(&momenta, 0, u, [0.5; SELECT_EVENT_DRAWS])
            .expect("a record");
        worst = worst.max((value / whole[i] - share[0]).abs());
        worst = worst.max((record.pairing_weight - share[0]).abs());
        moved += usize::from((share[0] - share[1]).abs() > 1e-3);
    }
    eprintln!("worst {worst:.2e}; {moved} shares moved by the veto");
    assert!(worst < 1e-10, "{worst:.2e}");
    assert!(moved > 100, "{moved}");
}

/// A vetoed card's `cut_decays = F` cross section tends to the card's without its
/// `$` as the veto's window closes, in proportion to the window: over one set of
/// points, `σ(0) − σ(c)` for a window of `c` widths, and each point's value is
/// the unvetoed one from some window on.
///
/// The window here is the veto's alone. A card's `bwcutoff` also sets which
/// phase space a decay's own line is taken over.
#[test]
fn a_vetoed_pairing_weighted_cross_section_tends_to_the_unvetoed_one() {
    let cuts = "  F = cut_decays\n  20.0 = ptl\n  1.5 = etal\n  0.4 = drll\n";
    let mut c = case(ZEV_VETO, cuts);
    let proc_card = parse_proc_card(ZEV_VETO, &ParsingOptions::default()).unwrap();
    let lists = forbidden_onshell_lists(&proc_card, &c.m).unwrap();
    let setup = Setup {
        running: false,
        multichannel: true,
    };
    let points: Vec<(usize, Vec<f64>)> = {
        let amps = bounds(&c);
        let integ = integrand(&c, &amps, LaneWidth::One, setup);
        let mut stream = SubStream::from_stream(0x0FF_5E1, 3);
        (0..integ.channel_count())
            .flat_map(|k| (0..3_000).map(move |_| k))
            .map(|k| (k, stream.uniforms::<f64>(integ.point_ndim())))
            .collect()
    };
    // Every window on the unvetoed card's map, whose channel weights its own
    // survey chose.
    c.vetoes.clear();
    let values = |vetoes: &[Option<OnShellVeto>]| -> Vec<f64> {
        let amps = bounds(&c);
        let mut integ = integrand(&c, &amps, LaneWidth::One, setup);
        integ.use_onshell_veto(vetoes, &c.evaluated);
        points
            .iter()
            .map(|(k, u)| integ.value_in_channel(*k, u))
            .collect()
    };
    let unvetoed = values(&[]);
    let sigma0: f64 = unvetoed.iter().sum();
    let (mut lost, mut moved) = (Vec::new(), Vec::new());
    for bwcutoff in [15.0, 0.4, 0.2, 0.1, 0.05] {
        let window = RunCard::parse(&format!("  {bwcutoff} = bwcutoff\n")).unwrap();
        let vetoes = subprocess_vetoes(&c.sets, &c.evals, &lists, &c.evaluated, &window).unwrap();
        let vetoes =
            with_pairing_vetoes(vetoes, &c.sets, &c.pairings, &c.cuts, &lists, &c.evaluated)
                .unwrap();
        let vetoed = values(&vetoes);
        let n = vetoed.iter().zip(&unvetoed).filter(|(a, b)| a != b).count();
        let share = 1.0 - vetoed.iter().sum::<f64>() / sigma0;
        eprintln!("window {bwcutoff} widths: 1 - sigma/sigma0 = {share:.5}, {n} points moved");
        lost.push(share);
        moved.push(n);
    }
    assert!(moved.is_sorted_by(|a, b| a > b), "{moved:?}");
    assert!(lost[0] > 0.9, "{lost:?}");
    for (pair, c) in lost[1..].windows(2).zip([0.4f64, 0.2, 0.1]) {
        let line = (2.0 * c).atan() / c.atan();
        assert!((pair[0] / pair[1] / line - 1.0).abs() < 0.15, "{lost:?}");
    }
    assert!(lost[4] < 0.08, "{lost:?}");
}

/// Every lane of every rotation of a pack is the same point's value
/// ([`lane_values_by_point`]), and that value is the scalar one.
#[test]
fn a_points_value_does_not_depend_on_its_lane() {
    for scale in [
        "  3 = dynamical_scale_choice\n",
        "  -1 = dynamical_scale_choice\n",
    ] {
        let c = ee_uuxg(scale);
        let amps = bounds(&c);
        let scalar = integrand(&c, &amps, LaneWidth::One, MULTI_RUNNING);
        let lanes = integrand(&c, &amps, LaneWidth::Four, MULTI_RUNNING);
        let mut stream = SubStream::from_stream(0x1A_4E5, 3);
        let mut carrying = 0;
        for i in 0..40 {
            let channel = i % lanes.channel_count();
            let points: [Vec<f64>; 4] =
                std::array::from_fn(|_| stream.uniforms::<f64>(lanes.point_ndim()));
            for (p, (value, shares)) in lane_values_by_point(&lanes, channel, &points)
                .into_iter()
                .enumerate()
            {
                let mut want_shares = vec![0.0; scalar.share_count()];
                let want = scalar.value_in_channel_shared(channel, &points[p], &mut want_shares);
                assert_rel(value, want, VALUE_REL, format_args!("{scale:?} point {p}"));
                assert_all_rel(
                    &shares,
                    &want_shares,
                    VALUE_REL,
                    format_args!("{scale:?} point {p}"),
                );
                carrying += usize::from(want != 0.0);
            }
        }
        assert!(carrying > 10, "{scale:?}: {carrying} carrying points");
    }
}

/// An integration at four lanes is itself bit for bit at any pool size, and
/// agrees with the one-lane integration to the vector routines' propagated
/// error: every point counted alike, each σ and error within [`RUN_REL`].
#[test]
fn an_integration_at_four_lanes_is_the_scalar_one_at_any_thread_count() {
    let c = ee_uuxg("  3 = dynamical_scale_choice\n");
    let run = |width: LaneWidth, threads: usize| {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .expect("pool")
            .install(|| {
                let amps = bounds(&c);
                let mut integ = integrand(&c, &amps, width, MULTI_RUNNING);
                let (per_channel, total, _) = integ.adapt_grids_budget(
                    Budget::Fixed {
                        neval: 1_501,
                        niter: 3,
                    },
                    BlockAllocation::Neyman,
                    19,
                    &StopSignal::default(),
                );
                (per_channel, total, integ.census())
            })
    };
    let bits = |r: &(Vec<ChannelIntegration>, VegasResult, _)| format!("{:?} {:?}", r.0, r.1);
    let scalar = run(LaneWidth::One, 1);
    assert!(scalar.2.nonzero > 0, "{:?}", scalar.2);
    let scalar_threads = run(LaneWidth::One, 4);
    assert_eq!(bits(&scalar_threads), bits(&scalar));
    assert_eq!(scalar_threads.2, scalar.2);
    // Four lanes are deterministic in themselves: any thread count, the same bits.
    let lanes = run(LaneWidth::Four, 1);
    let lanes_threads = run(LaneWidth::Four, 4);
    assert_eq!(bits(&lanes_threads), bits(&lanes), "four lanes, 4 threads");
    assert_eq!(lanes_threads.2, lanes.2);
    // Against the scalar run they agree to the vector routines' error carried
    // through three adapted iterations, with every point landing as it did.
    assert_eq!(lanes.2, scalar.2, "census");
    for (c, (l, s)) in lanes.0.iter().zip(&scalar.0).enumerate() {
        assert_eq!(l.neval, s.neval, "channel {c}: points");
        assert_rel(
            l.result.integral,
            s.result.integral,
            RUN_REL,
            format_args!("channel {c}: σ"),
        );
        assert_rel(
            l.result.std_dev,
            s.result.std_dev,
            RUN_REL,
            format_args!("channel {c}: error"),
        );
    }
    assert_rel(lanes.1.integral, scalar.1.integral, RUN_REL, "σ");
    assert_rel(lanes.1.std_dev, scalar.1.std_dev, RUN_REL, "error");
}

/// A window's size moves no bit: the same points as one window of several
/// packs and as windows of one pack each give the same values, shares, census
/// and kept fault, on twin integrands.
#[test]
fn a_points_value_does_not_depend_on_its_window() {
    let c = ee_uuxg("  3 = dynamical_scale_choice\n");
    let amps = bounds(&c);
    let mut whole = integrand(&c, &amps, LaneWidth::Four, MULTI_RUNNING);
    let mut packed = integrand(&c, &amps, LaneWidth::Four, MULTI_RUNNING);
    let n_shares = whole.share_count();
    let windows = point_windows::<4>(&whole, 6, 0x3D_17);
    let mut carrying = 0;
    for w in &windows {
        let u = lanes_of(w);
        let packs = w.packs();
        let d = u.len() / packs;
        let mut out = vec![[f64::NAN; 4]; packs];
        let mut shares = vec![[0.0; 4]; packs * n_shares];
        ChannelIntegrand::value_in_channel_shared_lanes(
            &whole,
            w.channel,
            &u,
            w.live,
            &mut shares,
            &mut out,
        );
        for p in 0..packs {
            let mut one = [[f64::NAN; 4]];
            let mut one_shares = vec![[0.0; 4]; n_shares];
            ChannelIntegrand::value_in_channel_shared_lanes(
                &packed,
                w.channel,
                &u[p * d..(p + 1) * d],
                (w.live - p * 4).min(4),
                &mut one_shares,
                &mut one,
            );
            for k in 0..(w.live - p * 4).min(4) {
                assert_eq!(
                    one[0][k].to_bits(),
                    out[p][k].to_bits(),
                    "pack {p}, lane {k}"
                );
                for j in 0..n_shares {
                    assert_eq!(
                        one_shares[j][k].to_bits(),
                        shares[p * n_shares + j][k].to_bits(),
                        "pack {p}, lane {k}, share {j}"
                    );
                }
                carrying += usize::from(out[p][k] != 0.0);
            }
        }
    }
    assert!(carrying > 30, "{carrying} carrying points");
    assert_eq!(whole.census(), packed.census());
    assert_eq!(whole.fault(), packed.fault());
}

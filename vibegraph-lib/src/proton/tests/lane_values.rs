//! A window of lane packs against the scalar path, point by point and bit for
//! bit, on every route a point takes: constant scales, a closed-form scale with
//! a running coupling read off a tabulation, a clustered scale (the gathered
//! route), and a pairing-weighted group evaluated lane by lane inside the pack.
//!
//! Each check holds the windowed evaluation against the scalar one at the same
//! points, on a second integrand built the same way, so the census and the kept
//! fault of one are compared with the other's rather than read off one
//! integrand twice. Windows whose tails are padding check that padding applies
//! no side effect; packs that mix carrying and zero points check that a dead
//! lane's kinematics never reach the pack's arithmetic as anything but a live
//! lane's; windows whose passing points are regrouped across packs check that
//! each point's second-stage value returns to that point.
//!
//! What it cannot see: a lane path that is not taken. Each check asserts the
//! integrand was set to its width, which `value_lanes` refuses to run without,
//! and that the points exercise what the check claims (carrying lanes beside
//! zero ones; a gathered group that carried weight).

use super::*;
use crate::lane_close::{assert_all_rel, assert_rel, assert_rel_scaled};
use crate::phasespace::maps::TauMap;
use crate::unweight::lane_values_by_point;
use crate::vegas::LaneWidth;

/// Lane against scalar, relative, on a point's integrand value and each
/// group's share: the scales, PDFs, couplings and phase space reach it through
/// the vector `exp`/`ln`/`powf`. Largest difference measured: 4.7e-11 (the
/// `l⁺ l⁻ j` cards, which reach high `ŝ`), 2.2e-11 (a drawn group off the bucket
/// path), 8e-13 (pairing-weighted groups). A wrong lane, point, flavor or group
/// differs at order one; an error below this bound, or a systematic shift under it, passes.
const VALUE_REL: f64 = 1e-9;
/// Lane against scalar on a point's value, and on each share relative to that
/// value, where the points reach high `ŝ`. A share that cancels strongly there is
/// ill-conditioned: one rounding unit on a coordinate moves it by up to 1.5e-8 of
/// itself, and the lanes differ from the scalar path by as much. What enters σ, and
/// the draw of a label, is a share's part of its point's value. Largest difference
/// measured on that scale: 4.6e-10. The limit leaves a factor of 20 for another
/// libm. A wrong share below 1e-8 of its point's value passes.
const POINT_REL: f64 = 1e-8;
/// A three-iteration integration at four lanes against the scalar one,
/// relative, on each channel's and the total σ and error. Largest difference
/// measured: 9.4e-15. A point that landed elsewhere (a flipped cut or bin)
/// moves σ by far more; a drift below this bound passes.
const RUN_REL: f64 = 1e-12;

fn closed_form_llj_card() -> RunCard {
    RunCard::parse(
        "  1 = lpp1\n  1 = lpp2\n  6500.0 = ebeam1\n  6500.0 = ebeam2\n\
         \x20 lhapdf = pdlabel\n  247000 = lhaid\n  3 = dynamical_scale_choice\n\
         \x20 False = fixed_ren_scale\n  False = fixed_fac_scale1\n\
         \x20 False = fixed_fac_scale2\n\
         \x20 20.0 = ptj\n  10.0 = ptl\n  5.0 = etaj\n  2.5 = etal\n\
         \x20 0.4 = drll\n  0.4 = drjl\n  50.0 = mmll\n  4 = maxjetflavor\n",
    )
    .expect("closed-form run card")
}

fn clustered_llj_card() -> RunCard {
    RunCard::parse(
        "  1 = lpp1\n  1 = lpp2\n  6500.0 = ebeam1\n  6500.0 = ebeam2\n\
         \x20 lhapdf = pdlabel\n  247000 = lhaid\n  -1 = dynamical_scale_choice\n\
         \x20 False = fixed_ren_scale\n  False = fixed_fac_scale1\n\
         \x20 False = fixed_fac_scale2\n\
         \x20 20.0 = ptj\n  10.0 = ptl\n  5.0 = etaj\n  2.5 = etal\n\
         \x20 0.4 = drll\n  0.4 = drjl\n  50.0 = mmll\n  4 = maxjetflavor\n",
    )
    .expect("clustered run card")
}

fn width<const N: usize>() -> LaneWidth {
    LaneWidth::from_lanes(N).expect("a supported width")
}

/// The packs of `N` in a window the checks hand the integrand.
const WINDOW_PACKS: usize = 5;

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
    integ: &ProtonIntegrand<'_>,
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
    /// Where each point draws a group: points whose matrix element was
    /// evaluated in a group's bucket, points that evaluated their own, windows
    /// with two or more buckets of different sizes, and bucket packs short of
    /// `N` points.
    bucketed: usize,
    unbucketed: usize,
    mixed_bucket_windows: usize,
    padded_buckets: usize,
    /// Windows holding both bucketed points and points off the buckets.
    both_routes: usize,
}

/// What a share's difference is measured against.
#[derive(Clone, Copy, PartialEq)]
enum ShareLimit {
    /// [`VALUE_REL`] of the share, and of the point's value.
    OfTheShare,
    /// [`POINT_REL`] of the point's value.
    OfThePoint,
}

/// The windowed values (plain and shared) of every window against the scalar
/// path on `scalar`, a twin of `lanes`, with each one's census and kept fault.
fn check<const N: usize>(
    scalar: &mut ProtonIntegrand<'_>,
    lanes: &mut ProtonIntegrand<'_>,
    evaluated: &EvaluatedModel,
    windows: &[Window<N>],
    limit: ShareLimit,
) -> Seen
where
    Lanes<N>: SupportedLanes<N>,
{
    lanes.set_lane_width(width::<N>(), evaluated);
    assert_eq!(ChannelIntegrand::lane_width(&*lanes).lanes(), N);
    scalar.clear_census();
    lanes.clear_census();
    let tally = &lanes.bucket_tally;
    let taken = |a: &AtomicUsize| a.swap(0, Ordering::Relaxed);
    for a in [
        &tally.bucketed,
        &tally.unbucketed,
        &tally.mixed_windows,
        &tally.padded_packs,
        &tally.both_routes,
    ] {
        taken(a);
    }
    let value_rel = match limit {
        ShareLimit::OfTheShare => VALUE_REL,
        ShareLimit::OfThePoint => POINT_REL,
    };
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
                    value_rel,
                    format_args!(
                        "channel {}, point {i} of {} (shared: {shared})",
                        w.channel, w.live
                    ),
                );
                for (s, &v) in want_shares.iter().enumerate() {
                    let got = shares[p * n_shares + s][k];
                    let what = format_args!("channel {}, point {i}, share {s}", w.channel);
                    match limit {
                        ShareLimit::OfTheShare => assert_rel(got, v, VALUE_REL, what),
                        ShareLimit::OfThePoint => assert_rel_scaled(got, v, POINT_REL, want, what),
                    }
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
    let tally = &lanes.bucket_tally;
    seen.bucketed = taken(&tally.bucketed);
    seen.unbucketed = taken(&tally.unbucketed);
    seen.mixed_bucket_windows = taken(&tally.mixed_windows);
    seen.padded_buckets = taken(&tally.padded_packs);
    seen.both_routes = taken(&tally.both_routes);
    seen
}

/// Two integrands of `LLJ` under `card`, built alike.
fn llj_twins<'a>(
    groups: &'a FlavorGroups,
    amps: &'a [BoundAmplitude<'a, f64>],
    evaluated: &'a EvaluatedModel,
    m: &UFOModel,
    pdf: &'a PdfMember,
    info: &AlphaSInfo,
    card: &RunCard,
) -> [ProtonIntegrand<'a>; 2] {
    std::array::from_fn(|_| {
        let mut integ =
            ProtonIntegrand::new(groups, amps, evaluated, pdf, BEAMS, MU_F).expect("integrand");
        integ
            .use_run_card_scales(m, evaluated, card, Some(info))
            .expect("the prescription compiles");
        integ
    })
}

fn check_llj_card<const N: usize>(card: &RunCard) -> Seen
where
    Lanes<N>: SupportedLanes<N>,
{
    let m = model();
    let evaluated = EvaluatedModel::from_model(m.clone());
    let groups = derive_flavor_groups(enumerate(LLJ, &m), &m, &evaluated, card).expect("groups");
    let amps = bind_all(&groups, &evaluated);
    let pdf = probe_pdf();
    let info = probe_alpha_s();
    let [mut scalar, mut lanes] = llj_twins(&groups, &amps, &evaluated, &m, &pdf, &info, card);
    let points = point_windows::<N>(&scalar, 10, 0x1A_7E5);
    check(
        &mut scalar,
        &mut lanes,
        &evaluated,
        &points,
        ShareLimit::OfTheShare,
    )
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

/// [`assert_exercised`], and the group buckets of a card that draws a group
/// per point: points evaluated in buckets, a window holding buckets of two or
/// more groups at different sizes, and a bucket whose last pack is padded.
fn assert_bucketed(seen: &Seen, what: &str) {
    assert_exercised(seen, what);
    assert!(
        seen.bucketed > 50,
        "{what}: too few bucketed points: {seen:?}"
    );
    assert!(
        seen.mixed_bucket_windows > 0,
        "{what}: no window held buckets of several groups at different sizes: {seen:?}"
    );
    assert!(
        seen.padded_buckets > 0,
        "{what}: no bucket's last pack was padded: {seen:?}"
    );
}

#[test]
fn constant_scale_lanes_are_the_scalar_values() {
    assert_exercised(&check_llj_card::<2>(&llj_card()), "N = 2");
    assert_exercised(&check_llj_card::<4>(&llj_card()), "N = 4");
    assert_exercised(&check_llj_card::<8>(&llj_card()), "N = 8");
}

#[test]
fn closed_form_scale_lanes_are_the_scalar_values() {
    let card = closed_form_llj_card();
    assert_exercised(&check_llj_card::<2>(&card), "N = 2");
    assert_exercised(&check_llj_card::<4>(&card), "N = 4");
    assert_exercised(&check_llj_card::<8>(&card), "N = 8");
}

#[test]
fn clustered_scale_lanes_are_the_scalar_values() {
    let card = clustered_llj_card();
    assert_bucketed(&check_llj_card::<4>(&card), "N = 4");
    assert_bucketed(&check_llj_card::<8>(&card), "N = 8");
}

#[test]
fn matched_lanes_are_the_scalar_values() {
    assert_bucketed(&check_llj_card::<4>(&matched_llj_card()), "N = 4");
}

/// [`probe_pdf`] with every flavour's density exactly zero at `x ≥ 0.1`: the
/// interpolation there reads zero nodes only. A point at a larger momentum
/// fraction passes the cuts and comes to zero.
fn zero_above_pdf() -> PdfMember {
    let flavors = vec![-4, -3, -2, -1, 1, 2, 3, 4, 21];
    let x = vec![1e-7, 1e-3, 1e-2, 5e-2, 0.1, 1.0];
    let q2 = vec![1.0, 1e8];
    let mut xf = Vec::new();
    for &xi in &x {
        for iq in 0..q2.len() {
            for ifl in 0..flavors.len() {
                let v = 0.01 * (ifl + 1) as f64 * (1.0 + 0.5 * iq as f64);
                xf.push(if xi < 5e-2 { v } else { 0.0 });
            }
        }
    }
    PdfMember::from_subgrids(vec![SubGrid { x, q2, flavors, xf }])
}

/// Passing points of zero shape beside passing points that carry weight: the
/// census counts a passing point as nonzero only by its own shape, so a replay
/// that read another passing point's shape moves the count here, where every
/// passing point carrying weight would hide it.
#[test]
fn a_zero_shape_passing_point_is_counted_as_zero() {
    let m = model();
    let evaluated = EvaluatedModel::from_model(m.clone());
    let card = llj_card();
    let groups = derive_flavor_groups(enumerate(LLJ, &m), &m, &evaluated, &card).expect("groups");
    let amps = bind_all(&groups, &evaluated);
    let pdf = zero_above_pdf();
    let info = probe_alpha_s();
    let [mut scalar, mut lanes] = llj_twins(&groups, &amps, &evaluated, &m, &pdf, &info, &card);
    let windows = point_windows::<4>(&scalar, 20, 0x2E_A0);
    let seen = check(
        &mut scalar,
        &mut lanes,
        &evaluated,
        &windows,
        ShareLimit::OfTheShare,
    );
    assert_exercised(&seen, "zero-shape passing");
    assert!(
        seen.zero_passing > 20,
        "too few passing points of zero shape: {seen:?}"
    );
}

/// A pairing-weighted, mirrored group between unequal beams: its terms are
/// taken lane by lane through the scalar copy inside the pack, and each
/// ordering is cut on its own exchanged event.
#[test]
fn a_pairing_weighted_group_is_the_scalar_value_lane_by_lane() {
    let seen = check_pairing_process(
        PAIRING,
        "",
        4,
        TauMap::InverseSquare,
        ShareLimit::OfTheShare,
    );
    assert_exercised(&seen, "pairing-weighted");
}

/// The pairing-weighted process beside one without pairing ambiguity
/// (`z > e+ e-`), under a clustered scale: the pairing-weighted groups are
/// off the single-evaluation path, so a point that draws one evaluates its
/// own matrix element in its scalar term, beside points whose group is
/// evaluated in a bucket.
#[test]
fn a_drawn_group_off_the_bucket_path_is_the_scalar_value() {
    let seen = check_pairing_process(
        PAIRING_BESIDE_LEPTONS,
        CLUSTERED,
        12,
        TauMap::InverseSquare,
        ShareLimit::OfTheShare,
    );
    assert_exercised(&seen, "pairing-weighted, clustered");
    assert!(
        seen.unbucketed > 50 && seen.bucketed > 20 && seen.both_routes > 0,
        "no window mixed bucketed points with points off the bucket path: {seen:?}"
    );
}

/// The pairing-weighted groups of the two checks above on the logarithmic τ map,
/// which reaches higher `ŝ` and is the map a run of three legs takes.
#[test]
fn a_pairing_weighted_share_at_high_shat_is_the_scalar_one_to_its_points_value() {
    for (process, scales, per_channel) in
        [(PAIRING, "", 4), (PAIRING_BESIDE_LEPTONS, CLUSTERED, 12)]
    {
        let seen = check_pairing_process(
            process,
            scales,
            per_channel,
            TauMap::Log,
            ShareLimit::OfThePoint,
        );
        assert_exercised(&seen, process);
    }
}

const PAIRING: &str = "define q = d d~\ngenerate q q > z u u~, z > u u~";
const PAIRING_BESIDE_LEPTONS: &str =
    "define q = d d~\ngenerate q q > z u u~, z > u u~\nadd process q q > z u u~, z > e+ e-";
const CLUSTERED: &str = "  -1 = dynamical_scale_choice\n  False = fixed_ren_scale\n  \
                         False = fixed_fac_scale1\n  False = fixed_fac_scale2\n";

/// The processes `proc_card` generates between unequal beams, whose groups include
/// pairing-weighted ones, under the run card's cuts plus `scales` (none: the fixed
/// scale), checked at `N = 4` on the points `tau` draws.
///
/// [`ShareLimit::OfTheShare`] holds for the points of the inverse-square map, which
/// stay near the lower end of `ŝ`. At high `ŝ` a share that cancels strongly is
/// ill-conditioned, and is read against its point's value.
fn check_pairing_process(
    proc_card: &str,
    scales: &str,
    per_channel: usize,
    tau: TauMap,
    limit: ShareLimit,
) -> Seen {
    let m = model();
    let evaluated = EvaluatedModel::from_model(m.clone());
    let card = RunCard::parse(&format!(
        "  1 = lpp1\n  1 = lpp2\n  F = cut_decays\n  20.0 = ptj\n  1.5 = etaj\n  \
         0.4 = drjj\n  4 = maxjetflavor\n{scales}"
    ))
    .expect("run card");
    let proc_card = parse_proc_card(proc_card, &ParsingOptions::default()).expect("proc card");
    let sets = generate_from_proc_card(&proc_card, &m).expect("enumeration");
    let groups = derive_flavor_groups(sets, &m, &evaluated, &card).expect("flavour groups");
    assert!(groups.groups().iter().any(|g| g.pairing_split().is_some()));
    let pdf = beam_asymmetric_pdf();
    let info = probe_alpha_s();
    let amps = bind_all(&groups, &evaluated);
    let [mut scalar, mut lanes] = std::array::from_fn(|_| {
        let mut integ = ProtonIntegrand::new_with_maps(
            &groups,
            &amps,
            &evaluated,
            &pdf,
            ProtonBeams::new(6500.0, 4000.0),
            MU_F,
            MapOptions {
                tau: Some(tau),
                ..MapOptions::default()
            },
        )
        .expect("integrand");
        if !scales.is_empty() {
            integ
                .use_run_card_scales(&m, &evaluated, &card, Some(&info))
                .expect("the prescription compiles");
        }
        integ
    });
    let points = point_windows::<4>(&scalar, per_channel, 0x9A_12E);
    check(&mut scalar, &mut lanes, &evaluated, &points, limit)
}

/// Every lane of every rotation of a pack is the same point's value
/// ([`lane_values_by_point`]), and that value is the scalar one.
#[test]
fn a_points_value_does_not_depend_on_its_lane() {
    let m = model();
    let evaluated = EvaluatedModel::from_model(m.clone());
    let card = closed_form_llj_card();
    let groups = derive_flavor_groups(enumerate(LLJ, &m), &m, &evaluated, &card).expect("groups");
    let amps = bind_all(&groups, &evaluated);
    let pdf = probe_pdf();
    let info = probe_alpha_s();
    let [scalar, mut lanes] = llj_twins(&groups, &amps, &evaluated, &m, &pdf, &info, &card);
    lanes.set_lane_width(LaneWidth::Four, &evaluated);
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
            assert_rel(value, want, VALUE_REL, format_args!("point {p}"));
            assert_all_rel(&shares, &want_shares, VALUE_REL, format_args!("point {p}"));
            carrying += usize::from(want != 0.0);
        }
    }
    assert!(carrying > 10, "{carrying} carrying points");
}

/// An integration at four lanes is itself bit for bit at any pool size, and
/// agrees with the one-lane integration to the vector routines' propagated
/// error: every point counted alike, each σ and error within [`RUN_REL`].
#[test]
fn an_integration_at_four_lanes_is_the_scalar_one_at_any_thread_count() {
    let m = model();
    let evaluated = EvaluatedModel::from_model(m.clone());
    let card = closed_form_llj_card();
    let groups = derive_flavor_groups(enumerate(LLJ, &m), &m, &evaluated, &card).expect("groups");
    let amps = bind_all(&groups, &evaluated);
    let pdf = probe_pdf();
    let info = probe_alpha_s();
    let run = |width: LaneWidth, threads: usize| {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .expect("pool")
            .install(|| {
                let [mut integ, _] = llj_twins(&groups, &amps, &evaluated, &m, &pdf, &info, &card);
                integ.set_lane_width(width, &evaluated);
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
    let m = model();
    let evaluated = EvaluatedModel::from_model(m.clone());
    let card = closed_form_llj_card();
    let groups = derive_flavor_groups(enumerate(LLJ, &m), &m, &evaluated, &card).expect("groups");
    let amps = bind_all(&groups, &evaluated);
    let pdf = probe_pdf();
    let info = probe_alpha_s();
    let [mut whole, mut packed] = llj_twins(&groups, &amps, &evaluated, &m, &pdf, &info, &card);
    whole.set_lane_width(LaneWidth::Four, &evaluated);
    packed.set_lane_width(LaneWidth::Four, &evaluated);
    let n_shares = whole.share_count();
    let windows = point_windows::<4>(&whole, 10, 0x3D_17);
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

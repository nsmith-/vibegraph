//! A lane group's values against the scalar path, lane by lane and bit for bit,
//! on every route a point takes: constant scales, a closed-form scale with a
//! running coupling read off a tabulation, a clustered scale (the gathered
//! route), and a pairing-weighted group evaluated lane by lane inside the pack.
//!
//! Each check holds the packed evaluation against the scalar one at the same
//! points, on a second integrand built the same way, so the census and the kept
//! fault of one are compared with the other's rather than read off one
//! integrand twice. Groups whose tails are padding check that padding applies
//! no side effect; packs that mix carrying and zero lanes check that a dead
//! lane's kinematics never reach the pack's arithmetic as anything but a live
//! lane's.
//!
//! What it cannot see: a lane path that is not taken. Each check asserts the
//! integrand was set to its width, which `value_lanes` refuses to run without,
//! and that the points exercise what the check claims (carrying lanes beside
//! zero ones; a gathered group that carried weight).

use super::*;
use crate::unweight::lane_values_by_point;
use crate::vegas::LaneWidth;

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

/// Each group of `N` points of one channel, the last of every channel's groups
/// padded after `live` of them, as the driver pads a block's tail.
struct Group<const N: usize> {
    channel: usize,
    live: usize,
    points: Vec<Vec<f64>>,
}

fn point_groups<const N: usize>(
    integ: &ProtonIntegrand<'_>,
    per_channel: usize,
    seed: u64,
) -> Vec<Group<N>> {
    let mut stream = SubStream::from_stream(seed, 7);
    let ndim = integ.point_ndim();
    let mut out = Vec::new();
    for channel in 0..integ.channel_count() {
        for g in 0..per_channel {
            let live = if g + 1 == per_channel {
                1 + channel % (N - 1)
            } else {
                N
            };
            let points = (0..live).map(|_| stream.uniforms::<f64>(ndim)).collect();
            out.push(Group {
                channel,
                live,
                points,
            });
        }
    }
    out
}

/// The coordinate-major lane array of a group, padding lanes holding lane 0's
/// coordinates as the driver's do.
fn lanes_of<const N: usize>(g: &Group<N>) -> Vec<[f64; N]> {
    (0..g.points[0].len())
        .map(|i| std::array::from_fn(|k| g.points[if k < g.live { k } else { 0 }][i]))
        .collect()
}

/// What a check saw, to assert it exercised something.
#[derive(Default, Debug)]
struct Seen {
    carrying: usize,
    mixed_packs: usize,
    padded: usize,
}

/// The packed values (plain and shared) of every group against the scalar
/// path on `scalar`, a twin of `lanes`, with each one's census and kept fault.
fn check<const N: usize>(
    scalar: &mut ProtonIntegrand<'_>,
    lanes: &mut ProtonIntegrand<'_>,
    evaluated: &EvaluatedModel,
    groups: &[Group<N>],
) -> Seen
where
    Lanes<N>: SupportedLanes<N>,
{
    lanes.set_lane_width(width::<N>(), evaluated);
    assert_eq!(ChannelIntegrand::lane_width(&*lanes).lanes(), N);
    scalar.clear_census();
    lanes.clear_census();
    let n_shares = scalar.share_count();
    let mut seen = Seen::default();
    for shared in [false, true] {
        for g in groups {
            let u = lanes_of(g);
            let mut out = [f64::NAN; N];
            let mut shares = vec![[0.0; N]; n_shares];
            if shared {
                ChannelIntegrand::value_in_channel_shared_lanes(
                    &*lanes,
                    g.channel,
                    &u,
                    g.live,
                    &mut shares,
                    &mut out,
                );
            } else {
                ChannelIntegrand::value_in_channel_lanes(&*lanes, g.channel, &u, g.live, &mut out);
            }
            let mut carrying = 0;
            for (k, point) in g.points.iter().enumerate() {
                let mut want_shares = vec![0.0; n_shares];
                let want = if shared {
                    scalar.value_in_channel_shared(g.channel, point, &mut want_shares)
                } else {
                    scalar.value_in_channel(g.channel, point)
                };
                assert_eq!(
                    out[k].to_bits(),
                    want.to_bits(),
                    "channel {}, lane {k} of {}: {:e} against {want:e} (shared: {shared})",
                    g.channel,
                    g.live,
                    out[k]
                );
                for (s, w) in want_shares.iter().enumerate() {
                    assert_eq!(
                        shares[s][k].to_bits(),
                        w.to_bits(),
                        "channel {}, lane {k}, share {s}: {:e} against {w:e}",
                        g.channel,
                        shares[s][k]
                    );
                }
                carrying += usize::from(want != 0.0);
            }
            for share in &shares {
                for (k, v) in share.iter().enumerate().skip(g.live) {
                    assert_eq!(*v, 0.0, "padding lane {k} reached a share");
                }
            }
            seen.carrying += carrying;
            seen.mixed_packs += usize::from(carrying > 0 && carrying < g.live);
            seen.padded += usize::from(g.live < N);
        }
    }
    assert_eq!(
        lanes.census(),
        scalar.census(),
        "the packed census is not the scalar one"
    );
    assert_eq!(lanes.fault(), scalar.fault(), "the kept faults differ");
    assert_eq!(lanes.scale_draw_fallbacks(), scalar.scale_draw_fallbacks());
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
    let points = point_groups::<N>(&scalar, 48, 0x1A_7E5);
    check(&mut scalar, &mut lanes, &evaluated, &points)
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
    assert!(seen.padded > 0, "{what}: no group was padded: {seen:?}");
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
    assert_exercised(&check_llj_card::<4>(&card), "N = 4");
    assert_exercised(&check_llj_card::<8>(&card), "N = 8");
}

#[test]
fn matched_lanes_are_the_scalar_values() {
    assert_exercised(&check_llj_card::<4>(&matched_llj_card()), "N = 4");
}

/// A pairing-weighted, mirrored group between unequal beams: its terms are
/// taken lane by lane through the scalar copy inside the pack, and each
/// ordering is cut on its own exchanged event.
#[test]
fn a_pairing_weighted_group_is_the_scalar_value_lane_by_lane() {
    let m = model();
    let evaluated = EvaluatedModel::from_model(m.clone());
    let card = RunCard::parse(
        "  1 = lpp1\n  1 = lpp2\n  F = cut_decays\n  20.0 = ptj\n  1.5 = etaj\n  \
         0.4 = drjj\n  4 = maxjetflavor\n",
    )
    .expect("run card");
    let proc_card = parse_proc_card(
        "define q = d d~\ngenerate q q > z u u~, z > u u~",
        &ParsingOptions::default(),
    )
    .expect("proc card");
    let sets = generate_from_proc_card(&proc_card, &m).expect("enumeration");
    let groups = derive_flavor_groups(sets, &m, &evaluated, &card).expect("flavour groups");
    assert!(groups.groups().iter().any(|g| g.pairing_split().is_some()));
    let pdf = beam_asymmetric_pdf();
    let amps = bind_all(&groups, &evaluated);
    let [mut scalar, mut lanes] = std::array::from_fn(|_| {
        ProtonIntegrand::new(
            &groups,
            &amps,
            &evaluated,
            &pdf,
            ProtonBeams::new(6500.0, 4000.0),
            MU_F,
        )
        .expect("integrand")
    });
    let points = point_groups::<4>(&scalar, 16, 0x9A_12E);
    let seen = check(&mut scalar, &mut lanes, &evaluated, &points);
    assert_exercised(&seen, "pairing-weighted");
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
            assert_eq!(value.to_bits(), want.to_bits(), "point {p}");
            let bits = |v: &[f64]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
            assert_eq!(bits(&shares), bits(&want_shares), "point {p}");
            carrying += usize::from(want != 0.0);
        }
    }
    assert!(carrying > 10, "{carrying} carrying points");
}

/// An integration at four lanes is the one-lane integration bit for bit,
/// whatever the pool's size.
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
                (format!("{per_channel:?} {total:?}"), integ.census())
            })
    };
    let scalar = run(LaneWidth::One, 1);
    assert!(scalar.1.nonzero > 0, "{:?}", scalar.1);
    assert_eq!(run(LaneWidth::One, 4), scalar);
    for threads in [1, 4] {
        assert_eq!(run(LaneWidth::Four, threads), scalar, "{threads} thread(s)");
    }
}

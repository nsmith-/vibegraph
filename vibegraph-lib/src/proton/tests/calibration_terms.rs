//! The group draw's calibration terms, formed in blocks with the matrix
//! elements evaluated four points at a time across the pool, against the
//! point-by-point loop they have to reproduce bit for bit.
//!
//! The loop is written out here rather than built from the production helpers,
//! so the two cannot drift together. Each card checks that it exercises what
//! it is listed for: groups on the lane path, groups kept off it (marked
//! lines, pairing weights, channel-cut weights), and terms a clustering or the
//! factorisation floor vetoed.
//!
//! What it cannot see: an error both paths share, in the clustering, the
//! densities or the scalar matrix element; and a jet memo carried in another
//! order, on cards where every event of a channel has one jet count.

use super::*;
use crate::diagrams::forbidden_onshell_lists;
use crate::onshell::group_vetoes;

type Pairs = Vec<Vec<(f64, f64)>>;

/// Every group's `(term, prior)`, one point after another, each term
/// evaluating its own matrix element.
fn pairs_point_by_point(integ: &ProtonIntegrand<'_>) -> Pairs {
    use rand::Rng;
    let n = integ.groups.groups().len();
    let ndim = integ.channel_grid_ndim();
    let n_channels = integ.channel_ids.len();
    let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(GROUP_CALIBRATION_SEED);
    let mut pairs: Pairs = vec![Vec::new(); n];
    let mut prior = Vec::with_capacity(n);
    let mut accepted = 0_usize;
    for draw in 0..GROUP_CALIBRATION_DRAWS {
        if accepted == GROUP_CALIBRATION_POINTS {
            break;
        }
        let channel = draw % n_channels;
        let u: Vec<f64> = (0..ndim).map(|_| rng.random::<f64>()).collect();
        let v: f64 = rng.random();
        let m = integ.map_point(&u);
        if integ.inverse_flux(m.sqrt_shat).is_none() {
            continue;
        }
        let pt = integ
            .combiner
            .draw_in_channel_at(channel, m.sqrt_shat, &u[OUTER_NDIM..]);
        if !pt.momenta.iter().all(physical_outgoing) {
            continue;
        }
        let sc = integ.scratch();
        integ.build_frames(sc, &m, &pt.momenta);
        let cm = sc.cm_buf.borrow().clone();
        if !integ.cut_point(sc, &m, &cm) {
            continue;
        }
        if integ.group_prior(sc, &m, &cm, &mut prior) == 0 {
            continue;
        }
        integ.reset_group_slots(sc);
        for (gi, pair) in pairs.iter_mut().enumerate() {
            pair.push((
                integ.drawn_group_term(sc, &m, &cm, channel, gi, v, None),
                prior[gi],
            ));
        }
        accepted += 1;
    }
    pairs
}

/// What a card's groups have to be for its row to check what it names.
#[derive(Clone, Copy, PartialEq)]
enum Path {
    Lanes,
    Scalar,
}

struct Row {
    name: &'static str,
    process: &'static str,
    card: RunCard,
    path: Path,
    /// Whether some group's term is vetoed after its matrix element: zero
    /// where its prior is not.
    vetoed_terms: bool,
}

fn llj_with(extra: &str) -> RunCard {
    RunCard::parse(&format!(
        "  1 = lpp1\n  1 = lpp2\n  6500.0 = ebeam1\n  6500.0 = ebeam2\n\
         \x20 lhapdf = pdlabel\n  247000 = lhaid\n  -1 = dynamical_scale_choice\n\
         \x20 20.0 = ptj\n  10.0 = ptl\n  5.0 = etaj\n  2.5 = etal\n\
         \x20 0.4 = drll\n  0.4 = drjl\n  50.0 = mmll\n  4 = maxjetflavor\n{extra}"
    ))
    .expect("run card")
}

fn check(row: Row) {
    let name = row.name;
    let m = model();
    let evaluated = EvaluatedModel::from_model(m.clone());
    let proc_card = parse_proc_card(
        &format!(
            "define q = d d~\ndefine ud = u d~\ngenerate {}",
            row.process
        ),
        &ParsingOptions::default(),
    )
    .expect(name);
    let sets = generate_from_proc_card(&proc_card, &m).expect(name);
    let lists = forbidden_onshell_lists(&proc_card, &m).expect(name);
    let groups = derive_flavor_groups(sets, &m, &evaluated, &row.card).expect(name);
    let vetoes = group_vetoes(&groups, &lists, &evaluated, &row.card).expect(name);
    let amps = bind_all(&groups, &evaluated);
    let pdf = probe_pdf();
    let info = probe_alpha_s();
    let mut integ =
        ProtonIntegrand::new(&groups, &amps, &evaluated, &pdf, BEAMS, MU_F).expect(name);
    integ.use_onshell_veto(&vetoes, &evaluated);
    integ
        .use_run_card_scales(&m, &evaluated, &row.card, Some(&info))
        .expect(name);
    assert!(integ.scales.draws_configuration(), "{name}");
    let on_lanes = integ.group_alpha_s_power.iter().flatten().count();
    match row.path {
        Path::Lanes => assert!(on_lanes > 0, "{name}: no group on the lane path"),
        Path::Scalar => assert!(on_lanes < groups.groups().len(), "{name}: all on lanes"),
    }

    let want = with_tile_memos(|| pairs_point_by_point(&integ));
    let points = want[0].len();
    assert_eq!(points, GROUP_CALIBRATION_POINTS, "{name}");
    let count = |f: fn(&(f64, f64)) -> bool| want.iter().flatten().filter(|p| f(p)).count();
    let nonzero = count(|p| p.0 != 0.0);
    assert!(nonzero > points / 4, "{name}: {nonzero} nonzero terms");
    let vetoed = count(|p| p.0 == 0.0 && p.1 != 0.0);
    eprintln!("{name}: {on_lanes} groups on lanes, {nonzero} nonzero, {vetoed} vetoed terms");
    assert!(
        !row.vetoed_terms || vetoed > 0,
        "{name}: no term was vetoed"
    );

    for threads in [1, 4] {
        let got = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .expect("pool")
            .install(|| with_tile_memos(|| integ.calibration_pairs()));
        assert_eq!(got.len(), want.len(), "{name}");
        for (gi, (g, w)) in got.iter().zip(&want).enumerate() {
            assert_eq!(g.len(), w.len(), "{name} group {gi}");
            for (i, (a, b)) in g.iter().zip(w).enumerate() {
                assert_eq!(
                    [a.0.to_bits(), a.1.to_bits()],
                    [b.0.to_bits(), b.1.to_bits()],
                    "{name} group {gi} point {i}, {threads} threads: {a:?} against {b:?}"
                );
            }
        }
    }
}

#[test]
fn clustered_dijets_on_the_lane_path() {
    check(Row {
        name: "dijets",
        process: JJ,
        card: llj_with(""),
        path: Path::Lanes,
        vetoed_terms: false,
    });
}

/// Matched: the terms carry jet memos and reweighting factors.
#[test]
fn a_matched_card() {
    check(Row {
        name: "matched",
        process: LLJ,
        card: matched_llj_card(),
        path: Path::Lanes,
        vetoed_terms: false,
    });
}

/// Three jets under matching: the clustering vetoes the points with a splitting
/// below `xqcut`, and the jet counts of a channel's events can differ.
#[test]
fn a_matched_card_whose_clustering_vetoes_terms() {
    check(Row {
        name: "matched trijets",
        process: "p p > j j j",
        card: llj_with("  1 = ickkw\n  20.0 = xqcut\n"),
        path: Path::Lanes,
        vetoed_terms: true,
    });
}

/// Factorisation scales scaled down until some terms fall below the floor.
#[test]
fn a_card_whose_scales_veto_terms() {
    check(Row {
        name: "floor",
        process: LLJ,
        card: llj_with("  3e-2 = scalefact\n"),
        path: Path::Lanes,
        vetoed_terms: true,
    });
}

#[test]
fn groups_with_marked_lines() {
    check(Row {
        name: "marked Z",
        process: "p p > l+ l- j $ z QCD=2 QED=2",
        card: llj_with(""),
        path: Path::Scalar,
        vetoed_terms: false,
    });
}

#[test]
fn channel_cut_configuration_weights() {
    check(Row {
        name: "sde_strategy 2",
        process: LLJ,
        card: llj_with("  2 = sde_strategy\n"),
        path: Path::Scalar,
        vetoed_terms: false,
    });
}

#[test]
fn groups_with_pairing_weights() {
    check(Row {
        name: "pairing weights",
        process: "q q > z u u~, z > u u~",
        card: llj_with("  F = cut_decays\n  0.4 = drjj\n"),
        path: Path::Scalar,
        vetoed_terms: false,
    });
}

#[test]
fn a_group_with_marked_lines_and_pairing_weights() {
    check(Row {
        name: "marked W, pairing weights",
        process: "ud ud > z e+ ve $ w+, z > e+ e-",
        card: llj_with("  F = cut_decays\n"),
        path: Path::Scalar,
        vetoed_terms: false,
    });
}

//! The strong coupling a fixed-beam event is weighted, labelled and recorded at
//! is one number.
//!
//! Under the clustering scale (`dynamical_scale_choice = -1`) a point's scale is
//! the one clustered in an integration configuration drawn from the point's
//! trailing uniform, which need not be the channel the point was sampled in.
//! Three readers name that configuration: the integrand's value, the `AQCDUP` the
//! record reports, and the draw of the event's labels. This holds all three to one
//! oracle, the amplitude bound afresh at the recorded coupling:
//!
//! - the value over the oracle's `|M|²` is the point's phase-space weight, read
//!   off the same point of the same integrand at a constant scale;
//! - the selection's `|M|²`, its helicity and that helicity's `|M|²` are the
//!   oracle's own.
//!
//! On an amplitude of mixed coupling orders the helicity fractions move with `αs`,
//! so a selection read at another coupling labels some events differently.
//! Mutation: applying the sampling channel's scale in `select_event` fails the
//! `|M|²` comparison.
//!
//! What it cannot see: whether the drawn configuration or its clustering is
//! MadGraph's (`validate_scales`, `validate_kt_cluster`), and anything the oracle
//! shares with the integrand, which is the compiled amplitude.

use super::{
    compile_subprocesses, initial_spin_color_average, process_external_legs, subprocess_diagrams,
    FixedBeamIntegrand, FixedBeams, SELECT_EVENT_DRAWS,
};
use crate::cuts::Cuts;
use crate::diagrams::diagram::Diagram;
use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
use crate::helas::eval::{BoundAmplitude, ScaleAwareAmplitude};
use crate::runcard::RunCard;
use crate::ufo::sm::{sm_model, SMRestrict};
use crate::ufo::EvaluatedModel;
use rand::Rng;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

const BEAMS: &str = "0 = lpp1\n0 = lpp2\n250 = ebeam1\n250 = ebeam2\n";
const CONSTANT: &str = "True = fixed_ren_scale\nTrue = fixed_fac_scale\n91.188 = scale\n";

/// Points carrying weight that each process is checked on.
const POINTS: usize = 600;

/// Rounding between two bindings of one amplitude at one coupling.
const REL_TOL: f64 = 1e-10;

fn close(got: f64, want: f64, what: &str) {
    assert!(
        (got - want).abs() <= REL_TOL * want.abs(),
        "{what}: {got:e} against {want:e}"
    );
}

/// Points at which the configuration drawn implies another coupling than the
/// sampling channel does, the ones the check has any power on.
fn check(process: &str) -> usize {
    let model = sm_model(SMRestrict::Default);
    let evaluated = EvaluatedModel::from_model(model.clone());
    let card = parse_proc_card(&format!("generate {process}"), &ParsingOptions::default())
        .expect("process parses");
    let sets = generate_from_proc_card(&card, &model).expect("process enumerates");
    let evals = compile_subprocesses(&sets, &model, &evaluated).expect("compile");
    let [eval] = &evals[..] else {
        panic!("one subprocess")
    };
    let bound = BoundAmplitude::<f64>::bind(eval, &evaluated);
    let diagrams: Vec<Diagram> = sets
        .iter()
        .flat_map(|s| s.diagrams.iter().cloned())
        .collect();
    let legs = process_external_legs(eval, &model, &evaluated);
    let masses: Vec<f64> = eval.external_particles()[eval.n_in()..]
        .iter()
        .map(|&id| evaluated.mass(id))
        .collect();
    let avg = initial_spin_color_average(eval, &model, &evaluated);

    let cards = [BEAMS.to_string(), format!("{BEAMS}{CONSTANT}")]
        .map(|text| RunCard::parse(&text).expect("card parses"));
    let cuts = cards
        .each_ref()
        .map(|card| Cuts::compile(card, &legs).expect("cuts compile"));
    let [clustered, constant] = [0, 1].map(|i| {
        let mut integ = FixedBeamIntegrand::new(
            vec![&bound],
            &cuts[i],
            FixedBeams::from_run_card(&cards[i], &legs),
            masses.clone(),
            avg,
        );
        integ
            .use_running_coupling(&subprocess_diagrams(&sets), &model, &evaluated, &cards[i])
            .expect("the scale prescription compiles");
        let n = eval.n_configs();
        integ
            .use_multichannel_with_alphas(&diagrams, &evaluated, &vec![1.0 / n as f64; n])
            .expect("a multichannel map")
            .expect("one channel per configuration");
        integ
    });
    assert_eq!(clustered.scale_draw_ndim(), 1, "the configuration is drawn");
    assert_eq!(constant.scale_draw_ndim(), 0);

    let mut oracle = ScaleAwareAmplitude::<f64>::new(eval, &evaluated);
    let mut scratch = oracle.scratch_space();
    let mut hel_m2 = vec![0.0; eval.helicities().len()];
    let mut at = |alpha_s: f64, ext: &[_], out: &mut Vec<f64>| {
        oracle.set_alpha_s(alpha_s);
        oracle.amplitude().eval_hel_m2(ext, &mut scratch, out);
        out.iter().sum::<f64>()
    };

    let source = clustered.alpha_s_source().expect("a running coupling");
    let constant_alpha_s = constant.alpha_s_source().expect("a coupling").eval(91.188);
    let mut rng = ChaCha8Rng::seed_from_u64(0xA15);
    let (mut seen, mut moved) = (0, 0);
    let mut momenta = Vec::new();
    while seen < POINTS {
        let channel = seen % clustered.channel_count();
        let point: Vec<f64> = (0..clustered.point_ndim()).map(|_| rng.random()).collect();
        let value = clustered.event_in_channel(channel, &point, &mut momenta);
        if value == 0.0 {
            continue;
        }
        seen += 1;
        let mut ext = clustered.incoming().to_vec();
        ext.extend_from_slice(&momenta);

        let (_, alpha_s) = clustered
            .record_scales(&momenta, channel, &point, &cards[0])
            .expect("a point with weight has its scales");
        let sampled = clustered.event_scales(&momenta, channel).unwrap().unwrap();
        moved += usize::from((source.eval(sampled.mu_r) / alpha_s - 1.0).abs() > 1e-6);

        let map_point = &point[..constant.point_ndim()];
        let constant_value = constant.value_in_channel(channel, map_point);
        let phase_space = constant_value / at(constant_alpha_s, &ext, &mut hel_m2);
        let m2 = at(alpha_s, &ext, &mut hel_m2);
        close(value, phase_space * m2, "the integrand's value");

        let u: [f64; SELECT_EVENT_DRAWS] = rng.random();
        let selection = clustered
            .select_event(&momenta, channel, &point, u)
            .expect("a point with weight carries labels");
        close(selection.m2, m2, "the selection's |M|^2");
        let (helicity, helicity_m2) = eval.select_helicity(&hel_m2, u[1]).expect("a helicity");
        assert_eq!(selection.helicity, helicity);
        close(selection.helicity_m2, helicity_m2, "the helicity's |M|^2");
    }
    moved
}

#[test]
fn a_fixed_beam_event_has_one_coupling() {
    for process in ["g g > z u u~", "u u~ > d d~ g QED=2 QCD=3"] {
        let moved = check(process);
        eprintln!("{process}: another coupling than the sampling channel's on {moved} of {POINTS}");
        assert!(
            moved * 10 > POINTS,
            "{process}: {moved} of {POINTS} points tell the two configurations apart"
        );
    }
}

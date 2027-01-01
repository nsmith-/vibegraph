//! Oracles for the sum over the ways to a real configuration.

use std::f64::consts::PI;
use std::sync::Arc;

use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

use super::super::MatchedSettings;
use super::*;
use crate::budget::{integrate_channels, BlockAllocation, Budget, StopSignal};
use crate::coupling::alphas::{AlphaSSource, NLoop, RunningAlphaS};
use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
use crate::hadronic::initial_spin_color_average;
use crate::hadronic::VEGAS_ALPHA_MAPPED;
use crate::helas::eval::{BoundAmplitude, ScratchSpace};
use crate::nlo::fks::integrand::{Scales, Survey};
use crate::nlo::fks::jet_tests::densities;
use crate::nlo::fks::limits::Splitting;
use crate::nlo::fks::map::Emission;
use crate::nlo::fks::point::FksProcess;
use crate::nlo::fks::point_tests::Left;
use crate::nlo::fxfx::sample::Multiplicities;
use crate::nlo::mcatnlo::integrand_tests::{fixed_order, settings};
use crate::nlo::mcatnlo::modulation::{CornerFunction, CornerParameters};
use crate::nlo::mcatnlo::point::Modulations;
use crate::nlo::mcatnlo::run_card::matched_processes;
use crate::runcard::RunCard;
use crate::sampler::CoordRole;
use crate::ufo::sm::{sm_model, SMRestrict};
use crate::ufo::EvaluatedModel;
use crate::vegas::{IterationCombination, VegasConfig};

/// `p p` with the flavours of the cards, one Born for all that are alike.
fn processes(lines: &str, card: &RunCard) -> Vec<FksProcess> {
    let model = sm_model(SMRestrict::Default);
    let evaluated = EvaluatedModel::from_model(model.clone());
    let parsed = parse_proc_card(lines, &ParsingOptions::default()).unwrap();
    let sets = generate_from_proc_card(&parsed, &model).unwrap();
    matched_processes(&sets, &evaluated, &Left, card).unwrap()
}

fn merged_card() -> RunCard {
    RunCard::parse(include_str!(
        "../../../../../../validation/nlo/dy13_4f_fxfx_run_card.dat"
    ))
    .unwrap()
}

const LINES: &str = "import model sm\ngenerate p p > e+ e- [QCD] @0\n\
                     add process p p > e+ e- j [QCD] @1\n";

/// The ways to a drawn H event: the event's own legs and every way to it.
struct Drawn {
    /// Of the way it was drawn in.
    way: Way,
    weight: f64,
    /// Its density, from the weight.
    density: f64,
    pdg: Vec<i64>,
    momenta: Vec<Momentum>,
    fractions: [f64; 2],
    emission: Emission,
    reached: Vec<Reached>,
}

fn draw(integrand: &MatchedIntegrand, ways: &Ways, index: usize, u: &[f64]) -> Vec<Drawn> {
    let n = integrand.fks.channels().len();
    let channel = &integrand.fks.channels()[index];
    let scratch = &mut Scratch::default();
    let drawn = integrand.fks.draw_born(channel, u);
    if drawn.measure == 0.0 {
        return Vec::new();
    }
    let weights = integrand.weights(n + index, u);
    let term = &integrand.fks.process().process().borns()[channel.born];
    let first = integrand.fks.born_ndim(channel);
    let mut found = Vec::new();
    for of in &weights.sectors {
        let Some(event) = &of.event else { continue };
        let sector = term.sectors()[of.sector].sector();
        let groups = &integrand.borns[channel.born].groups;
        let group = groups.iter().position(|g| g.contains(&of.sector)).unwrap();
        let share = integrand.group_shares[1][channel.born][group];
        let slope = if sector.j < 2 && integrand.fks.settings().beam_draw {
            from_a_beam([u[first], u[first + 1]], drawn.fractions[sector.j]).1
        } else {
            1.0
        };
        for (copy, &weight) in of.weights.iter().enumerate() {
            if weight == 0.0 {
                continue;
            }
            let pdg = sector.real.pdg().iter();
            let pdg: Vec<i64> = pdg.map(|&p| term.copies()[copy].apply(p)).collect();
            let momenta = &event.real.momenta;
            let fractions = event.real.fractions;
            found.push(Drawn {
                way: Way {
                    born: channel.born,
                    sector: of.sector,
                    copy,
                },
                weight,
                density: weight / drawn.measure * share / slope / volume(event),
                reached: integrand.reached(ways, &pdg, momenta, fractions, scratch),
                pdg,
                momenta: momenta.clone(),
                fractions,
                emission: event.emission,
            });
        }
    }
    found
}

/// The way an event was drawn in is among those that reach it, with the Born and the
/// radiation variables it was drawn from and the density that its weight has.
///
/// The inverse loses accuracy towards the collinear edge, where `1 − y` is the product of
/// two nearly parallel momenta and the real emission cancels against the counterterm.
/// Blind to a factor that the densities of the draw and of the way share.
#[test]
fn a_drawn_event_is_reached_in_its_own_way() {
    let card = merged_card();
    let processes = processes(LINES, &card);
    let pdf = densities();
    let coupling = AlphaSSource::Running(RunningAlphaS::new(0.118, NLoop::Two).unwrap());
    let run = Multiplicities::from_run_card(&processes, &pdf, coupling, &card).unwrap();
    let mut rng = ChaCha8Rng::seed_from_u64(41);
    for (jets, integrand) in run.members().iter().enumerate() {
        let ways = integrand.ways();
        let n = integrand.fks.channels().len();
        let (mut worst, mut compared, mut others) = (0.0_f64, 0, 0);
        for k in 0..1500 {
            let index = k % n;
            let ndim = integrand.channel_grid_ndim(index);
            let u: Vec<f64> = (0..=ndim).map(|_| rng.random()).collect();
            let born = integrand
                .fks
                .draw_born(&integrand.fks.channels()[index], &u);
            for of in draw(integrand, &ways, index, &u) {
                let identity: Vec<usize> = (0..of.pdg.len()).collect();
                let own = (of.reached.iter())
                    .find(|r| r.way == of.way && r.order == identity)
                    .expect("its own way");
                let off = (own.density / of.density - 1.0).abs();
                let y = of.emission.one_minus_y;
                let allowed = 1e-6 + 1e-10 / y.min(of.emission.xi);
                assert!(off < allowed, "{:?} {:?}: {off:e}", of.way, of.emission);
                let back = own.at.event.as_ref().unwrap().emission;
                assert!((back.xi / of.emission.xi - 1.0).abs() < 1e-6);
                assert!((back.one_minus_y / y - 1.0).abs() < 1e-6);
                let turn = (back.phi - of.emission.phi).rem_euclid(2.0 * PI);
                assert!(turn.min(2.0 * PI - turn) < 1e-6);
                worst = worst.max(off);
                for (got, want) in own.born.iter().zip(&born.momenta) {
                    let apart = *got + *want * -1.0;
                    assert!(apart.e().abs() + apart.p3() < 1e-7 * want.e());
                }
                compared += 1;
                others += of.reached.len() - 1;
            }
        }
        println!("{jets} jets: {compared} events, {others} other ways, off by {worst:.1e}");
        assert!(compared > 300 && others > 300);
    }
}

/// Without a counterterm the densities of all ways to a configuration add up to the real
/// emission's: the squared amplitude over the flux with its densities.
///
/// The maps do not reach `ξ̂` below `10⁻⁶`. Of a softer parton some ways are missing, and
/// the others add up to less. Catches a wrong Jacobian between two maps and a way left
/// out; blind to the counterterm, whose Born and densities are each way's own.
#[test]
fn the_ways_to_a_configuration_add_up_to_the_real_emission() {
    let off = CornerFunction {
        alpha: -1.0,
        beta: 0.0,
        delta: 0.0,
    };
    let modulations = Modulations {
        corners: CornerParameters {
            soft: off,
            collinear: off,
            azimuthal: None,
        },
        no_emission: |_| 1.0,
        damping: |_, _| 0.0,
    };
    let card = merged_card();
    let processes = processes(LINES, &card);
    let pdf = densities();
    let scales = Scales {
        mu_r: 91.188,
        mu_f: 91.188,
    };
    for (jets, process) in processes.iter().enumerate() {
        let constant = Arc::new(crate::nlo::fks::integrand::ConstantScales::new(scales));
        let fks = fixed_order(process, &pdf, constant, 20.0 * jets as f64);
        let integrand = MatchedIntegrand::new(
            fks,
            MatchedSettings {
                modulations,
                ..settings()
            },
        )
        .unwrap();
        let ways = integrand.ways();
        let n = integrand.fks.channels().len();
        let mut rng = ChaCha8Rng::seed_from_u64(43);
        let (mut worst, mut compared, mut several, mut beyond) = (0.0_f64, 0, 0, 0);
        for k in 0..1500 {
            let index = k % n;
            let ndim = integrand.channel_grid_ndim(index);
            let u: Vec<f64> = (0..=ndim).map(|_| rng.random()).collect();
            for of in draw(&integrand, &ways, index, &u) {
                let term = &process.borns()[of.way.born];
                let real = &process.reals()[term.sectors()[of.way.sector].real()];
                let evaluator = real.evaluator();
                let bound = BoundAmplitude::bind(evaluator, process.evaluated());
                let m2 = bound.eval_m2(&of.momenta, &mut ScratchSpace::default());
                let s = 4.0 * of.momenta[0].e() * of.momenta[1].e();
                let model = process.evaluated().model();
                let average = initial_spin_color_average(evaluator, model, process.evaluated());
                let g2 = 4.0 * PI * integrand.fks.alpha_s(scales.mu_r);
                let density = |leg: usize| {
                    let x = of.fractions[leg];
                    pdf.xfx_q2(of.pdg[leg] as i32, x, scales.mu_f.powi(2)) / x
                };
                let want =
                    m2 * average / (2.0 * s) * g2.powi(jets as i32 + 1) * density(0) * density(1);
                let got: f64 = of.reached.iter().map(|r| r.density).sum();
                // Energies in the partonic centre of mass.
                let total = of.momenta[0] + of.momenta[1];
                let energies = of.momenta[2..]
                    .iter()
                    .map(|k| (k.e() * total.e() - k.pz() * total.pz()) / s.sqrt());
                if energies.fold(f64::INFINITY, f64::min) < 1e-5 * s.sqrt() {
                    beyond += 1;
                    assert!(got < want * (1.0 + 1e-6));
                    continue;
                }
                worst = worst.max((got / want - 1.0).abs());
                several += usize::from(got > 1.01 * of.density);
                compared += 1;
            }
        }
        println!(
            "{jets} jets: {compared} events, {several} with a second way above 1%, off by \
             {worst:.1e}; {beyond} softer"
        );
        assert!(compared > 300 && several > 300 && beyond < compared / 50);
        assert!(worst < 1e-6, "{worst}");
    }
}

const CLASSES: [&str; 8] = [
    "incoming q, emits g",
    "incoming g, emits g",
    "incoming g, emits q",
    "incoming q, emits q",
    "outgoing q to q g",
    "outgoing g to g g",
    "outgoing g to q q",
    "all",
];
/// Edges of the softest parton's transverse momentum, GeV.
const EDGES: [f64; 5] = [3.0, 5.0, 10.0, 20.0, 40.0];

fn class(splitting: Splitting) -> usize {
    use crate::nlo::dipole::kernels::{FinalSplitting, InitialSplitting};
    match splitting {
        Splitting::Initial(InitialSplitting::QuarkToQuark) => 0,
        Splitting::Initial(InitialSplitting::GluonToGluon) => 1,
        Splitting::Initial(InitialSplitting::GluonToQuark) => 2,
        Splitting::Initial(InitialSplitting::QuarkToGluon) => 3,
        Splitting::Final(FinalSplitting::QuarkGluon) => 4,
        Splitting::Final(FinalSplitting::GluonGluon) => 5,
        Splitting::Final(FinalSplitting::QuarkAntiquark) => 6,
    }
}

/// Per class and per bin the modulus and its negative part, as they are and summed.
struct Measured<'a, 'b>(&'a MatchedIntegrand<'b>, Ways);

const ROWS: usize = CLASSES.len() + EDGES.len() + 1;

impl ChannelIntegrand for Measured<'_, '_> {
    fn channel_count(&self) -> usize {
        self.0.fks.channels().len()
    }
    fn channel_grid_ndim(&self, channel: usize) -> usize {
        self.0.channel_grid_ndim(channel)
    }
    fn coordinate_roles(&self, channel: usize) -> Vec<CoordRole> {
        self.0.coordinate_roles(channel)
    }
    fn value_in_channel(&self, channel: usize, u: &[f64]) -> f64 {
        self.value_in_channel_shared(channel, u, &mut [0.0; 4 * ROWS])
    }
    fn share_count(&self) -> usize {
        4 * ROWS
    }
    fn value_in_channel_shared(&self, channel: usize, u: &[f64], shares: &mut [f64]) -> f64 {
        let u = [u, &[0.5]].concat();
        let mut modulus = 0.0;
        for of in draw(self.0, &self.1, channel, &u) {
            let sum: f64 = of.reached.iter().map(|r| r.density).sum();
            let moduli: f64 = of.reached.iter().map(|r| r.density.abs()).sum();
            let size = of.weight.abs();
            let summed = size * sum.abs() / moduli;
            let borns = self.0.fks.process().process().borns();
            let splitting = borns[of.way.born].sectors()[of.way.sector].splitting();
            let partons = (of.pdg.iter().zip(&of.momenta).skip(2))
                .filter(|(pdg, _)| pdg.abs() < 7 || **pdg == 21)
                .map(|(_, p)| p.px().hypot(p.py()));
            let softest = partons.fold(f64::INFINITY, f64::min);
            let bin = EDGES.iter().filter(|e| softest > **e).count();
            for row in [class(splitting), 7, CLASSES.len() + bin] {
                let of_row = [
                    size,
                    if of.weight < 0.0 { size } else { 0.0 },
                    summed,
                    if sum < 0.0 { summed } else { 0.0 },
                ];
                for (share, value) in shares[4 * row..].iter_mut().zip(of_row) {
                    *share += value;
                }
            }
            modulus += size;
        }
        modulus
    }
}

fn measure(what: &str, integrand: &MatchedIntegrand, neval: usize, seed: u64) -> [f64; 2] {
    let measured = Measured(integrand, integrand.ways());
    let n = measured.channel_count();
    let (_, _, report) = integrate_channels(
        &measured,
        &vec![1.0 / n as f64; n],
        &VegasConfig::new(VEGAS_ALPHA_MAPPED),
        IterationCombination::default(),
        Budget::Fixed { neval, niter: 5 },
        BlockAllocation::Neyman,
        seed,
        &StopSignal::default(),
    );
    println!("{what}, seed {seed}: of all | as it is: modulus %, negative % | summed: modulus %, negative % of its own, of what was negative");
    let share = |row: usize, k: usize| report.shares[4 * row + k].integral;
    let error = |row: usize, k: usize| report.shares[4 * row + k].std_dev;
    let all = share(7, 0);
    let edges = [&[0.0], &EDGES[..], &[f64::INFINITY]].concat();
    let bins = (edges.windows(2)).map(|e| format!("softest {:>4} to {:<4}", e[0], e[1]));
    let names = CLASSES.iter().map(|class| class.to_string()).chain(bins);
    for (row, name) in names.enumerate() {
        println!(
            "  {name:24} {:6.2} {:6.2} ± {:4.2} | {:6.2} {:6.2} ± {:4.2} | {:5.1}",
            100.0 * share(row, 0) / all,
            100.0 * share(row, 1) / share(row, 0),
            100.0 * error(row, 1) / share(row, 0),
            100.0 * share(row, 2) / all,
            100.0 * share(row, 3) / share(row, 2),
            100.0 * error(row, 3) / share(row, 2),
            100.0 * share(row, 3) / share(row, 1),
        );
    }
    [share(7, 1) / share(7, 0), share(7, 3) / share(7, 2)]
}

/// The modulus of H and its negative part by class, per sector as an event is drawn and
/// with all ways to its configuration summed before the sign, and what the sum costs.
///
/// The summed modulus is `∫|Σh|`, the least that any sharing of the sum among its ways
/// has.
#[test]
#[ignore = "minutes of statistics"]
fn the_sign_of_h_summed_over_its_ways() {
    let card = merged_card();
    let processes = processes(LINES, &card);
    let pdf = densities();
    let coupling = AlphaSSource::Running(RunningAlphaS::new(0.118, NLoop::Two).unwrap());
    let mut run = Multiplicities::from_run_card(&processes, &pdf, coupling, &card).unwrap();
    for member in run.members_mut() {
        let survey = Survey {
            points: 500,
            rounds: 3,
            one_loop_points: 0,
        };
        member.train(survey, 1);
    }
    for (jets, integrand) in run.members().iter().enumerate() {
        cost(&format!("merged, {jets} jets"), integrand);
        for seed in 1..6 {
            let [as_it_is, summed] =
                measure(&format!("merged, {jets} jets"), integrand, 24_000, seed);
            assert!(summed < as_it_is);
        }
    }
}

/// Of one thread, at points uniform in the grid's variables.
fn cost(what: &str, integrand: &MatchedIntegrand) {
    let n = integrand.fks.channels().len();
    let ways = integrand.ways();
    let mut rng = ChaCha8Rng::seed_from_u64(47);
    let points: Vec<(usize, Vec<f64>)> = (0..4000)
        .map(|k| {
            let ndim = integrand.channel_grid_ndim(k % n);
            (k % n, (0..=ndim).map(|_| rng.random()).collect())
        })
        .collect();
    let time = |of: &mut dyn FnMut(usize, &[f64])| {
        let start = std::time::Instant::now();
        points.iter().for_each(|(k, u)| of(*k, u));
        start.elapsed().as_secs_f64() / points.len() as f64 * 1e6
    };
    let s = time(&mut |k, u| {
        std::hint::black_box(integrand.weights(k, u));
    });
    let h = time(&mut |k, u| {
        std::hint::black_box(integrand.weights(n + k, u));
    });
    let (mut events, mut found) = (0, 0);
    let summed = time(&mut |k, u| {
        for of in draw(integrand, &ways, k, u) {
            events += 1;
            found += of.reached.len();
        }
    });
    println!(
        "{what}: S {s:.1} us, H {h:.1} us a point, with all ways of all its events \
         {summed:.1} us; {:.2} ways an event, {:.2} events a point",
        found as f64 / events as f64,
        events as f64 / points.len() as f64
    );
}

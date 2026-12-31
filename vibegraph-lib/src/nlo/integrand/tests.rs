//! Oracles for the assembled cross section.
//!
//! * **Single points** against values assembled in the test from the matrix
//!   elements, the dipoles and the printed prefactors.
//! * **The hadronic rate** `e+ e- → jets`, whose three parts are each known in closed
//!   form (equations `ee2`, `ee3`): `σ_LO` from the electroweak couplings, the
//!   Born-kinematics correction `2 C_F αs/2π`, the subtracted real emission
//!   `−½ C_F αs/2π`, and their sum `αs/π`.
//!
//! The rate has no incoming parton and no colourless final state. The factors of
//! incoming partons, and which momenta an observable is given, are checked on single
//! points of other processes.

use num_complex::Complex64;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

use super::observable::{ColourlessCuts, FinalState};
use super::process::{massless_quarks, real_emissions, BoundReal, TECHNICAL_CUT};
use super::*;
use crate::coupling::alphas::{AlphaSSource, NLoop, RunningAlphaS};
use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
use crate::nlo::dipole::kernels::C_F;
use crate::nlo::dipole::kinematics::FinalFinal;
use crate::nlo::insertion::LaurentCoefficients;
use crate::nlo::subtraction::{
    MappedDipole, RealSubprocess, Subprocesses, SubtractionError, SubtractionScratch,
};
use crate::nlo::virtuals::{
    OutsideClass, QuarkFormFactor, QuarkLineProvider, VirtualAmplitude, VirtualProvider,
    VirtualRefusal,
};
use crate::phasespace::channel::{PhaseSpaceMap, RamboChannel};
use crate::phasespace::rambo_massless;
use crate::ufo::sm::{sm_model, SMRestrict};

pub(super) fn expand(line: &str, restrict: SMRestrict) -> Result<NloProcess, NloError> {
    let model = sm_model(restrict);
    let card = parse_proc_card(&format!("generate {line}"), &ParsingOptions::default()).unwrap();
    let sets = generate_from_proc_card(&card, &model).unwrap();
    NloProcess::new(
        &sets,
        &EvaluatedModel::from_model(model),
        &QuarkLineProvider,
    )
}

pub(in crate::nlo) fn process(line: &str) -> NloProcess {
    expand(line, SMRestrict::Default).unwrap_or_else(|e| panic!("{line}: {e}"))
}

pub(in crate::nlo) fn renormalisation(mu_r: f64) -> Renormalisation {
    let source = AlphaSSource::Running(RunningAlphaS::new(0.118, NLoop::Two).unwrap());
    Renormalisation::at(&source, mu_r)
}

/// The default card with every cut that acts on a parton switched off.
pub(in crate::nlo) fn card_without_parton_cuts() -> RunCard {
    RunCard::parse("0 = ptj\n-1 = etaj\n0 = drjj\n0 = draj\n0 = drjl\n").unwrap()
}

fn accept_all(_: &[Momentum]) -> bool {
    true
}

#[track_caller]
pub(super) fn close(got: f64, want: f64, tolerance: f64, what: &str) {
    assert!(
        (got - want).abs() <= tolerance * want.abs(),
        "{what}: {got:e} against {want:e}"
    );
}

pub(super) fn beams_along_z(sqrt_s: f64) -> Vec<Momentum> {
    FixedBeams::massless(sqrt_s).momenta().to_vec()
}

// ---------------------------------------------------------------------------
// Expansion

fn lines<'a>(legs: impl IntoIterator<Item = &'a Legs>) -> Vec<String> {
    legs.into_iter().map(Legs::to_string).collect()
}

/// Catches a flavour missing from, or counted twice in, the Born or the real sum,
/// and a flavour number that ignores the quark masses.
#[test]
fn two_jets_expand_over_the_massless_flavours() {
    let jets = process("e+ e- > j j");
    let mut born = lines(jets.born().iter().map(|b| b.legs()));
    let mut real = lines(jets.real().iter().map(|r| r.legs()));
    born.sort();
    real.sort();
    let mut quarks = massless_quarks(jets.evaluated());
    quarks.sort_unstable();
    assert_eq!(quarks, [1, 2, 3, 4]);
    assert_eq!(born.len(), 4, "{born:?}");
    assert_eq!(real.len(), 4, "{real:?}");
    for q in quarks {
        let pair = |line: &String| {
            line.contains(&format!("{q} -{q}")) || line.contains(&format!("-{q} {q}"))
        };
        assert_eq!(born.iter().filter(|l| pair(l)).count(), 1);
        assert_eq!(real.iter().filter(|l| pair(l)).count(), 1);
    }
    assert!(real.iter().all(|l| l.ends_with(" 21")), "{real:?}");
    let no_b_mass = EvaluatedModel::from_model(sm_model(SMRestrict::NoBMass));
    assert_eq!(massless_quarks(&no_b_mass).len(), 5);
}

/// Every radiation pattern written out by hand: off outgoing and incoming quarks and
/// gluons, and none off a colourless process.
///
/// Catches a missing or charge-conjugated crossing. Blind to whether the real
/// subprocess exists at the coupling orders, which its enumeration decides.
#[test]
fn radiation_patterns_are_those_of_the_qcd_vertices() {
    let model = sm_model(SMRestrict::Default);
    let real = |incoming: &[i64], outgoing: &[i64]| {
        let mut found =
            lines(&real_emissions(&Legs::new(incoming, outgoing), &[1, 2], &model).unwrap());
        found.dedup();
        found
    };
    assert_eq!(
        real(&[-11, 11], &[2, -2]),
        ["-11 11 > 2 -2 21"],
        "both quarks radiate the same subprocess"
    );
    assert_eq!(
        real(&[2, -2], &[23]),
        [
            "2 -2 > 23 21",
            "21 -2 > 23 -2",
            "2 -2 > 23 21",
            "2 21 > 23 2"
        ]
    );
    assert_eq!(
        real(&[11, 21], &[11, 21]),
        [
            "11 21 > 11 21 21",
            "11 1 > 11 21 1",
            "11 -1 > 11 21 -1",
            "11 2 > 11 21 2",
            "11 -2 > 11 21 -2",
            "11 21 > 11 21 21",
            "11 21 > 11 1 -1",
            "11 21 > 11 2 -2",
        ]
    );
    assert!(real(&[-11, 11], &[-13, 13]).is_empty());

    let drell_yan = process("u u~ > e+ e-");
    assert_eq!(
        lines(drell_yan.real().iter().map(|r| r.legs())),
        ["2 -2 > -11 11 21", "21 -2 > -11 11 -2", "2 21 > -11 11 2"]
    );
}

/// The averages of the real subprocesses are their own: `1/(2·2)` for leptons, times
/// `1/(3·3)` for a quark pair and `1/(3·8)` with a gluon beam, and `1/2` for two
/// Higgs bosons in the final state.
///
/// Catches a real part that takes its Born's average (the gluon-beam rows) or leaves
/// out the identical-particle factor, neither of which the two-jet rate can see.
#[test]
fn averages_belong_to_the_real_subprocess() {
    let averages = |line: &str| {
        let process = process(line);
        let born: Vec<f64> = process.born().iter().map(|b| b.average()).collect();
        let real: Vec<f64> = process.real().iter().map(|r| r.average()).collect();
        (born, real)
    };
    let check = |line: &str, born: f64, real: &[f64]| {
        let found = averages(line);
        assert_eq!(found.0.len(), 1);
        close(found.0[0], born, 1e-15, line);
        assert_eq!(found.1.len(), real.len());
        for (got, want) in found.1.iter().zip(real) {
            close(*got, *want, 1e-15, line);
        }
    };
    check("e+ e- > u u~", 1.0 / 4.0, &[1.0 / 4.0]);
    check("e+ e- > u u~ h h", 1.0 / 8.0, &[1.0 / 8.0]);
    check(
        "u u~ > e+ e-",
        1.0 / 36.0,
        &[1.0 / 36.0, 1.0 / 96.0, 1.0 / 96.0],
    );
}

/// What has no next-to-leading-order cross section here is refused with its reason,
/// in particular a line that selects among the diagrams, which the expansion would
/// otherwise silently undo.
#[test]
fn processes_outside_the_scope_are_refused() {
    let refused = |line: &str| match expand(line, SMRestrict::Default) {
        Ok(_) => panic!("{line} was accepted"),
        Err(e) => e,
    };
    // A massive coloured leg is named as such whatever else keeps the process out:
    // `t t̄` production also has four coloured legs, and two coupling orders here.
    for (line, leg) in [
        ("e+ e- > b b~", 2),
        ("u u~ > t t~ QED<=2", 2),
        ("b u > b u", 0),
    ] {
        assert!(
            matches!(
                refused(line),
                NloError::Subtraction(SubtractionError::MassiveParton { leg: found, .. })
                    if found == leg
            ),
            "{line}: {}",
            refused(line)
        );
    }
    assert!(matches!(
        refused("e+ e- > u u~ g"),
        NloError::Virtual(VirtualRefusal {
            reason: OutsideClass::ColouredLegs(_),
            ..
        })
    ));
    let what = |line: &str| match refused(line) {
        NloError::Restricted { what, .. } => what,
        other => panic!("{line}: {other}"),
    };
    assert_eq!(what("e+ e- > u u~ / z"), "a selection among the diagrams");
    assert_eq!(what("e+ e- > z h, z > u u~"), "a decay chain");
    assert_eq!(what("u u~ > z{0} h"), "a polarised leg");

    let model = sm_model(SMRestrict::Default);
    let evaluated = EvaluatedModel::from_model(model.clone());
    assert!(matches!(
        NloProcess::new(&[], &evaluated, &QuarkLineProvider),
        Err(NloError::NoBorn)
    ));
    let sets: Vec<DiagramSet> = ["e+ e- > u u~", "e+ e- > d d~ h"]
        .iter()
        .flat_map(|line| {
            let card =
                parse_proc_card(&format!("generate {line}"), &ParsingOptions::default()).unwrap();
            generate_from_proc_card(&card, &model).unwrap()
        })
        .collect();
    let error = NloProcess::new(&sets, &evaluated, &QuarkLineProvider)
        .err()
        .unwrap();
    assert!(
        matches!(&error, NloError::SeveralBornOrders { first, other }
            if first == "QED=2" && other == "QED=3"),
        "{error}"
    );

    let drell_yan = process("u u~ > e+ e-");
    assert!(matches!(
        FixedBeamNlo::new(
            &drell_yan,
            FixedBeams::massless(500.0),
            renormalisation(91.0),
            &card_without_parton_cuts()
        ),
        Err(FixedBeamError::ColouredBeam(_))
    ));
}

// ---------------------------------------------------------------------------
// Cuts

/// A card that cuts on partons and not on jets is refused with every such field named;
/// one that cuts on leptons only is compiled over them.
///
/// Catches a parton cut that is ignored, or applied to a real point and not to its
/// Born, which the uncut two-jet rate cannot see.
#[test]
fn cuts_on_partons_are_refused_by_name() {
    let jets = process("e+ e- > j j");
    let refusal = |card: &RunCard| match FixedBeamNlo::new(
        &jets,
        FixedBeams::massless(500.0),
        renormalisation(91.0),
        card,
    ) {
        Err(FixedBeamError::Observable(ObservableError::PartonCuts(fields))) => fields,
        Err(other) => panic!("{other}"),
        Ok(_) => panic!("the card was accepted"),
    };
    let names = |card: &RunCard| -> Vec<&str> { refusal(card).iter().map(|c| c.field).collect() };
    assert_eq!(names(&RunCard::default()), ["drjj", "draj", "drjl"]);
    let inclusive = "0 = ptj\n-1 = etaj\n0 = drjj\n0 = draj\n0 = drjl\n";
    for (field, value) in [
        ("ptjmax", 100.0),
        ("etajmin", 0.5),
        ("ej", 1.0),
        ("etab", 2.0),
        ("drjl", 0.1),
        ("mmjj", 5.0),
        ("mmjjmax", 50.0),
        ("ptj1min", 5.0),
        ("htjmin", 3.0),
        ("dsqrt_shat", 10.0),
        ("dsqrt_shatmax", 0.0),
    ] {
        let card = RunCard::parse(&format!("{inclusive}{value} = {field}\n")).unwrap();
        assert_eq!(names(&card), [field]);
    }
    let text = ObservableError::PartonCuts(refusal(&RunCard::default())).to_string();
    assert!(
        text.contains("drjj = 0.4 (set 0)") && text.contains("drjl = 0.4 (set 0)"),
        "{text}"
    );

    let muons = Legs::new(&[-11, 11], &[2, -13, -2, 13]);
    let evaluated = jets.evaluated();
    let cuts = ColourlessCuts::compile(&card_without_parton_cuts(), &muons, evaluated).unwrap();
    let pair = |pt: f64| {
        [
            Momentum::new(pt, pt, 0.0, 0.0),
            Momentum::new(pt, -pt, 0.0, 0.0),
        ]
    };
    let accepts = |pt: f64| {
        cuts.accepts(&FinalState {
            colourless: &pair(pt),
            partons: &[],
        })
    };
    assert!(accepts(11.0));
    assert!(!accepts(9.0), "the default ptl is 10 GeV");
}

/// On `u ū → e+ e− g` the leptons recoil against the gluon in the real event and have
/// no transverse momentum in either mapped one. An observable that asks for some
/// keeps `R` alone, its complement the dipoles alone.
///
/// Catches an observable read on the real momenta for the dipoles. No process with
/// colourless beams can: its dipoles are final–final, whose maps move no colourless
/// leg.
#[test]
fn each_dipole_is_counted_on_its_own_mapped_momenta() {
    let drell_yan = process("u u~ > e+ e-");
    let bound = drell_yan.bind(renormalisation(91.0)).unwrap();
    let real = &bound.real[0];
    assert_eq!(real.term().legs().to_string(), "2 -2 > -11 11 21");
    let by_hand = ByHand::new(&drell_yan, real, 91.0);
    let mut scratch = PointScratch::default();
    let mut rng = ChaCha8Rng::seed_from_u64(11);
    let recoiling = |p: &[Momentum]| {
        let sum = p[0] + p[1];
        sum.px().hypot(sum.py()) > 1e-3
    };
    let at_rest = |p: &[Momentum]| !recoiling(p);
    for _ in 0..10 {
        let mut momenta = beams_along_z(500.0);
        momenta.extend(rambo_massless(500.0, 3, &mut rng));
        let (r, dipoles) = by_hand.eval(&momenta);
        let dipoles: f64 = dipoles.iter().map(|d| d.value).sum();
        close(real.eval(&momenta, &recoiling, &mut scratch), r, 1e-12, "R");
        close(
            real.eval(&momenta, &at_rest, &mut scratch),
            -dipoles,
            1e-12,
            "-ΣD",
        );
        close(
            real.eval(&momenta, &accept_all, &mut scratch),
            r - dipoles,
            1e-9,
            "R - ΣD",
        );
    }
}

/// The observable is given laboratory momenta. Beams of 200 and 50 GeV boost the
/// centre of mass; the matrix element does not notice.
#[test]
fn observables_read_the_laboratory_frame() {
    let muons = process("e+ e- > mu+ mu-");
    let values = |energies: [f64; 2], pz: f64| {
        let observable = move |p: &[Momentum]| ((p[0] + p[1]).pz() - pz).abs() < 1e-9;
        let integrand = FixedBeamNlo::with_observables(
            &muons,
            FixedBeams::new(energies, [0.0; 2]),
            renormalisation(91.0),
            &|_| Ok(Arc::new(observable)),
        )
        .unwrap();
        integrand.value_in_channel(0, &[0.3, 0.7])
    };
    let symmetric = values([100.0, 100.0], 0.0);
    assert!(symmetric > 0.0);
    close(values([200.0, 50.0], 150.0), symmetric, 1e-12, "boosted");
    assert_eq!(values([200.0, 50.0], 0.0), 0.0);
}

// ---------------------------------------------------------------------------
// Points

/// A real subprocess with its dipoles, compiled here and not taken from a process.
pub(super) struct ByHand {
    compiled: Arc<RealSubprocess>,
    evaluated: EvaluatedModel,
}

impl ByHand {
    /// The subprocess of `real` at `μR = mu_r`.
    pub(super) fn new(process: &NloProcess, real: &BoundReal, mu_r: f64) -> Self {
        let mut evaluated = EvaluatedModel::from_model(sm_model(SMRestrict::Default));
        let orders = [("QCD".to_owned(), 0), ("QED".to_owned(), 2)].into();
        assert_eq!(evaluated.alpha_s(), process.evaluated().alpha_s());
        let compiled = Subprocesses::new(&evaluated, &orders)
            .real(real.term().legs())
            .unwrap();
        evaluated
            .set_alpha_s(renormalisation(mu_r).alpha_s())
            .unwrap();
        Self {
            compiled,
            evaluated,
        }
    }

    /// `R` and every dipole.
    pub(super) fn eval(&self, momenta: &[Momentum]) -> (f64, Vec<MappedDipole>) {
        let bound = self.compiled.bind(&self.evaluated).unwrap();
        let mut scratch = SubtractionScratch::default();
        let r = bound.eval_real(momenta, &mut scratch);
        let dipoles = bound.eval_dipoles(momenta, &mut scratch);
        (r, dipoles.to_vec())
    }
}

/// The value of a real-emission channel is
///
/// ```text
/// 1/(2s) · 1/4 · (2π)^{−5} · ½/g · (R − ΣD),   g = ½ Σ_d 1/w_d,
/// w_d = π/2 · 2p̃_ij·p̃_k (1 − y)/4 · 2√y · 2π,
/// ```
///
/// written out here from the mapped momenta.
///
/// Catches a wrong flux, average, power of `2π`, sign of the dipole sum, sampling
/// density, or an `αs` other than that at `μR` in the matrix elements. The factors are
/// also in the integral, but there two could cancel.
#[test]
fn real_emission_points_are_the_subtracted_matrix_element() {
    let (sqrt_s, mu_r) = (300.0, 45.0);
    let process = process("e+ e- > u u~");
    let card = card_without_parton_cuts();
    let integrand = FixedBeamNlo::new(
        &process,
        FixedBeams::massless(sqrt_s),
        renormalisation(mu_r),
        &card,
    )
    .unwrap();
    let default = process.evaluated().alpha_s().unwrap();
    assert!((renormalisation(mu_r).alpha_s() / default - 1.0).abs() > 0.05);
    let by_hand = ByHand::new(&process, &integrand.process.real[0], mu_r);
    let mut rng = ChaCha8Rng::seed_from_u64(5);
    let mut seen = 0;
    for (n, channel) in integrand.channels.iter().enumerate() {
        if channel.part != Part::Real {
            continue;
        }
        seen += 1;
        for _ in 0..10 {
            let u: Vec<f64> = (0..integrand.channel_grid_ndim(n))
                .map(|_| rng.random())
                .collect();
            let out = channel.map.draw_in_channel(channel.draw, &u).momenta;
            let mut momenta = beams_along_z(sqrt_s);
            momenta.extend_from_slice(&out);
            let (r, dipoles) = by_hand.eval(&momenta);
            let dipoles: f64 = dipoles.iter().map(|d| d.value).sum();
            let volume = |emitter: usize, spectator: usize| {
                let map = FinalFinal::map(&out[emitter], &out[2], &out[spectator]);
                let hard = (map.emitter + map.spectator).m2();
                PI / 2.0 * hard * (1.0 - map.y) / 4.0 * 2.0 * map.y.sqrt() * 2.0 * PI
            };
            let density = 0.5 * (1.0 / volume(0, 1) + 1.0 / volume(1, 0));
            let prefactor = 1.0 / (2.0 * sqrt_s * sqrt_s) / 4.0 * (2.0 * PI).powi(-5);
            let want = prefactor * 0.5 / density * (r - dipoles);
            close(
                integrand.value_in_channel(n, &u),
                want,
                1e-8,
                "channel value",
            );
            let mut shares = [0.0; SIGN_SHARES];
            let value = integrand.value_in_channel_shared(n, &u, &mut shares);
            assert_eq!(shares.iter().sum::<f64>(), value);
            assert_eq!(shares[4 + usize::from(value < 0.0)], value);
        }
    }
    assert_eq!(seen, 2, "one channel per dipole");
}

/// `V + ⟨I⟩ = 2 C_F · αs(μR)/2π · B` at every point and every `μR` (equation `ee2`),
/// and zero without a coloured leg.
///
/// Catches either term missing, the two given different scales or Born values, and a
/// coupling not read at `μR`. The logarithms of `μR` cancel only between them.
#[test]
fn one_loop_points_do_not_depend_on_the_scale() {
    let mut rng = ChaCha8Rng::seed_from_u64(3);
    let mut scratch = PointScratch::default();
    for (line, coefficient) in [("e+ e- > j j", 2.0 * C_F), ("e+ e- > mu+ mu-", 0.0)] {
        let process = process(line);
        for mu_r in [12.0, 91.0, 700.0] {
            let renormalisation = renormalisation(mu_r);
            for born in process.bind(renormalisation).unwrap().born {
                let mut momenta = beams_along_z(200.0);
                momenta.extend(rambo_massless(200.0, 2, &mut rng));
                let point = born.point(&momenta, &mut scratch);
                assert!(point.born > 0.0);
                let got = born.one_loop(&point).expect("a closed form has a value");
                let want = coefficient * renormalisation.alpha_s() / (2.0 * PI) * point.born;
                assert!(
                    (got - want).abs() <= 1e-11 * point.born,
                    "{line} at {mu_r}: {got:e} against {want:e}"
                );
            }
        }
    }
}

/// The quark form factor with an error `off` in its single pole, or no value but `NaN` for
/// that error, and a stated rounding bound, both in units of the Born.
#[derive(Clone, Copy, Debug)]
struct Inexact {
    off: f64,
    bound: f64,
}

impl VirtualProvider for Inexact {
    fn amplitude(
        &self,
        born: &DiagramSet,
        model: &EvaluatedModel,
    ) -> Result<Box<dyn VirtualAmplitude>, VirtualRefusal> {
        assert!(matches!(
            QuarkLineProvider.admit(born, model)?,
            QuarkFormFactor::TimeLike { legs: [2, 3] }
        ));
        Ok(Box::new(*self))
    }
}

impl VirtualAmplitude for Inexact {
    fn interference(&self, momenta: &[Momentum], born: f64, mu_r2: f64) -> LaurentCoefficients {
        let exact = QuarkFormFactor::TimeLike { legs: [2, 3] };
        let mut v = exact.interference(momenta, born, mu_r2);
        v.single_pole += self.off * born;
        if self.off.is_nan() {
            v.finite = f64::NAN;
        }
        v
    }

    fn rounding_bound(&self, _: &[Momentum], born: f64, _: f64) -> f64 {
        self.bound * born
    }
}

/// The debug assertion on the poles holds a provider to the accuracy it states, and
/// accepts a missing value only from one that announces it.
///
/// Catches an assertion that no longer fires, that ignores the bound, and one that stops
/// a run at a point the provider declines.
#[test]
#[cfg(debug_assertions)]
fn the_poles_cancel_to_the_accuracy_the_provider_states() {
    let model = sm_model(SMRestrict::Default);
    let card = parse_proc_card("generate e+ e- > u u~", &ParsingOptions::default()).unwrap();
    let sets = generate_from_proc_card(&card, &model).unwrap();
    let evaluated = EvaluatedModel::from_model(model);
    let mut momenta = beams_along_z(500.0);
    momenta.extend(rambo_massless(500.0, 2, &mut ChaCha8Rng::seed_from_u64(3)));
    let value = |off: f64, bound: f64| {
        let process = NloProcess::new(&sets, &evaluated, &Inexact { off, bound }).unwrap();
        let bound = process.bind(renormalisation(91.0)).unwrap();
        let evaluate = || {
            let mut scratch = PointScratch::default();
            bound.born[0].one_loop(&bound.born[0].point(&momenta, &mut scratch))
        };
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(evaluate)).ok()
    };
    // `None` is a run stopped, `Some(None)` a point without a value.
    let exact = value(0.0, 0.0).expect("the closed form cancels");
    assert_eq!(value(1e-6, 1e-5), Some(exact));
    assert_eq!(value(1e-6, 1e-7), None);
    assert_eq!(value(1e-6, 0.0), None);
    assert_eq!(value(0.1, 1e-5), None);
    assert_eq!(value(f64::NAN, f64::INFINITY), Some(None));
    assert_eq!(value(f64::NAN, 1e-5), None);
    assert_eq!(value(f64::NAN, f64::NAN), None);
}

/// The quark form factor, with no value where the first outgoing leg goes against the first
/// beam.
#[derive(Clone, Copy, Debug)]
struct Forward;

impl VirtualProvider for Forward {
    fn amplitude(
        &self,
        born: &DiagramSet,
        model: &EvaluatedModel,
    ) -> Result<Box<dyn VirtualAmplitude>, VirtualRefusal> {
        QuarkLineProvider.admit(born, model)?;
        Ok(Box::new(*self))
    }
}

impl VirtualAmplitude for Forward {
    fn interference(&self, momenta: &[Momentum], born: f64, mu_r2: f64) -> LaurentCoefficients {
        let exact = QuarkFormFactor::TimeLike { legs: [2, 3] };
        let mut v = exact.interference(momenta, born, mu_r2);
        if momenta[2].pz() < 0.0 {
            v.finite = f64::NAN;
        }
        v
    }

    fn rounding_bound(&self, momenta: &[Momentum], _: f64, _: f64) -> f64 {
        if momenta[2].pz() < 0.0 {
            f64::INFINITY
        } else {
            0.0
        }
    }
}

/// A point the provider has no value for is worth zero in the one-loop part and is counted,
/// and nothing else changes. A run reports the points of that run.
///
/// Catches a `NaN` in the sum, a point dropped uncounted or counted twice, a loss in another
/// part, and a count carried over from an earlier run of the same integrand.
#[test]
fn points_without_a_virtual_are_counted_and_contribute_nothing() {
    let whole = process("e+ e- > j j");
    let model = whole.evaluated().model().clone();
    let card = parse_proc_card("generate e+ e- > j j", &ParsingOptions::default()).unwrap();
    let sets = generate_from_proc_card(&card, &model).unwrap();
    let forward = NloProcess::new(&sets, whole.evaluated(), &Forward).unwrap();
    let [whole, forward] = [&whole, &forward].map(|process| {
        let beams = FixedBeams::massless(500.0);
        let card = card_without_parton_cuts();
        FixedBeamNlo::new(process, beams, renormalisation(91.0), &card).unwrap()
    });

    let mut rng = ChaCha8Rng::seed_from_u64(29);
    let (mut asked, mut lost) = (0, 0);
    for (n, (part, _)) in whole.labels().iter().enumerate() {
        for _ in 0..40 {
            let u: Vec<f64> = (0..whole.channel_grid_ndim(n))
                .map(|_| rng.random())
                .collect();
            let [all, some] = [&whole, &forward].map(|i| i.value_in_channel(n, &u));
            if *part == Part::OneLoop {
                asked += 1;
                if some == 0.0 && all != 0.0 {
                    lost += 1;
                    continue;
                }
            }
            assert_eq!(some, all, "{part}");
        }
    }
    assert!(0 < lost && lost < asked, "{lost} of {asked}");
    let expected = |without_value| VirtualPoints {
        evaluated: asked,
        without_value,
    };
    assert_eq!(whole.process.virtual_points(), expected(0));
    assert_eq!(forward.process.virtual_points(), expected(lost));

    let budget = Budget::Fixed {
        neval: 6000,
        niter: 2,
    };
    let sigma = forward.integrate(budget, 3, &StopSignal::default());
    let total = forward.process.virtual_points();
    let of_this_run = VirtualPoints {
        evaluated: total.evaluated - asked,
        without_value: total.without_value - lost,
    };
    assert_eq!(sigma.virtual_points, of_this_run);
    assert!((0.2..0.8).contains(&sigma.virtual_points.lost()));
    assert!(sigma.nlo().value.is_finite() && sigma.part(Part::OneLoop).sigma.value > 0.0);
}

// ---------------------------------------------------------------------------
// The emission map

/// Outgoing momenta are massless and add up to the centre-of-mass energy, and the
/// density at each point is the reciprocal of its weight.
fn check_points(map: &dyn Channel<f64>, sqrt_s: f64, rng: &mut ChaCha8Rng) {
    let s = sqrt_s * sqrt_s;
    let rest = Momentum::new(-sqrt_s, 0.0, 0.0, 0.0);
    for _ in 0..50 {
        let u: Vec<f64> = (0..map.ndim()).map(|_| rng.random()).collect();
        let point = map.sample(&u);
        let sum = point.momenta.iter().fold(rest, |a, p| a + *p);
        assert!(sum.e().abs() + sum.p3() < 1e-9 * sqrt_s, "{sum:?}");
        assert!(point.momenta.iter().all(|p| p.m2().abs() < 1e-9 * s));
        close(
            map.density(&point.momenta) * point.weight,
            1.0,
            1e-6,
            "density × weight",
        );
    }
}

/// Every single channel has the volume of three- and four-body phase space, wherever
/// the emitter, the gluon and the spectator stand among the legs.
///
/// Catches a wrong Jacobian and a leg put back in the wrong place. The volume of the
/// mixture of all channels would not do: without the `√y` it is right to a percent,
/// the errors of its three terms compensating, where one channel is 4/3 of it.
#[test]
fn emission_channels_sample_the_whole_phase_space() {
    let sqrt_s: f64 = 400.0;
    let s = sqrt_s * sqrt_s;
    let evaluated = EvaluatedModel::from_model(sm_model(SMRestrict::Default));
    let mut rng = ChaCha8Rng::seed_from_u64(17);
    for (outgoing, volume) in [
        // `(π/2)^{n−1} s^{n−2} / Γ(n)Γ(n−1)`.
        (vec![2, -2, 21], (PI / 2.0).powi(2) * s / 2.0),
        (vec![2, -11, -2, 21], (PI / 2.0).powi(3) * s * s / 12.0),
        (vec![21, 2, 11, -2], (PI / 2.0).powi(3) * s * s / 12.0),
    ] {
        let real = Legs::new(&[-11, 11], &outgoing);
        let dipoles = crate::nlo::subtraction::dipoles(&real, &evaluated).unwrap();
        assert_eq!(dipoles.len(), 3, "each pair of the three partons");
        for dipole in &dipoles {
            let born = RamboChannel::new(sqrt_s, vec![0.0; outgoing.len() - 1]);
            let map = FinalFinalChannel::new(dipole, Box::new(born)).unwrap();
            check_points(&map, sqrt_s, &mut rng);
            let n = 20_000;
            let (mut mean, mut square) = (0.0_f64, 0.0_f64);
            for _ in 0..n {
                let u: Vec<f64> = (0..map.ndim()).map(|_| rng.random()).collect();
                let weight = map.sample(&u).weight / volume;
                mean += weight / n as f64;
                square += weight * weight / n as f64;
            }
            let error = (square / n as f64).sqrt();
            assert!(
                error < 0.02 && (mean - 1.0).abs() < 4.0 * error,
                "{outgoing:?}, {dipole:?}: {mean} ± {error} of the volume"
            );
        }
    }
}

/// Channels on top of the diagram maps of `e+ e− → u ū μ+ μ−`, whose densities tell
/// the quark from the antiquark, are normalised at their own points.
///
/// Catches a density read with emitter and spectator exchanged, which a Born map
/// symmetric in the two, that of every other test here, does not see.
#[test]
fn emission_channels_read_the_born_density_at_the_mapped_point() {
    let sqrt_s = 400.0;
    let evaluated = EvaluatedModel::from_model(sm_model(SMRestrict::Default));
    let orders = [("QCD".to_owned(), 0), ("QED".to_owned(), 4)].into();
    let legs = Legs::new(&[-11, 11], &[2, -2, -13, 13]);
    let born = Subprocesses::new(&evaluated, &orders)
        .born(&legs)
        .unwrap()
        .unwrap();
    let real = Legs::new(&[-11, 11], &[2, -2, -13, 13, 21]);
    let mut rng = ChaCha8Rng::seed_from_u64(23);
    let mut asymmetric = 0;
    for dipole in crate::nlo::subtraction::dipoles(&real, &evaluated).unwrap() {
        if dipole.born != legs {
            continue;
        }
        for map in born_maps(born.diagrams(), &evaluated, sqrt_s) {
            let mut momenta = rambo_massless(sqrt_s, 4, &mut rng);
            let density = map.density(&momenta);
            momenta.swap(0, 1);
            asymmetric += usize::from((map.density(&momenta) / density - 1.0).abs() > 0.1);
            let map = FinalFinalChannel::new(&dipole, Box::new(map)).unwrap();
            check_points(&map, sqrt_s, &mut rng);
        }
    }
    assert!(asymmetric > 0);
}

// ---------------------------------------------------------------------------
// The two-jet rate

/// `σ(e+ e− → q q̄)` in pb for massless quarks of flavours `quarks`: three colours
/// times the `γ`/`Z` helicity amplitudes, `πα²/s · Σ_ij |Q_e Q_q + g_i g_j χ|²`.
pub(in crate::nlo) fn closed_form_lo(
    sqrt_s: f64,
    quarks: &[i64],
    evaluated: &EvaluatedModel,
) -> f64 {
    let param = |name: &str| evaluated.param_values[name].re;
    let (alpha, mz, wz, sw2) = (param("aEW"), param("MZ"), param("WZ"), param("sw2"));
    let s = sqrt_s * sqrt_s;
    let chi = Complex64::new(s, 0.0) / Complex64::new(s - mz * mz, mz * wz) / (sw2 * (1.0 - sw2));
    let couplings = |t3: f64, charge: f64| [t3 - charge * sw2, -charge * sw2];
    quarks
        .iter()
        .map(|q| {
            let (t3, charge) = if q % 2 == 0 {
                (0.5, 2.0 / 3.0)
            } else {
                (-0.5, -1.0 / 3.0)
            };
            let mut sum = 0.0;
            for e in couplings(-0.5, -1.0) {
                for q in couplings(t3, charge) {
                    sum += (chi * e * q - charge).norm_sqr();
                }
            }
            GEV2_TO_PB * PI * alpha * alpha / s * sum
        })
        .sum()
}

/// Seeds of one configuration combined by their unweighted mean.
pub(in crate::nlo) struct Sweep {
    pub(in crate::nlo) mean: f64,
    /// Error of the mean from the quoted errors.
    pub(in crate::nlo) quoted: f64,
    /// Error of the mean from the scatter of the seeds.
    scatter: f64,
}

impl Sweep {
    pub(in crate::nlo) fn of(seeds: &[Estimate]) -> Self {
        let n = seeds.len() as f64;
        let mean = seeds.iter().map(|e| e.value).sum::<f64>() / n;
        let squares: f64 = seeds.iter().map(|e| (e.value - mean).powi(2)).sum();
        Self {
            mean,
            quoted: seeds.iter().map(|e| e.error * e.error).sum::<f64>().sqrt() / n,
            scatter: (squares / (n - 1.0) / n).sqrt(),
        }
    }

    /// `χ²/dof` of the seeds about their mean, with one common error.
    pub(in crate::nlo) fn chi2_per_dof(&self) -> f64 {
        (self.scatter / self.quoted).powi(2)
    }

    pub(in crate::nlo) fn pull(&self, want: f64) -> f64 {
        (self.mean - want) / self.quoted
    }
}

pub(super) fn run(
    integrand: &FixedBeamNlo,
    (neval, niter): (usize, usize),
    seeds: std::ops::Range<u64>,
) -> Vec<NloCrossSection> {
    seeds
        .map(|seed| {
            integrand.integrate(Budget::Fixed { neval, niter }, seed, &StopSignal::default())
        })
        .collect()
}

/// Near, below and above the `Z` pole, each with its own `μR ≠ √s`.
const ENERGIES: [(f64, f64); 3] = [(35.0, 20.0), (91.188, 91.188), (500.0, 300.0)];

/// A sweep of `runs` read as the four numbers that have a closed form, each against
/// it: `σ_LO/σ_LO^exact`, and the Born-kinematics correction, the real part and
/// `K − 1` in units of their expected values.
fn against_closed_forms(runs: &[NloCrossSection], lo: f64, alpha_s: f64) -> [Sweep; 4] {
    let unit = C_F * alpha_s / (2.0 * PI) * lo;
    let scaled = |by: f64, f: &dyn Fn(&NloCrossSection) -> Estimate| {
        let seeds: Vec<Estimate> = runs
            .iter()
            .map(|r| {
                let e = f(r);
                Estimate {
                    value: e.value / by,
                    error: (e.error / by).abs(),
                }
            })
            .collect();
        Sweep::of(&seeds)
    };
    [
        scaled(lo, &|r| r.lo()),
        scaled(2.0 * unit, &|r| r.part(Part::OneLoop).sigma),
        scaled(-0.5 * unit, &|r| r.part(Part::Real).sigma),
        scaled(alpha_s / PI, &|r| {
            let k = r.k_factor();
            Estimate {
                value: k.value - 1.0,
                ..k
            }
        }),
    ]
}

/// Sweep `seeds` at one energy and print, per seed and then combined, every number
/// with a closed form.
fn sweep(
    process: &NloProcess,
    (sqrt_s, mu_r): (f64, f64),
    budget: (usize, usize),
    seeds: std::ops::Range<u64>,
    technical_cut: f64,
) -> (Vec<NloCrossSection>, [Sweep; 4]) {
    let renormalisation = renormalisation(mu_r);
    let mut integrand = FixedBeamNlo::new(
        process,
        FixedBeams::massless(sqrt_s),
        renormalisation,
        &card_without_parton_cuts(),
    )
    .unwrap();
    integrand.set_technical_cut(technical_cut);
    let quarks = massless_quarks(process.evaluated());
    let lo = closed_form_lo(sqrt_s, &quarks, process.evaluated());
    let start = std::time::Instant::now();
    let runs = run(&integrand, budget, seeds.clone());
    let n = runs.len() as u64;
    let real_points: u64 = integrand
        .channels
        .iter()
        .enumerate()
        .filter(|(_, c)| c.part == Part::Real)
        .flat_map(|(j, _)| runs.iter().map(move |r| r.report.channel_points[j]))
        .sum();
    println!(
        "sqrt(s) = {sqrt_s}, muR = {mu_r}, alpha_s = {:.6}, cut = {technical_cut:e}, \
         sigma_LO exact = {lo:.4} pb, budget {budget:?}; a seed: {} points ({} real), {:.2} s",
        renormalisation.alpha_s(),
        runs.iter().map(|r| r.report.points).sum::<u64>() / n,
        real_points / n,
        start.elapsed().as_secs_f64() / n as f64,
    );
    for (seed, r) in seeds.zip(&runs).take(5) {
        let show = |e: Estimate| format!("{:.4} ± {:.4}", e.value, e.error);
        println!(
            "  seed {seed}: LO {}, B+V+I {}, R-D {} (|w| {:.4}), NLO {}, K {:.5} ± {:.5}, \
             iteration chi2/dof {:.2} {:.2}",
            show(r.lo()),
            show(r.born_kinematics()),
            show(r.part(Part::Real).sigma),
            r.part(Part::Real).modulus,
            show(r.nlo()),
            r.k_factor().value,
            r.k_factor().error,
            r.part(Part::Born).chi2_per_dof.unwrap_or(f64::NAN),
            r.part(Part::Real).chi2_per_dof.unwrap_or(f64::NAN),
        );
    }
    let results = against_closed_forms(&runs, lo, renormalisation.alpha_s());
    for (name, s) in ["LO", "V+I", "R-D", "K-1"].iter().zip(&results) {
        println!(
            "  {name}: {:.6} ± {:.6} of expected, scatter {:.6}, pull {:+.2}, seed chi2/dof {:.2}",
            s.mean,
            s.quoted,
            s.scatter,
            s.pull(1.0),
            s.chi2_per_dof()
        );
    }
    (runs, results)
}

/// Each number within four of its errors of its closed form, that error no larger
/// than `at_most`, and the scatter of the seeds neither above nor below what they
/// quote: `χ²/dof` of four degrees of freedom is outside `0.03`–`5` once in 400.
#[track_caller]
fn assert_agreement(results: &[Sweep; 4], at_most: [f64; 4], what: &str) {
    for ((name, s), at_most) in ["σ_LO", "V + I", "R - ΣD", "K - 1"]
        .iter()
        .zip(results)
        .zip(at_most)
    {
        assert!(
            s.quoted < at_most,
            "{what}, {name}: error {} says nothing",
            s.quoted
        );
        assert!(
            s.pull(1.0).abs() < 4.0,
            "{what}, {name}: {} ± {} of its closed form",
            s.mean,
            s.quoted
        );
        let chi2 = s.chi2_per_dof();
        assert!(
            (0.03..5.0).contains(&chi2),
            "{what}, {name}: seed χ²/dof {chi2}"
        );
    }
}

/// The two-jet rate below, on and above the `Z` pole, five seeds each: `σ_LO`, the
/// Born-kinematics correction `2 C_F αs/2π` and the real part `−½ C_F αs/2π` against
/// their own closed forms, then `K = 1 + αs/π`.
///
/// Catches a wrong finite constant or factor in any part, those that compensate in
/// the sum included, a missing or double-counted flavour, and an `αs` that is not
/// `αs(μR)`. Blind to every term with an incoming parton, and to what a uniform
/// factor on `B`, `V`, `I`, `R` and `D` and on the closed form would share: none is
/// known, the closed form using only the model's parameters.
#[test]
fn two_jet_rate_matches_each_closed_form() {
    let process = process("e+ e- > j j");
    for (sqrt_s, mu_r) in ENERGIES {
        let (runs, results) = sweep(&process, (sqrt_s, mu_r), (40_000, 6), 1..6, TECHNICAL_CUT);
        let what = format!("√s = {sqrt_s}");
        assert_agreement(&results, [1e-3, 4e-3, 2e-2, 8e-3], &what);
        for r in &runs {
            assert_eq!(r.terms.len(), 12, "three parts of four flavours");
            for part in &r.parts {
                let terms = r.terms.iter().filter(|t| t.part == part.part);
                let sum = Estimate::sum(terms.map(|t| t.sigma));
                close(sum.value, part.sigma.value, 1e-12, "sum of the terms");
                close(sum.error, part.sigma.error, 1e-12, "error of the terms");
            }
            close(r.parts[0].modulus, r.lo().value, 1e-12, "|B|");
            let real = r.part(Part::Real);
            assert!(real.modulus > real.sigma.value.abs());
        }
        for quark in massless_quarks(process.evaluated()) {
            let of_quark = |r: &NloCrossSection| {
                r.terms
                    .iter()
                    .find(|t| t.part == Part::Born && t.subprocess.pdg().contains(&quark))
                    .unwrap()
                    .sigma
            };
            let seeds: Vec<Estimate> = runs.iter().map(of_quark).collect();
            let pull =
                Sweep::of(&seeds).pull(closed_form_lo(sqrt_s, &[quark], process.evaluated()));
            assert!(pull.abs() < 4.0, "{what}: flavour {quark} off by {pull} σ");
        }
    }
}

/// Four times the points at the `Z` pole: the errors halve and every mean stays on
/// its closed form.
///
/// Catches a region the smaller budget misses consistently, which five agreeing seeds
/// do not show.
#[test]
fn two_jet_rate_does_not_move_with_the_budget() {
    let process = process("e+ e- > j j");
    let (_, results) = sweep(&process, ENERGIES[1], (160_000, 6), 1..6, TECHNICAL_CUT);
    assert_agreement(&results, [5e-4, 2e-3, 1e-2, 4e-3], "larger budget");
}

/// The same seeds with the technical cut a hundred times larger and smaller. What a
/// cut `δ` removes scales as `√δ`; at `1e-2` it is seen. In units of the real part it
/// moves by `+1.0e-3` at `1e-11`, `+5e-5` at `1e-7` and `−4.4e-2` at `1e-2`.
///
/// Catches a technical cut that removes a part of the cross section, or rounding let
/// in below it.
#[test]
fn the_technical_cut_is_immaterial() {
    let process = process("e+ e- > j j");
    let real = |cut: f64| {
        let (_, [_, _, real, _]) = sweep(&process, ENERGIES[1], (40_000, 6), 1..4, cut);
        real.mean
    };
    let reference = real(TECHNICAL_CUT);
    for cut in [1e-11, 1e-7] {
        let shift = real(cut) - reference;
        assert!(shift.abs() < 4e-3, "at {cut:e} the real part moves {shift}");
    }
    let shift = real(1e-2) - reference;
    assert!(shift.abs() > 2e-2, "at 1e-2 it moves only {shift}");
}

/// Without a coloured leg the correction is zero, and the leading order, here under
/// the default lepton cuts, is that of the leading-order integrand.
///
/// Catches a cut compiled over the wrong legs, and a run with an empty real part or a
/// vanishing channel that does not finish.
#[test]
fn a_colourless_process_has_its_leading_order_rate() {
    use crate::cuts::Cuts;
    use crate::hadronic::{process_external_legs, FixedBeamIntegrand};
    use crate::helas::eval::BoundAmplitude;

    let muons = process("e+ e- > mu+ mu-");
    let card = card_without_parton_cuts();
    let beams = FixedBeams::massless(60.0);
    let nlo = FixedBeamNlo::new(&muons, beams, renormalisation(60.0), &card).unwrap();
    let result = &run(&nlo, (20_000, 6), 1..2)[0];
    assert_eq!(result.nlo(), result.lo());
    assert_eq!(result.k_factor().value, 1.0);
    assert_eq!(result.part(Part::Real).modulus, 0.0);

    let evaluated = muons.evaluated();
    let evaluator = muons.born()[0].correlated().evaluator();
    let amplitude = BoundAmplitude::<f64>::bind(evaluator, evaluated);
    let legs = process_external_legs(evaluator, evaluated.model(), evaluated);
    let cuts = Cuts::compile(&card, &legs).unwrap();
    let average = muons.born()[0].average();
    let lo = FixedBeamIntegrand::new(vec![&amplitude], &cuts, beams, vec![0.0; 2], average);
    let (sigma, error) = lo.integrate(20_000, 6, 1);
    let uncut = {
        let accept: Arc<dyn Observable> = Arc::new(accept_all);
        let nlo = FixedBeamNlo::with_observables(&muons, beams, renormalisation(60.0), &|_| {
            Ok(accept.clone())
        })
        .unwrap();
        run(&nlo, (20_000, 6), 1..2)[0].lo().value
    };
    let pull = (result.lo().value - sigma) / result.lo().error.hypot(error);
    assert!(error < 0.01 * sigma && pull.abs() < 4.0, "pull {pull}");
    assert!(uncut > 1.05 * sigma, "the cuts act: {sigma} of {uncut}");
}

/// Three energies and two budgets eight apart, with twenty seeds and then with
/// hundreds, and the technical cut over eight decades.
#[test]
#[ignore = "minutes; prints the convergence study"]
fn two_jet_rate_converges() {
    let process = process("e+ e- > j j");
    for energy in ENERGIES {
        for budget in [(20_000, 6), (160_000, 6)] {
            sweep(&process, energy, budget, 100..120, TECHNICAL_CUT);
        }
    }
    for cut in [1e-11, 1e-9, 1e-7, 1e-5, 1e-3] {
        sweep(&process, ENERGIES[1], (160_000, 6), 100..105, cut);
    }
    for energy in ENERGIES {
        sweep(&process, energy, (20_000, 6), 1000..1200, TECHNICAL_CUT);
        sweep(&process, energy, (160_000, 6), 1000..1100, TECHNICAL_CUT);
    }
}

/// The spread of the real part's weights under flat sampling and under the emission
/// channels, neither with an adapted grid.
#[test]
#[ignore = "prints a comparison of sampling efficiencies"]
fn emission_channels_against_flat_sampling() {
    let sqrt_s = 91.188;
    let process = process("e+ e- > u u~");
    let bound = process.bind(renormalisation(sqrt_s)).unwrap();
    let real = &bound.real[0];
    let integrand = FixedBeamNlo::new(
        &process,
        FixedBeams::massless(sqrt_s),
        renormalisation(sqrt_s),
        &card_without_parton_cuts(),
    )
    .unwrap();
    let emission = &integrand
        .channels
        .iter()
        .find(|c| c.part == Part::Real)
        .unwrap()
        .map;
    let flat = MultiChannel::uniform(vec![
        Box::new(RamboChannel::new(sqrt_s, vec![0.0; 3])) as Box<dyn Channel<f64>>
    ]);
    let mut scratch = PointScratch::default();
    for (name, map) in [("flat", &flat), ("emission", emission.as_ref())] {
        for seed in 0..3 {
            let mut rng = ChaCha8Rng::seed_from_u64(seed);
            let (mut sum, mut square, mut largest) = (0.0, 0.0, 0.0_f64);
            let mut n = 0;
            for stop in [10_000, 100_000, 1_000_000] {
                while n < stop {
                    n += 1;
                    let u: Vec<f64> = (0..map.channel_ndim()).map(|_| rng.random()).collect();
                    let k = n % map.alphas().len();
                    let out = map.draw_in_channel(k, &u).momenta;
                    let mut momenta = beams_along_z(sqrt_s);
                    momenta.extend_from_slice(&out);
                    let value = real.eval(&momenta, &accept_all, &mut scratch);
                    if value != 0.0 {
                        let w = value * map.channel_weight(k, &out) * map.alphas().len() as f64;
                        sum += w;
                        square += w * w;
                        largest = largest.max(w.abs());
                    }
                }
                let mean = sum / n as f64;
                let sd = (square / n as f64 - mean * mean).sqrt();
                println!(
                    "{name}, seed {seed}, {n} points: relative spread {:.2}, largest weight \
                     {:.1} means",
                    (sd / mean).abs(),
                    (largest / mean).abs()
                );
            }
        }
    }
}

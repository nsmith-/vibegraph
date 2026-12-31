//! Oracles for the analytic virtual provider, none of which needs MadGraph.
//!
//! * **Poles and finite part** against the insertion operator at real Born
//!   points, and against the paper's two-jet example. The operator shares the
//!   normalisation and nothing else. Blind to a finite error common to both,
//!   which the inclusive `1 + αs/π` sees only through an integrated real emission.
//! * **Admission** on enumerated diagram sets, each refusal by its reason. The
//!   couplings and masses the Standard Model has no example of are made by editing
//!   a copy of it.

use std::sync::Arc;

use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

use super::*;
use crate::diagrams::{generate_from_proc_card, parse_proc_card, DiagramError, ParsingOptions};
use crate::helas::eval::{AmplitudeEvaluator, BoundAmplitude};
use crate::helas::repr::C;
use crate::nlo::insertion::distribution::integrate;
use crate::nlo::insertion::BornPoint;
use crate::phasespace::rambo_massive;
use crate::ufo::lorentz::parse_lorentz;
use crate::ufo::sm::{sm_model, SMRestrict};

type Momentum = LorentzVector<f64>;

const SQRT_S: f64 = 500.0;
/// Only a gluon leg reads `n_f`, and no process here has one.
const N_F: u32 = 5;

#[track_caller]
fn close(got: f64, want: f64, scale: f64, what: &str) {
    assert!(
        (got - want).abs() <= 1e-11 * scale.abs(),
        "{what}: {got} against {want}"
    );
}

fn diagrams(process: &str, model: &UFOModel) -> DiagramSet {
    let card = parse_proc_card(&format!("generate {process}"), &ParsingOptions::default()).unwrap();
    let mut sets = generate_from_proc_card(&card, model).unwrap();
    assert_eq!(sets.len(), 1, "{process}");
    sets.remove(0)
}

fn admit(process: &str, restrict: SMRestrict) -> Result<QuarkFormFactor, OutsideClass> {
    let model = sm_model(restrict);
    let set = diagrams(process, &model);
    QuarkLineProvider
        .admit(&set, &EvaluatedModel::from_model(model))
        .map_err(|refusal| {
            assert_eq!(refusal.subprocess, set.label());
            refusal.reason
        })
}

// ---------------------------------------------------------------------------
// The amplitude

/// Run `check` with the virtual amplitude, as the integrand sees it, at random
/// Born points of `process`.
fn at_points(process: &str, mut check: impl FnMut(&dyn VirtualAmplitude, &BornPoint)) {
    let model = sm_model(SMRestrict::Default);
    let evaluated = EvaluatedModel::from_model(model.clone());
    let set = diagrams(process, &model);
    let provider: &dyn VirtualProvider = &QuarkLineProvider;
    let amplitude = provider.amplitude(&set, &evaluated).unwrap();
    let evaluator = AmplitudeEvaluator::compile(&set, &model).unwrap();
    let correlations = evaluator.color_correlations().unwrap().bind::<f64>();
    let bound = BoundAmplitude::<f64>::bind(&evaluator, &evaluated);
    let mut scratch = bound.scratch_space();
    let masses: Vec<f64> = set
        .particles_out
        .iter()
        .map(|name| evaluated.mass(model.particle_id(name).unwrap()))
        .collect();
    let mut rng = ChaCha8Rng::seed_from_u64(0x0610_1995);
    let e = 0.5 * SQRT_S;
    for _ in 0..8 {
        let mut momenta = vec![
            Momentum::new(e, 0.0, 0.0, e),
            Momentum::new(e, 0.0, 0.0, -e),
        ];
        momenta.extend(rambo_massive(SQRT_S, &masses, &mut rng));
        let mut correlated = vec![0.0; correlations.pairs().len()];
        let born =
            bound.eval_color_correlated_m2(&correlations, &momenta, &mut scratch, &mut correlated);
        assert!(born > 0.0);
        check(
            amplitude.as_ref(),
            &BornPoint {
                pairs: correlations.pairs(),
                momenta: &momenta,
                born,
                correlated: &correlated,
            },
        );
    }
}

/// `|(p ± q)²|` with no reference to the code under test: `+` for two legs on one
/// side of the process, `−` across it. The legs are massless.
fn virtuality(p: &Momentum, q: &Momentum, sign: f64) -> f64 {
    let sum = |a: f64, b: f64| (a + sign * b).powi(2);
    let square =
        sum(p.e(), q.e()) - sum(p.px(), q.px()) - sum(p.py(), q.py()) - sum(p.pz(), q.pz());
    square.abs()
}

/// `V + ⟨I⟩` at real Born points and two values of `μR`: both poles vanish and
/// the finite part is `2 C_F B` for a time-like pair, `(2 − π²) C_F B` for a
/// scattered quark, from `m21loop` + `I2ee` and its deep-inelastic sibling +
/// `I2dis`.
///
/// Catches a wrong pole, a wrong sign or factor of either logarithm, `Q²` taken
/// from the wrong momenta (in `u ū h` it is not `s`), the `π²` missing or present
/// in the wrong crossing, a Born that is averaged. Blind to a finite error that
/// the insertion operator shares.
#[test]
fn poles_cancel_the_insertion_operator() {
    for process in [
        "e+ e- > u u~",
        "e+ e- > u u~ h",
        "u u~ > e+ e-",
        "u u~ > mu+ mu-",
        "u~ u > mu+ mu-",
        "u d~ > e+ ve",
        "d u~ > e- ve~",
        "u u~ > z h",
        "e- u > e- u",
        "e+ d~ > e+ d~",
    ] {
        let spacelike = process.starts_with("e- u") || process.starts_with("e+ d~");
        let remainder = if spacelike { 2.0 - PI * PI } else { 2.0 };
        for mu_r in [40.0_f64, 700.0] {
            at_points(process, |amplitude, point| {
                let v = amplitude.interference(point.momenta, point.born, mu_r * mu_r);
                let i = point.i_operator(mu_r * mu_r, N_F);
                let largest = i.double_pole.abs().max(i.single_pole.abs());
                assert!(v.double_pole < -point.born);
                close(v.double_pole, -i.double_pole, largest, process);
                close(v.single_pole, -i.single_pole, largest, process);
                close(
                    v.finite + i.finite,
                    remainder * C_F * point.born,
                    largest.max(i.finite.abs()),
                    process,
                );
            });
        }
    }
}

/// The printed one-loop form factors, `(−2, −3, −8 + π²)` time-like and
/// `(−2, −3, −8)` space-like, after multiplying by the expansion of
/// `(μ²/Q²)^ε` that the paper factors out, coefficient by coefficient as a
/// product of power series. `Q²` is computed from the squared sum or difference
/// of the momenta.
///
/// Catches what the cancellation test does and, in addition, an error the
/// insertion operator would share, down to the paper's own numbers.
#[test]
fn form_factor_is_the_printed_one() {
    for (process, legs, sign, constant) in [
        ("e+ e- > u u~", [2, 3], 1.0, -8.0 + PI * PI),
        ("e+ e- > u u~ h", [2, 3], 1.0, -8.0 + PI * PI),
        ("u u~ > z h", [0, 1], 1.0, -8.0 + PI * PI),
        ("e- u > e- u", [1, 3], -1.0, -8.0),
    ] {
        let printed = [-2.0, -3.0, constant];
        for mu_r in [40.0_f64, 700.0] {
            at_points(process, |amplitude, point| {
                let q2 = virtuality(&point.momenta[legs[0]], &point.momenta[legs[1]], sign);
                let log = (mu_r * mu_r / q2).ln();
                let expansion = [1.0, log, 0.5 * log * log];
                let order = |n: usize| -> f64 {
                    (0..=n).map(|k| expansion[k] * printed[n - k]).sum::<f64>()
                        * (4.0 / 3.0 * point.born)
                };
                let v = amplitude.interference(point.momenta, point.born, mu_r * mu_r);
                let scale = (1.0 + log * log) * 20.0 * point.born;
                close(v.double_pole, order(0), scale, process);
                close(v.single_pole, order(1), scale, process);
                close(v.finite, order(2), scale, process);
            });
        }
    }
}

/// The time-like coefficients are the real parts of the space-like ones at
/// `Q² → −Q² − i0`, that is `L → L + iπ`.
///
/// Ties the two constants together without the paper. Blind to `−8`.
#[test]
fn crossing_continues_the_form_factor() {
    let (e, legs) = (100.0, [0, 1]);
    let momenta = [
        Momentum::new(e, 0.0, 0.0, e),
        Momentum::new(e, 0.0, 0.0, -e),
    ];
    let mu_r2 = 5.0e3_f64;
    let time_like = QuarkFormFactor::TimeLike { legs }.interference(&momenta, 1.0, mu_r2);
    let space_like = QuarkFormFactor::SpaceLike { legs }.interference(&momenta, 1.0, mu_r2);
    let log = C::new((mu_r2 / (4.0 * e * e)).ln(), PI);
    // The space-like polynomial in `L`, with its constant read off the code.
    let real = log.re;
    let constant = space_like.finite + C_F * (3.0 * real + real * real);
    let continued = (log * -3.0 - log * log) * C_F;
    close(
        time_like.finite,
        constant + continued.re,
        10.0,
        "finite part",
    );
    close(
        time_like.single_pole,
        space_like.single_pole,
        10.0,
        "single pole",
    );
}

/// The paper's two-jet cross section, Appendix D: `V + ⟨I⟩ = 2 C_F B` (`ee2`) at
/// any `μR`, which with the integral of `R − ΣD` over the whole three-parton phase
/// space (`ee3` with `F_J = 1`) gives `σ_NLO/σ_LO = 1 + ¾ C_F αs/π = 1 + αs/π`.
///
/// Catches a wrong finite constant of the virtual against the inclusive rate.
/// Here the real part is the printed integrand after the cancellation the paper
/// shows, so the dipoles as implemented are not tested.
#[test]
fn two_jet_rate_is_one_plus_alpha_s_over_pi() {
    // −(1 − x₁)/x₂ − (1 − x₂)/x₁ over x₁ + x₂ > 1, in units of C_F αs/2π.
    let half = integrate(0.0, 1.0, |x2| {
        integrate(1.0 - x2, 1.0, |x1| (1.0 - x1) / x2)
    });
    let real = -2.0 * half * C_F;
    for mu_r2 in [1.0e3, 2.5e5, 1.0e6] {
        at_points("e+ e- > u u~", |amplitude, point| {
            let v = amplitude.interference(point.momenta, point.born, mu_r2);
            let i = point.i_operator(mu_r2, N_F);
            // The coefficient of αs/π is half that of αs/2π.
            let correction = 0.5 * ((v.finite + i.finite) / point.born + real);
            assert!((correction - 1.0).abs() < 1e-9, "{correction}");
        });
    }
}

/// No coloured leg: the virtual is zero, and so is the insertion operator.
#[test]
fn a_colourless_process_has_no_correction() {
    at_points("e+ e- > mu+ mu-", |amplitude, point| {
        let v = amplitude.interference(point.momenta, point.born, 1.0e4);
        assert_eq!(v, LaurentCoefficients::default());
        assert_eq!(point.i_operator(1.0e4, N_F), v);
    });
}

// ---------------------------------------------------------------------------
// Admission

/// Catches a process of the class turned away, and the wrong pair of legs or the
/// wrong crossing handed to the form factor.
#[test]
fn single_vertex_quark_lines_are_admitted() {
    use QuarkFormFactor::{Colourless, SpaceLike, TimeLike};
    let default = SMRestrict::Default;
    for (process, restrict, want) in [
        ("e+ e- > u u~", default, TimeLike { legs: [2, 3] }),
        ("e+ e- > c c~", default, TimeLike { legs: [2, 3] }),
        ("e+ e- > u u~ h", default, TimeLike { legs: [2, 3] }),
        ("e+ e- > h u~ u", default, TimeLike { legs: [3, 4] }),
        ("u u~ > e+ e-", default, TimeLike { legs: [0, 1] }),
        ("u~ u > mu+ mu-", default, TimeLike { legs: [0, 1] }),
        ("u u~ > z", default, TimeLike { legs: [0, 1] }),
        ("u u~ > z h", default, TimeLike { legs: [0, 1] }),
        ("u d~ > w+ h", default, TimeLike { legs: [0, 1] }),
        ("u d~ > e+ ve", default, TimeLike { legs: [0, 1] }),
        ("d u~ > e- ve~", default, TimeLike { legs: [0, 1] }),
        ("e- u > e- u", default, SpaceLike { legs: [1, 3] }),
        ("e- u > ve d", default, SpaceLike { legs: [1, 3] }),
        ("e+ e- > z h, z > u u~", default, TimeLike { legs: [2, 3] }),
        ("u u~ > z h, z > e+ e-", default, TimeLike { legs: [0, 1] }),
        // A flavour change at the vertex, off-diagonal in the CKM matrix.
        ("u s~ > e+ ve", SMRestrict::Ckm, TimeLike { legs: [0, 1] }),
        (
            "e+ e- > b b~",
            SMRestrict::NoBMass,
            TimeLike { legs: [2, 3] },
        ),
        ("b b~ > z h", SMRestrict::NoBMass, TimeLike { legs: [0, 1] }),
        ("e+ e- > mu+ mu-", default, Colourless),
        ("e+ e- > w+ w-", default, Colourless),
    ] {
        assert_eq!(admit(process, restrict), Ok(want), "{process}");
    }
}

/// Catches a quark line with two vertices admitted, in particular through a
/// diagram of the same process that does qualify: `W` pairs have an s-channel `γ`
/// and `Z`, and one diagram alone would be enough for a check that asks for *any*.
#[test]
fn two_vertices_on_the_quark_line_are_refused() {
    for process in [
        "u u~ > z z",
        "u u~ > a a",
        "u u~ > z a",
        "u u~ > w+ w-",
        "u d~ > w+ z",
        "u u~ > e+ e- a",
        "e+ e- > u u~ a",
        "e+ e- > u u~ mu+ mu-",
        "e- u > e- u a",
    ] {
        let refused = admit(process, SMRestrict::Default);
        assert!(
            matches!(refused, Err(OutsideClass::SeparateVertices { .. })),
            "{process}: {refused:?}"
        );
    }

    let model = sm_model(SMRestrict::Default);
    let evaluated = EvaluatedModel::from_model(model.clone());
    let mut set = diagrams("u u~ > w+ w-", &model);
    let total = set.diagrams.len();
    let alone = |diagram: &Diagram| DiagramSet {
        diagrams: vec![diagram.clone()],
        ..set.clone()
    };
    let qualify = set
        .diagrams
        .iter()
        .filter(|diagram| QuarkLineProvider.admit(&alone(diagram), &evaluated).is_ok())
        .count();
    assert_eq!((qualify, total), (2, 3), "s-channel γ and Z, t-channel d");
    // The order of the diagrams does not matter.
    for _ in 0..total {
        set.diagrams.rotate_left(1);
        assert!(QuarkLineProvider.admit(&set, &evaluated).is_err());
    }
}

/// Catches coloured legs miscounted, whatever else is wrong with the process.
#[test]
fn other_coloured_legs_are_refused() {
    for (process, count) in [
        ("e+ e- > u u~ g", 3),
        ("u u~ > e+ e- g", 3),
        ("u u~ > g g", 4),
        ("u g > u g", 4),
        ("g g > g g", 4),
        ("u u~ > t t~", 4),
        ("u u~ > d d~", 4),
        ("u u~ > z h, h > b b~", 4),
    ] {
        match admit(process, SMRestrict::Default) {
            Err(OutsideClass::ColouredLegs(legs)) => assert_eq!(legs.len(), count, "{process}"),
            other => panic!("{process}: {other:?}"),
        }
    }
}

/// A massive quark, by the bound card's value of the mass: the same diagrams are
/// admitted where the `b` is massless.
///
/// Catches the mass test left out for one of the two legs, or read from the
/// model's particle table alone.
#[test]
fn massive_quarks_are_refused() {
    for (process, position, name) in [
        ("e+ e- > b b~", 3, "b"),
        ("e+ e- > t t~", 3, "t"),
        ("e+ e- > t~ t", 3, "t~"),
        ("e+ ve > t b~", 3, "t"),
        ("t b~ > e+ ve", 1, "t"),
    ] {
        match admit(process, SMRestrict::Default) {
            Err(OutsideClass::MassiveQuark { leg, mass }) => {
                assert_eq!((leg.position, leg.particle.as_str()), (position, name));
                assert!(mass > 1.0);
            }
            other => panic!("{process}: {other:?}"),
        }
    }
    // The first leg massless, the second not.
    let one = admit("e- u > ve b", SMRestrict::Ckm);
    assert!(
        matches!(&one, Err(OutsideClass::MassiveQuark { leg, .. }) if leg.position == 4),
        "{one:?}"
    );

    let model = sm_model(SMRestrict::Default);
    let set = diagrams("e+ e- > b b~", &model);
    let mut evaluated = EvaluatedModel::from_model(model.clone());
    let b = &model.particle(model.particle_id("b").unwrap()).mass_param;
    evaluated.param_values.insert(b.clone(), 0.0.into());
    assert!(QuarkLineProvider.admit(&set, &evaluated).is_ok());
}

/// The Standard Model's three-point structures of two spinors and a vector are
/// all vector currents, and no structure of another shape is.
#[test]
fn standard_model_currents_are_recognised() {
    let mut currents = 0;
    for restrict in [SMRestrict::Default, SMRestrict::Ckm] {
        for structure in sm_model(restrict).lorentz.values() {
            let is_current = structure.spins == [2, 2, 3];
            assert_eq!(
                structure.spins.len() == 3 && is_vector_current(structure, [0, 1], 2),
                is_current,
                "{}",
                structure.structure
            );
            currents += usize::from(is_current);
        }
    }
    assert!(currents >= 8, "{currents}");
}

fn structure(text: &str) -> LorentzStructure {
    let source = format!("X = Lorentz(name = 'X', spins = [2, 2, 3], structure = '{text}')");
    parse_lorentz(&source).unwrap().remove(0)
}

/// Catches a Lorentz structure admitted because it contains a `γ^μ`, or refused
/// for how the model file happens to write a chiral current.
#[test]
fn only_vector_currents_have_the_form_factor() {
    for text in [
        "Gamma(3,2,1)",
        "Gamma(3,2,-1)*ProjM(-1,1)",
        "ProjP(2,-1)*Gamma(3,-1,1)",
        "Gamma(3,1,2)",
        "Gamma(3,2,-1)*Gamma5(-1,1)",
        "Gamma(3,2,1) - 3*Gamma(3,2,-1)*ProjP(-1,1)",
        "Identity(2,-1)*Gamma(3,-1,-2)*ProjM(-2,1)",
    ] {
        assert!(is_vector_current(&structure(text), [0, 1], 2), "{text}");
    }
    for text in [
        // A dipole coupling, alone and beside a current.
        "Sigma(3,-1,2,1)*P(-1,3)",
        "Gamma(3,2,1) + Sigma(3,-1,2,1)*P(-1,3)",
        // Scalar and derivative couplings to a vector.
        "Identity(2,1)*P(3,1)",
        "Gamma(-1,2,1)*P(-1,3)*P(3,1)",
        "Gamma(3,2,1)*P(-1,3)*P(-1,3)",
        // The right γ, contracted with a momentum elsewhere.
        "Gamma(-1,2,1)*Epsilon(3,-1,-2,-3)*P(-2,1)*P(-3,2)",
        // A γ whose index is not the vector's.
        "Gamma(-1,2,1)",
        // Three γ matrices, one of them γ^μ.
        "Gamma(-1,2,-2)*Gamma(3,-2,-3)*Gamma(-1,-3,1)",
    ] {
        assert!(!is_vector_current(&structure(text), [0, 1], 2), "{text}");
    }
    // The vector's index is a slot of the vertex, not the third by position.
    let moved = "Y = Lorentz(name = 'Y', spins = [3, 2, 2], structure = 'Gamma(1,3,2)')";
    let moved = parse_lorentz(moved).unwrap().remove(0);
    assert!(is_vector_current(&moved, [1, 2], 0));
    assert!(!is_vector_current(&moved, [1, 0], 2));
}

/// `u u~ > z` in the Standard Model, admitted against a copy of the model that
/// `edit` has changed.
fn admit_edited(edit: impl FnOnce(&mut UFOModel)) -> Result<QuarkFormFactor, OutsideClass> {
    let model = sm_model(SMRestrict::Default);
    let set = diagrams("u u~ > z", &model);
    let mut edited = (*model).clone();
    edit(&mut edited);
    QuarkLineProvider
        .admit(&set, &EvaluatedModel::from_model(Arc::new(edited)))
        .map_err(|refusal| refusal.reason)
}

/// The conditions no Standard Model process fails alone, each made to fail by one
/// change of the model behind an otherwise admitted process.
///
/// Catches a condition that is read from the wrong place, or that is never the
/// deciding one.
#[test]
fn each_remaining_condition_decides_alone() {
    let particle = |model: &UFOModel, name: &str| model.particles[name].python_name.clone();
    let edit_particle = |name: &'static str, change: fn(&mut crate::ufo::particles::Particle)| {
        move |model: &mut UFOModel| {
            let python_name = particle(model, name);
            for p in model.particles.values_mut() {
                if p.python_name == python_name {
                    change(p);
                }
            }
        }
    };
    assert!(admit_edited(|_| ()).is_ok());

    let scalar = admit_edited(edit_particle("Z", |p| p.spin = 1));
    let tensor = admit_edited(edit_particle("Z", |p| p.spin = 5));
    let octet = admit_edited(edit_particle("Z", |p| p.color = 8));
    for (what, refused) in [("spin 0", scalar), ("spin 2", tensor)] {
        assert!(
            matches!(&refused, Err(OutsideClass::NotAVectorBoson { particle, .. }) if particle == "Z"),
            "{what}: {refused:?}"
        );
    }
    // An external octet is counted among the coloured legs before anything else.
    assert!(matches!(octet, Err(OutsideClass::ColouredLegs(legs)) if legs.len() == 3));

    let squark = admit_edited(edit_particle("u", |p| p.spin = 1));
    let sextet = admit_edited(edit_particle("u", |p| p.color = 6));
    let gluon = admit_edited(edit_particle("u", |p| p.color = 8));
    for (what, refused) in [("spin", squark), ("sextet", sextet), ("octet", gluon)] {
        assert!(
            matches!(refused, Err(OutsideClass::NotAQuarkPair(_))),
            "{what}: {refused:?}"
        );
    }

    let strong = admit_edited(|model| {
        for coupling in model.couplings.values_mut() {
            coupling.orders.insert("QCD".into(), 2);
        }
    });
    assert_eq!(
        strong,
        Err(OutsideClass::QcdOrder {
            diagram: 1,
            order: 2
        })
    );

    let dipole = admit_edited(|model| {
        let expr = structure("Sigma(3,-1,2,1)*P(-1,3)").expr;
        // One of the vertex's structures is enough.
        let current = model
            .lorentz
            .values_mut()
            .rfind(|s| s.spins == [2, 2, 3] && s.structure.contains("ProjP"))
            .unwrap();
        current.expr = expr;
    });
    assert!(
        matches!(dipole, Err(OutsideClass::NotAVectorCoupling { .. })),
        "{dipole:?}"
    );
}

/// The internal boson is checked as well as an external one, an empty set is not
/// admitted for want of a counterexample, and a contact interaction is not taken
/// for a current.
#[test]
fn malformed_and_contact_vertices_are_refused() {
    let model = sm_model(SMRestrict::Default);
    let evaluated = EvaluatedModel::from_model(model.clone());
    let reason = |set: &DiagramSet, evaluated: &EvaluatedModel| {
        QuarkLineProvider.admit(set, evaluated).unwrap_err().reason
    };

    let mut set = diagrams("u u~ > e+ e-", &model);
    let edits: [fn(&mut crate::ufo::particles::Particle); 2] = [|p| p.spin = 1, |p| p.color = 8];
    for edit in edits {
        let mut edited = (*model).clone();
        edit(edited.particles.get_mut("a").unwrap());
        let edited = EvaluatedModel::from_model(Arc::new(edited));
        assert!(matches!(
            reason(&set, &edited),
            OutsideClass::NotAVectorBoson { particle, .. } if particle == "a"
        ));
    }

    let vertex = set.diagrams[0]
        .vertices
        .iter_mut()
        .find(|v| v.rays.contains(&Ray::Leg(LegIdx(0))))
        .unwrap();
    vertex.rays.push(Ray::Leg(LegIdx(2)));
    assert!(matches!(
        reason(&set, &evaluated),
        OutsideClass::ContactVertex {
            diagram: 1,
            legs: 4,
            ..
        }
    ));

    // `g g > h` starts at one loop: there is no Born set to ask about.
    let card = parse_proc_card("generate g g > h", &ParsingOptions::default()).unwrap();
    assert!(matches!(
        generate_from_proc_card(&card, &model),
        Err(DiagramError::NoDiagrams { .. })
    ));
    set.diagrams.clear();
    assert_eq!(reason(&set, &evaluated), OutsideClass::NoDiagrams);
}

/// The message names the subprocess, the condition and what is missing.
#[test]
fn refusals_read_as_sentences() {
    let model = sm_model(SMRestrict::Default);
    let message = |process: &str| {
        QuarkLineProvider
            .admit(
                &diagrams(process, &model),
                &EvaluatedModel::from_model(model.clone()),
            )
            .unwrap_err()
            .to_string()
    };
    let tail = "; the analytic virtual provider covers one massless quark line joined once \
                to a colourless vector boson";
    assert_eq!(
        message("e+ e- > u u~ g"),
        format!(
            "no one-loop amplitude for 'e+ e- > u u~ g': it has 3 coloured external legs \
             (3 (u), 4 (u~), 5 (g)), not two{tail}"
        )
    );
    assert_eq!(
        message("u u~ > a a"),
        format!(
            "no one-loop amplitude for 'u u~ > a a': in diagram 1 the quark and the antiquark do \
             not meet at one vertex{tail}"
        )
    );
}

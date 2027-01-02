//! The lower end of the `τ` draw where the cuts give `ŝ` none.
//!
//! A massless final state with no cut on its energy reaches `ŝ = 0`. Whether its
//! cross section is finite there is a property of the matrix element, read off
//! the diagrams by counting powers of `√ŝ`. At energies far below every mass in
//! the propagators, a diagram scales as
//!
//! ```text
//!   |M|² ∝ ŝ^{F/2 + P} · m_prop^{−4·n_prop}        (every propagator massive)
//! ```
//!
//! with `F` the external fermions (each spinor is `√E`) and `P` the momenta its
//! vertices carry, which a UFO Lorentz structure writes out as factors of its
//! numerator. Longitudinal parts of a massive propagator only add powers. The
//! flux and the `n`-body phase space bring `ŝ^{−1}` and `ŝ^{n−2}`, so
//!
//! ```text
//!   σ̂ ∝ (√ŝ)^e,    e = F + 2P + 2n − 6,
//! ```
//!
//! and interference between diagrams falls no slower than the least `e` among
//! them. The hadronic cross section is `∫ dτ/τ · (τ dL/dτ) · σ̂(τ s)`, whose
//! luminosity factor grows more slowly than `1/τ`; `e ≥ 2` therefore makes the
//! integral converge at its lower end. With every propagator massive there is no
//! collinear or soft singularity at a fixed `ŝ` either, whatever the cuts leave
//! open. A diagram with a massless propagator is not shown finite: the photon of
//! `q q̄ → γ → e⁺e⁻` gives `e = −2`, a cross section with no value until something
//! cuts the pair's mass.
//!
//! For a finite one the draw starts at [`FLOOR_SHARE`] of the lightest scale that
//! can shape it. What lies below is bounded by the count itself: relative to the
//! scale it is at most `FLOOR_SHARE²` times the growth of `τ dL/dτ` over the four
//! decades between, which for densities rising as `x^{−0.3}` to `x^{−0.5}` leaves
//! `3·10⁻⁶` to `10⁻⁴` of a cross section that is flat in `ln τ` up to its scale, and
//! a further factor `Γ/πM` below that where the scale is a resonance's pole:
//! `2.5·10⁻⁷` measured for `p p > vl vl~` at 13 TeV under NNPDF2.3 LO.
//!
//! The densities are read far outside their tables on the way down. A set's `x`
//! below its grid takes LHAPDF's own continuation, a power of `x`, and only the
//! part below `√ŝ ≈ √(x_min) √s` reads it: 0.4 GeV for a grid from `10⁻⁹`, under
//! `2·10⁻⁴` of that cross section. At a fixed factorisation scale `Q` never leaves
//! its grid. At the clustered scale points below `μ_F = 2 GeV` carry no weight, as
//! in MadEvent, so nothing below `√ŝ ≈ 2 GeV` contributes; at a transverse one the
//! density below the grid's lowest `Q` is LHAPDF's continuation, which falls as a
//! power of `Q`.

use crate::cuts::Cuts;
use crate::diagrams::diagram::Diagram;
use crate::ufo::EvaluatedModel;

use super::{label, FlavorGroup, FlavorGroups, ProtonError};

/// Where the `τ` draw of a cross section that is finite down to `ŝ = 0` starts:
/// this share of the lightest mass in its propagators, or of a lower mass or
/// energy the cuts hold the event under.
pub(crate) const FLOOR_SHARE: f64 = 1e-4;

/// What the diagrams of one flavour group say of `ŝ → 0`.
#[derive(Clone, Debug, PartialEq)]
enum LowShat {
    /// Bounded: every propagator is massive, the lightest of this mass.
    Finite { lightest: f64 },
    /// The massless particle named carries the whole `ŝ`, and the count is at or
    /// below zero.
    Diverges { particle: String },
    /// Neither shown, because of the named massless propagator or, without one,
    /// because the count is too low.
    Unproven { massless: Option<String> },
}

impl LowShat {
    fn of(diagrams: &[Diagram], model: &EvaluatedModel) -> LowShat {
        let mut lightest = f64::INFINITY;
        let mut massless: Option<String> = None;
        let mut too_low = false;
        for diagram in diagrams {
            let (mut power, strong) = power_of_root_shat(diagram, model);
            let mut whole_state: Option<String> = None;
            for prop in &diagram.props {
                let mass = model.mass(prop.particle).abs();
                if mass > 0.0 {
                    lightest = lightest.min(mass);
                    continue;
                }
                let particle = model.model().particle(prop.particle);
                // `k̸/k²` for a fermion, `1/k²` for a boson, squared.
                power -= if particle.spin % 2 == 0 { 2 } else { 4 };
                massless.get_or_insert_with(|| particle.name.clone());
                if carries_whole_shat(diagram, &prop.momentum) {
                    whole_state.get_or_insert_with(|| particle.name.clone());
                }
            }
            if let (Some(particle), true) = (whole_state, power <= 0) {
                return LowShat::Diverges { particle };
            }
            // Two powers of `1/√ŝ` a power of α_s is steeper than the coupling
            // rises toward low scales, in any PDF set's table or in its
            // continuation below the table.
            too_low |= power - 2 * strong < 2;
        }
        if massless.is_some() || too_low || diagrams.is_empty() {
            return LowShat::Unproven { massless };
        }
        LowShat::Finite { lightest }
    }
}

/// `e` of `σ̂ ∝ (√ŝ)^e` far below every propagator mass, for a diagram whose
/// propagators are all massive: a lower bound, taking at each vertex the Lorentz
/// term with the fewest momenta. Beside it, the power of `α_s` in `|M|²`.
fn power_of_root_shat(diagram: &Diagram, model: &EvaluatedModel) -> (i64, i64) {
    let ufo = model.model();
    let fermions = diagram.legs.iter().filter(|l| l.spin % 2 == 0).count() as i64;
    let n_out = (diagram.legs.len() - diagram.n_in) as i64;
    let (mut momenta, mut strong) = (0, 0);
    for vertex in &diagram.vertices {
        let def = ufo.vertex_def(vertex.interaction);
        momenta += def
            .couplings
            .keys()
            .flat_map(|&(_, lorentz)| &ufo.lorentz_struct(def.lorentz[lorentz]).expr)
            .map(|term| term.momenta() as i64)
            .min()
            .unwrap_or(0);
        strong += def
            .couplings
            .values()
            .filter_map(|&c| ufo.coupling_def(c).orders.get("QCD").copied())
            .max()
            .unwrap_or(0);
    }
    (fermions + 2 * momenta + 2 * n_out - 6, strong)
}

/// Whether a line of this stored momentum carries the sum of the two incoming
/// momenta: both of them and no outgoing leg, or every outgoing leg and neither.
fn carries_whole_shat(diagram: &Diagram, momentum: &[i8]) -> bool {
    let n_in = diagram.n_in;
    let carried = |range: &[i8]| range.iter().filter(|&&c| c != 0).count();
    let (beams, finals) = (
        carried(&momentum[..n_in]),
        carried(&momentum[n_in..diagram.legs.len()]),
    );
    (beams == n_in && finals == 0) || (beams == 0 && finals == diagram.legs.len() - n_in)
}

/// The lower end of the `ŝ` draw of `groups` at hadronic energy `sqrt_s`, each
/// group cut by `filters[group_filter[g]]`, where some filter bounds `ŝ` by
/// nothing: the least, over the groups with a cross section (not vanishing at the
/// card, and with no minimum in their filter that no point passes), of the group's own
/// cut floor and, where it has none, of the floor its diagrams allow.
///
/// Beside it, whether some group's floor is its diagrams' and not its cuts'.
///
/// Refused ([`ProtonError::ZeroTauFloor`]) where a group with no cut floor is not
/// shown to have a finite cross section.
pub(crate) fn shat_floor(
    groups: &FlavorGroups,
    filters: &[&Cuts],
    group_filter: &[usize],
    model: &EvaluatedModel,
    sqrt_s: f64,
) -> Result<(f64, bool), ProtonError> {
    let all = groups.groups();
    let contributes = |g: &FlavorGroup| !g.vanishes() && g.cuts().unmet_minimum().is_none();
    let any_live = all.iter().any(contributes);
    let (mut floor, mut open) = (f64::INFINITY, false);
    for (g, &k) in group_filter.iter().enumerate() {
        if any_live && !contributes(&all[g]) {
            continue;
        }
        let cuts = filters[k];
        let own = cuts.shat_min();
        if own > 0.0 {
            floor = floor.min(own);
            continue;
        }
        match LowShat::of(all[g].diagrams(), model) {
            LowShat::Finite { lightest } => {
                let scale = lightest.min(sqrt_s).min(cuts.lowest_upper_bound());
                floor = floor.min((FLOOR_SHARE * scale).powi(2));
                open = true;
            }
            verdict => return Err(refusal(groups, g, cuts, &verdict)),
        }
    }
    Ok((floor, open))
}

/// The refusal of group `g`, naming its outgoing legs with no `pT` minimum.
fn refusal(groups: &FlavorGroups, g: usize, cuts: &Cuts, verdict: &LowShat) -> ProtonError {
    let group = &groups.groups()[g];
    let n_in = group.n_in();
    let outgoing = &group.members()[0].outgoing;
    let mut uncut: Vec<usize> = (0..outgoing.len())
        .filter(|&k| !cuts.has_pt_floor(n_in + k))
        .collect();
    if uncut.is_empty() {
        uncut = (0..outgoing.len()).collect();
    }
    let names: Vec<String> = uncut
        .iter()
        .map(|&k| format!("leg {} (PDG {})", n_in + k + 1, outgoing[k]))
        .collect();
    let (are, them) = match uncut.len() {
        1 => ("is", "it"),
        _ => ("are", "them"),
    };
    let why = match verdict {
        LowShat::Diverges { particle } => format!(
            "the massless {particle} that carries all of ŝ makes the cross section diverge as \
             ŝ → 0: a number for this card would be set by where the sampling stops"
        ),
        LowShat::Unproven {
            massless: Some(particle),
        } => format!(
            "its cross section is not shown to be finite as ŝ → 0, because a massless {particle} \
             propagates in it"
        ),
        _ => "its cross section is not shown to be finite as ŝ → 0, because its matrix element \
              does not fall fast enough there"
            .to_string(),
    };
    // No cut of the run card reads a neutrino's transverse momentum alone.
    let remedy = if uncut
        .iter()
        .all(|&k| matches!(outgoing[k].unsigned_abs(), 12 | 14 | 16))
    {
        "set dsqrt_shat".to_string()
    } else {
        format!("give {them} a pT cut, or set dsqrt_shat")
    };
    ProtonError::ZeroTauFloor {
        process: label(group.diagram_set()),
        legs: format!("{} {are}", names.join(", ")),
        why,
        remedy,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
    use crate::hadronic::compile_class;
    use crate::helas::eval::BoundAmplitude;
    use crate::pdf::grid::SubGrid;
    use crate::pdf::PdfMember;
    use crate::phasespace::maps::{MapOptions, TauMap};
    use crate::proton::{
        derive_flavor_groups, distinct_filters, probe_momenta, process_shape, shat_draw,
        ProtonBeams, ProtonIntegrand, V,
    };
    use crate::runcard::RunCard;
    use crate::ufo::sm::{sm_model, SMRestrict};
    use crate::ufo::UFOModel;
    use std::sync::Arc;

    const MZ: f64 = 91.188;
    const OPEN: &str = "0 = ptl\n-1 = etal\n0 = drll\n0 = ptj\n-1 = etaj\n0 = drjl\n";

    fn sm(restrict: SMRestrict) -> EvaluatedModel {
        EvaluatedModel::from_model(sm_model(restrict))
    }

    fn sets(process: &str, model: &EvaluatedModel) -> Vec<crate::diagrams::DiagramSet> {
        let card = parse_proc_card(&format!("generate {process}"), &ParsingOptions::default());
        generate_from_proc_card(&card.unwrap(), model.model()).unwrap()
    }

    /// The effective `ggh` vertex, which carries two momenta, and the SM.
    fn higgs_gluon() -> EvaluatedModel {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../validation");
        let model: Arc<UFOModel> = UFOModel::load(
            &root.join("ufo/SMEFTsim_topU3l_MwScheme_UFO"),
            Some(&root.join("madgraph/cards/smeft/restrict_vg_cHG.dat")),
        )
        .unwrap();
        EvaluatedModel::from_model(model)
    }

    /// The count is the exponent the compiled `|M|²` has: at the same angles and
    /// energy shares, `|M|²` at `√ŝ = 0.1` and `0.01 GeV` differ by `10^k` with
    /// `k = e − (2n − 6)`, less four a massless boson propagator and two a
    /// massless fermion one. Two fermion lines through a massive line and through
    /// a photon, an external gluon beside a massless quark line, the three-gluon
    /// vertex's momentum, and the `ggh` vertex's two.
    ///
    /// It cannot see a matrix element that falls faster than its diagrams do one
    /// by one, which is on the safe side of the count.
    #[test]
    fn the_count_is_the_exponent_of_the_matrix_element() {
        let (default, no_b) = (sm(SMRestrict::Default), sm(SMRestrict::NoBMass));
        let eft = higgs_gluon();
        let cases = [
            ("u u~ > ve ve~", &default, 4),
            ("u d~ > e+ ve", &default, 4),
            ("u u~ > e+ e-", &default, 0),
            ("u u~ > ve ve~ g", &default, 2),
            ("g g > b b~", &no_b, 0),
            ("g g > ve ve~ vm vm~ NP<=1", &eft, 8),
        ];
        for (process, model, want) in cases {
            let sets = sets(process, model);
            let n_out = sets[0].particles_out.len();
            let evaluator = compile_class(&sets[0], model.model(), model).unwrap();
            let bound = BoundAmplitude::<f64>::bind(&evaluator, model);
            let mut scratch = bound.scratch_space();
            let counted = sets[0]
                .diagrams
                .iter()
                .map(|d| {
                    let massless: i64 = d
                        .props
                        .iter()
                        .filter(|p| model.mass(p.particle) == 0.0)
                        .map(|p| match model.model().particle(p.particle).spin % 2 {
                            0 => 2,
                            _ => 4,
                        })
                        .sum();
                    power_of_root_shat(d, model).0 - (2 * n_out as i64 - 6) - massless
                })
                .min()
                .unwrap();
            assert_eq!(counted, want, "{process}");
            for point in probe_momenta([0.0; 2], &vec![0.0; n_out], None, 11) {
                let sqrt_s = point[0].e() + point[1].e();
                let mut at = |energy: f64| {
                    let r = energy / sqrt_s;
                    let scaled: Vec<V> = point
                        .iter()
                        .map(|p| V::new(r * p.e(), r * p.px(), r * p.py(), r * p.pz()))
                        .collect();
                    bound.eval_m2(&scaled, &mut scratch)
                };
                let slope = (at(0.1) / at(0.01)).log10();
                assert!(
                    (slope - want as f64).abs() < 1e-3,
                    "{process}: |M|² goes as E^{slope}"
                );
            }
        }
    }

    /// Finite where every propagator is massive; divergent where a massless
    /// particle carries the whole `ŝ` at a count of zero or less; not shown
    /// otherwise. The `Z` beside the photon does not help, nor does a model whose
    /// `Z` diagram alone is finite.
    #[test]
    fn the_diagrams_decide_what_is_finite_at_low_shat() {
        let (default, no_b) = (sm(SMRestrict::Default), sm(SMRestrict::NoBMass));
        let verdict = |process: &str, model: &EvaluatedModel| {
            LowShat::of(&sets(process, model)[0].diagrams, model)
        };
        let mw = default.mass(default.model().particle_id("W+").unwrap());
        let finite = |lightest| LowShat::Finite { lightest };
        let diverges = |p: &str| LowShat::Diverges { particle: p.into() };
        let unproven = |p: &str| LowShat::Unproven {
            massless: Some(p.into()),
        };
        assert_eq!(verdict("u u~ > ve ve~", &default), finite(MZ));
        assert_eq!(verdict("u d~ > e+ ve", &default), finite(mw));
        assert_eq!(verdict("u u~ > e+ e-", &default), diverges("a"));
        assert_eq!(verdict("u u~ > e+ e- / z", &default), diverges("a"));
        assert_eq!(verdict("u u~ > e+ e- / a", &default), finite(MZ));
        assert_eq!(verdict("g g > b b~", &no_b), diverges("g"));
        assert_eq!(verdict("u u~ > ve ve~ g", &default), unproven("u"));
        // The strong coupling's rise is counted against a diagram that carries it:
        // two powers of √ŝ suffice without it, and not beside three of α_s.
        let tops = &sets("g g > t t~ g / g", &default)[0].diagrams;
        let count = tops.iter().map(|d| power_of_root_shat(d, &default));
        assert_eq!(count.min(), Some((2, 3)));
        let too_low = LowShat::Unproven { massless: None };
        assert_eq!(LowShat::of(tops, &default), too_low);
        let eft = higgs_gluon();
        let h = eft.mass(eft.model().particle_id("H").unwrap());
        let mz = eft.mass(eft.model().particle_id("Z").unwrap());
        assert_eq!(
            verdict("g g > ve ve~ vm vm~ NP<=1", &eft),
            finite(mz.min(h))
        );
    }

    fn card(extra: &str) -> RunCard {
        RunCard::parse(&format!(
            "1 = lpp1\n1 = lpp2\n6500 = ebeam1\n6500 = ebeam2\nTrue = fixed_ren_scale\n\
             True = fixed_fac_scale1\nTrue = fixed_fac_scale2\n91.188 = scale\n\
             91.188 = dsqrt_q2fact1\n91.188 = dsqrt_q2fact2\n-1 = dynamical_scale_choice\n\
             4 = maxjetflavor\n{OPEN}{extra}"
        ))
        .unwrap()
    }

    /// Densities rising as `x^(−0.3)`, down to an `x` below every floor here.
    fn rising_pdf() -> PdfMember {
        let flavors = vec![-4, -3, -2, -1, 1, 2, 3, 4, 21];
        let (x, q2) = (vec![1e-20f64, 1.0], vec![1.0, 1e8]);
        let xf = x
            .iter()
            .flat_map(|x| vec![0.1 * x.powf(-0.3); q2.len() * flavors.len()])
            .collect();
        PdfMember::from_subgrids(vec![SubGrid { x, q2, flavors, xf }])
    }

    const BEAMS: ProtonBeams = ProtonBeams::new(6500.0, 6500.0);

    fn with_integrand<T>(
        process: &str,
        model: &EvaluatedModel,
        card: &RunCard,
        then: impl Fn(ProtonIntegrand<'_>) -> T,
    ) -> Result<T, ProtonError> {
        let groups = derive_flavor_groups(sets(process, model), model.model(), model, card)?;
        let amps: Vec<_> = groups
            .groups()
            .iter()
            .map(|g| BoundAmplitude::<f64>::bind(g.evaluator(), model))
            .collect();
        let pdf = rising_pdf();
        ProtonIntegrand::new(&groups, &amps, model, &pdf, BEAMS, MZ).map(then)
    }

    /// The draw starts at 1e-4 of the `Z` mass, or of a lower maximum the card
    /// sets, on the log map; a cut that bounds `ŝ` by itself is the floor again,
    /// to the bit.
    #[test]
    fn a_finite_cross_section_is_drawn_from_a_share_of_its_lowest_scale() {
        let model = sm(SMRestrict::Default);
        let floor = |extra: &str| {
            with_integrand("p p > vl vl~", &model, &card(extra), |i| {
                (i.tau_min() * 13000.0 * 13000.0, i.maps().tau)
            })
            .unwrap()
        };
        let share = |scale: f64| (FLOOR_SHARE * scale).powi(2);
        for (extra, want) in [
            ("", share(MZ)),
            ("20 = dsqrt_shatmax\n", share(20.0)),
            ("30 = mmnlmax\n", share(30.0)),
            ("500 = mmnlmax\n", share(MZ)),
            ("2 = dsqrt_shat\n", 4.0),
            ("60 = mmnl\n", 3600.0),
        ] {
            let (got, map) = floor(extra);
            assert!((got / want - 1.0).abs() < 1e-12, "[{extra}] {got} {want}");
            assert_eq!(map, TauMap::Log, "[{extra}]");
        }
    }

    /// With no resonance over the whole final state the map rule would take
    /// `1/τ²`, whose every draw lands on so low a floor: an open range takes the
    /// log map.
    #[test]
    fn an_open_range_takes_the_log_map() {
        let model = sm(SMRestrict::Default);
        let map = |process: &str, extra: &str| {
            let groups =
                derive_flavor_groups(sets(process, &model), model.model(), &model, &card(extra))
                    .unwrap();
            let mut shape = process_shape(&groups, &model, 13000.0);
            shape.whole_state_resonance = false;
            (shape.open_shat, MapOptions::default().resolve(&shape).tau)
        };
        assert_eq!(map("p p > vl vl~", ""), (true, TauMap::Log));
        assert_eq!(
            map("p p > vl vl~", "2 = dsqrt_shat\n"),
            (false, TauMap::InverseSquare)
        );
    }

    /// The cross section below the floor, integrated on its own by a card whose
    /// `dsqrt_shatmax` is the floor, under densities rising as `x^(−0.3)`: below
    /// 1e-7 of the whole. It is not zero, so the range it was read over is one the
    /// integrand reaches.
    #[test]
    fn what_lies_below_the_floor_is_negligible() {
        let model = sm(SMRestrict::Default);
        let sigma = |extra: &str| {
            with_integrand("u u~ > ve ve~", &model, &card(extra), |i| {
                i.integrate(20_000, 6, 7).0
            })
            .unwrap()
        };
        let whole = sigma("");
        let below = sigma(&format!("{} = dsqrt_shatmax\n", FLOOR_SHARE * MZ));
        eprintln!("below the floor {below:e} pb of {whole:e} pb");
        assert!(below > 0.0 && below < 1e-7 * whole, "{below} of {whole}");
    }

    /// The refusals: a divergence is named with its particle, an unproven case
    /// does not say "diverges", and the remedy is one the legs can take.
    #[test]
    fn a_refusal_says_what_is_known_of_the_low_end() {
        let model = sm(SMRestrict::Default);
        let refused = |process: &str, extra: &str| {
            let err = with_integrand(process, &model, &card(extra), |_| ()).unwrap_err();
            assert!(matches!(err, ProtonError::ZeroTauFloor { .. }), "{err}");
            err.to_string()
        };
        let photon = refused("p p > e+ e- / z", "");
        for part in ["massless a that", "diverge", "leg 3 (PDG -11)", "a pT cut"] {
            assert!(photon.contains(part), "{photon}");
        }
        let four = refused("u u~ > ve ve~ vm vm~", "");
        assert!(four.contains("not shown to be finite"), "{four}");
        assert!(!four.contains("diverge"), "{four}");
        assert!(four.ends_with("; set dsqrt_shat"), "{four}");
    }

    /// A flavour group whose cuts no point can pass does not ask for a floor: with
    /// `d d~` beside `ve ve~` in one phase space and `htjmin` set, the draw starts at
    /// the jets' own `htjmin`. Without `htjmin` both are open, and the pair of quarks
    /// is refused.
    #[test]
    fn a_group_its_cuts_remove_sets_no_floor() {
        let model = sm(SMRestrict::Default);
        let card_text = "define x = ve d\ndefine y = ve~ d~\ngenerate u u~ > x y QCD=2 QED=2\n";
        let parsed = parse_proc_card(card_text, &ParsingOptions::default()).unwrap();
        let floor = |extra: &str| {
            let card = card(&format!("2.5 = etaj\n{extra}"));
            let sets = generate_from_proc_card(&parsed, model.model()).unwrap();
            let groups = derive_flavor_groups(sets, model.model(), &model, &card).unwrap();
            assert!(groups.groups().len() > 1);
            let (filters, of) = distinct_filters(&groups);
            shat_draw(&groups, &filters, &of, &model, 13000.0).map(|d| (d.tau_min, d.open))
        };
        let (tau_min, open) = floor("80 = htjmin\n").unwrap();
        assert!((tau_min * 13000.0 * 13000.0 / 6400.0 - 1.0).abs() < 1e-12);
        assert!(!open);
        assert!(floor("").is_err());
    }
}

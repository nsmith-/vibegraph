//! FxFx clustering, scales and Sudakov factors against points of a MadGraph
//! run: `validation/nlo/fxfx/points.json`, whose `_comment` explains its fields
//! and `validation/madgraph/gen_fxfx_points.py` writes it.
//!
//! Drell–Yan with no and one parton in S and H kinematics, and with two gluons
//! in S kinematics. Each record goes the whole way: topologies derived from the
//! process's diagrams, the clustering, the scales, the list of lines and
//! intervals, the exponent. What it cannot see: massive lines, final-state
//! splittings in S kinematics, more than one gluon line, and a common error of
//! the jet count and the flags, since the jets themselves are not made here.

use std::collections::BTreeMap;

use serde::Deserialize;
use vibegraph::coupling::alphas::{NLoop, RunningAlphaS, BMASS};
use vibegraph::coupling::cluster::configs::derive_channels;
use vibegraph::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
use vibegraph::nlo::fxfx::cluster::{Clustering, Species, Topologies};
use vibegraph::nlo::fxfx::scales::{with_soft_parton, FxfxScales, Kinematics, Matching};
use vibegraph::nlo::fxfx::sudakov::{event_exponent, ColouredLine, SplittingFlavours};
use vibegraph::ufo::particles::ParticleId;
use vibegraph::ufo::sm::{sm_model, SMRestrict};
use vibegraph::ufo::EvaluatedModel;

#[derive(Deserialize)]
struct Reference {
    weight_columns: Vec<String>,
    variants: BTreeMap<String, Variant>,
}

#[derive(Deserialize)]
struct Variant {
    settings: Settings,
    alpha_s: Vec<[f64; 2]>,
    subprocesses: BTreeMap<String, Subprocess>,
}

#[derive(Deserialize)]
struct Settings {
    maxjetflavor: i64,
    bwcutoff: f64,
    alpha_s_mz: f64,
    quark_masses: Vec<f64>,
}

#[derive(Deserialize)]
struct Subprocess {
    calls: Vec<Call>,
}

#[derive(Deserialize)]
struct Call {
    call: u64,
    #[serde(rename = "S")]
    born: Record,
    sectors: Vec<Sector>,
    /// One row per term of the integrand, in the file's `weight_columns`.
    weights: Vec<Vec<serde_json::Value>>,
}

#[derive(Deserialize)]
struct Sector {
    fks: u32,
    #[serde(rename = "H")]
    real: Option<Record>,
}

#[derive(Deserialize)]
struct Record {
    choice: String,
    valid_topologies: usize,
    pdg: Vec<i64>,
    need_matching: Vec<i32>,
    momenta: Vec<[f64; 4]>,
    merges: Vec<Merge>,
    mu: Vec<f64>,
    sudakov_terms: Vec<Term>,
    terminal_scale: f64,
    mu_f: f64,
    sudakov: f64,
    expansion: f64,
    sudakov_applied: f64,
    expansion_applied: Option<f64>,
    shower_scale: f64,
    cut: Option<Cut>,
}

#[derive(Deserialize)]
struct Merge {
    legs: u32,
    scale: f64,
    pdg: [i64; 3],
}

#[derive(Deserialize)]
struct Term {
    #[serde(rename = "type")]
    kind: u32,
    q0: f64,
    q1: f64,
    q2: f64,
}

#[derive(Deserialize)]
struct Cut {
    partons: usize,
    min_scale: f64,
}

/// Scales are recomputed from momenta printed to 14 digits.
const SCALE: f64 = 1e-9;

/// An exponent, absolutely, since it passes through zero. MadGraph integrates a
/// coupling interpolated linearly in a table of 256 points up to 10⁵ GeV, whose
/// chords lie up to [`COUPLING`] above the curve used here; integrated with that
/// table the exponents agree to 8e-7.
const EXPONENT: f64 = 2e-5;

/// The coupling, relatively: `h² α″/8α` in `ln q` at the b threshold, with `h`
/// the spacing of the table.
const COUPLING: f64 = 3e-5;

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= SCALE * a.abs().max(b.abs())
}

fn topologies(pdg: &[i64], settings: &Settings) -> Topologies {
    let name = |code: &i64| match code {
        1 => "d",
        -1 => "d~",
        2 => "u",
        -2 => "u~",
        11 => "e-",
        -11 => "e+",
        21 => "g",
        other => panic!("particle {other}"),
    };
    let names: Vec<_> = pdg.iter().map(name).collect();
    let process = format!("{} > {}", names[..2].join(" "), names[2..].join(" "));
    let model = &sm_model(SMRestrict::Default);
    let evaluated = &EvaluatedModel::from_model(model.clone());
    let card = parse_proc_card(&format!("generate {process}"), &ParsingOptions::default())
        .expect("a process");
    let sets = generate_from_proc_card(&card, model).expect("diagrams");
    let set = sets
        .iter()
        .find(|s| !s.diagrams.is_empty())
        .expect("a subprocess");
    let externals: Vec<ParticleId> = set
        .particles_in
        .iter()
        .chain(&set.particles_out)
        .map(|name| model.particle_id(name).expect("in the model"))
        .collect();
    let channels = derive_channels(&set.diagrams, &externals, 2, model, evaluated)
        .expect("topologies")
        .set;
    let species = Species::new(evaluated, settings.maxjetflavor);
    let topologies = Topologies::new(&channels, species, settings.bwcutoff).expect("topologies");
    assert_eq!(topologies.external_pdg(), pdg, "the order of the legs");
    topologies
}

/// The codes of a vertex. Which daughter of a final-state pair comes first is
/// a matter of how a diagram is written; with a beam the first is the incoming
/// line.
fn labels(legs: u32, [mother, mut a, mut b]: [i64; 3]) -> [i64; 3] {
    if legs & 0b11 == 0 && a > b {
        std::mem::swap(&mut a, &mut b);
    }
    [mother, a, b]
}

#[derive(Default)]
struct Seen {
    records: usize,
    /// Records MadGraph merged from the other end of a tie.
    other_end: usize,
    tied: usize,
    unmatched: usize,
    gluon_lines: usize,
    exponents: usize,
    capped: usize,
    renormalisation_scales: usize,
    /// Gluon-line records whose last scale is not the lowest.
    lowest_is_not_last: usize,
    worst_exponent: f64,
}

/// Everything MadGraph printed about one kinematic configuration.
fn compare(
    record: &Record,
    kinematics: Kinematics,
    settings: &Settings,
    coupling: &RunningAlphaS,
    topologies: &Topologies,
    seen: &mut Seen,
    context: &str,
) -> FxfxScales {
    let ours = topologies.cluster(&record.momenta, None).expect(context);
    let same_merges = |c: &Clustering| {
        let legs = c.merges.iter().map(|m| m.legs);
        legs.eq(record.merges.iter().map(|m| m.legs))
    };
    seen.records += 1;
    seen.tied += usize::from(ours.tied());
    if same_merges(&ours) {
        for (a, b) in ours.merges.iter().zip(&record.merges) {
            assert!(close(a.scale, b.scale), "{context}: {a:?} {}", b.scale);
        }
        // MadGraph's channel fixes which resonances are required, and its
        // numbering of topologies is not the one here, so some channel has to
        // leave as many topologies open, with these labels, chosen this way.
        let explains = |channel: usize| {
            let c = topologies
                .cluster(&record.momenta, Some(channel))
                .expect(context);
            let labelled = |t: usize| {
                let c = topologies.relabel(&c, t).expect("open");
                let codes = c.merges.iter().map(|m| labels(m.legs, m.pdg));
                codes.eq(record.merges.iter().map(|m| labels(m.legs, m.pdg)))
            };
            c.remaining.len() == record.valid_topologies
                && match record.choice.as_str() {
                    "only" => c.remaining.len() == 1 && labelled(c.topology),
                    "channel" => c.remaining.contains(&channel) && labelled(channel),
                    "counter" => {
                        !c.remaining.contains(&channel) && c.remaining.iter().any(|&t| labelled(t))
                    }
                    other => panic!("choice {other}"),
                }
        };
        assert!(
            (0..topologies.len()).any(explains),
            "{context}: no channel leaves {} topologies",
            record.valid_topologies
        );
    } else {
        // Nothing below may depend on which end of the tie was taken.
        assert!(ours.tied(), "{context}: another order of merges");
        seen.other_end += 1;
    }

    let scales = FxfxScales::new(topologies, &ours, kinematics).expect(context);
    let flags: Vec<i32> = scales.matching.iter().map(|m| m.code()).collect();
    assert_eq!(flags, record.need_matching[2..], "{context}");
    seen.unmatched += usize::from(scales.matching.contains(&Matching::Unmatched));

    assert_eq!(scales.nodes.len() + 1, record.mu.len(), "{context}");
    let mu = [&[scales.central], scales.nodes.as_slice()].concat();
    for (a, b) in mu.iter().zip(&record.mu) {
        assert!(close(*a, *b), "{context}: {a} {b}");
    }
    assert!(
        close(ours.core.scale, record.terminal_scale),
        "{context}: core"
    );
    assert!(close(scales.factorisation, record.mu_f), "{context}: mu_f");
    assert!(close(scales.lowest(), record.shower_scale), "{context}");

    assert_eq!(
        scales.sudakov.len(),
        record.sudakov_terms.len(),
        "{context}"
    );
    let mut terms: Vec<&Term> = record.sudakov_terms.iter().collect();
    for i in &scales.sudakov {
        let kind = match i.line {
            ColouredLine::Quark => 1,
            ColouredLine::Gluon => 3,
            other => panic!("{context}: {other:?}"),
        };
        // The order of the lines inside a step means nothing.
        let at = terms
            .iter()
            .position(|t| {
                t.kind == kind
                    && close(i.lowest, t.q0)
                    && close(i.lower, t.q1)
                    && close(i.upper, t.q2)
            })
            .unwrap_or_else(|| panic!("{context}: {i:?}"));
        terms.remove(at);
    }
    seen.gluon_lines += usize::from(record.sudakov_terms.iter().any(|t| t.kind == 3));
    seen.lowest_is_not_last += usize::from(!close(mu[mu.len() - 1], scales.lowest()));

    let flavours = SplittingFlavours {
        light: settings.maxjetflavor as u32,
        heavy: settings.quark_masses[settings.maxjetflavor as usize..].to_vec(),
    };
    let got = event_exponent(&scales.sudakov, &flavours, &|q| coupling.eval(q)).expect(context);
    let off = (got.first_order - record.expansion).abs();
    assert!(off < 1e-9, "{context}: E1 {got:?} {}", record.expansion);
    if let Some(applied) = record.expansion_applied {
        assert!((got.subtracted_first_order() - applied).abs() < 1e-9);
    }
    // Below the b threshold MadGraph's table has another spacing; no point
    // that low passes the merging cut.
    if scales.sudakov.first().is_some_and(|i| i.lowest >= BMASS) {
        let off = (got.exponent - record.sudakov.ln()).abs();
        seen.worst_exponent = seen.worst_exponent.max(off);
        assert!(off < EXPONENT, "{context}: {got:?} {}", record.sudakov.ln());
        assert!((got.factor() - record.sudakov_applied).abs() < EXPONENT);
        seen.exponents += 1;
        seen.capped += usize::from(got.exponent > 0.0);
    }
    scales
}

/// Every record of the file. Catches a topology missing or in excess, a wrong
/// merge, scale, flag, line or interval, the two modules disagreeing on what an
/// interval means, and `μ_R` or `μ_F` built from the wrong kinematics.
#[test]
fn madgraphs_points_have_our_scales_and_sudakov_factors() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../validation/nlo/fxfx/points.json"
    );
    let text = std::fs::read_to_string(path).expect("the committed points");
    let reference: Reference = serde_json::from_str(&text).expect("its format");
    let columns = &reference.weight_columns;
    assert_eq!((columns[0].as_str(), columns[1].as_str()), ("type", "fks"));
    assert_eq!(
        (columns[9].as_str(), columns[10].as_str()),
        ("mu_r", "mu_f")
    );
    let mut processes: BTreeMap<Vec<i64>, Topologies> = BTreeMap::new();
    let mut seen = Seen::default();
    for (variant, v) in &reference.variants {
        let coupling = RunningAlphaS::new(v.settings.alpha_s_mz, NLoop::Two).expect("a coupling");
        for [q, alpha] in v.alpha_s.iter().filter(|a| a[0] >= BMASS) {
            let off = (coupling.eval(*q) / alpha - 1.0).abs();
            assert!(off < COUPLING, "alpha_s({q}) = {alpha}, off by {off:.1e}");
        }
        for (name, subprocess) in &v.subprocesses {
            for call in &subprocess.calls {
                let mut check = |record: &Record, kinematics: Kinematics, which: String| {
                    let topologies = processes
                        .entry(record.pdg.clone())
                        .or_insert_with(|| topologies(&record.pdg, &v.settings));
                    let context = format!("{variant} {name} call {} {which}", call.call);
                    let scales = compare(
                        record,
                        kinematics,
                        &v.settings,
                        &coupling,
                        topologies,
                        &mut seen,
                        &context,
                    );
                    if let Some(cut) = &record.cut {
                        assert!(close(scales.lowest(), cut.min_scale), "{context}: cut");
                        let last = record.pdg.len();
                        let flags = match kinematics {
                            Kinematics::S => {
                                with_soft_parton(&record.momenta, &scales.matching, last).1
                            }
                            Kinematics::H => scales.matching.clone(),
                        };
                        let partons = flags.iter().filter(|m| **m == Matching::Matched).count();
                        assert_eq!(partons, cut.partons, "{context}: partons");
                    }
                    scales
                };
                let born = check(&call.born, Kinematics::S, "S".into());
                let real: BTreeMap<u32, FxfxScales> = call
                    .sectors
                    .iter()
                    .filter_map(|s| {
                        let h = s.real.as_ref()?;
                        Some((s.fks, check(h, Kinematics::H, format!("H {}", s.fks))))
                    })
                    .collect();
                let power = (call.born.pdg.len() - 4) as u32;
                for row in &call.weights {
                    let number = |k: usize| row[k].as_f64().expect("a number");
                    let (kind, fks) = (number(0) as u32, number(1) as u32);
                    let (mu_r, mu_f) = (number(9), number(10));
                    // The real term and the Monte Carlo terms are evaluated at
                    // the scales of the real kinematics, in S events too.
                    let scales = match kind {
                        1 | 11 | 12 | 13 => &real[&fks],
                        _ => &born,
                    };
                    let context = format!("{variant} {name} call {} type {}", call.call, kind);
                    let got = [
                        scales.renormalisation_scale(power),
                        scales.factorisation_scale(),
                    ];
                    assert!(close(got[0], mu_r), "{context}: mu_R {} {}", got[0], mu_r);
                    assert!(close(got[1], mu_f), "{context}: mu_F {} {}", got[1], mu_f);
                    seen.renormalisation_scales += 1;
                }
            }
        }
    }
    println!(
        "{} records, {} tied, {} merged from the other end; {} with an unmatched quark, {} with \
         a gluon line; {} exponents, {} of them capped, worst {:.1e}; {} weight rows; the lowest \
         scale is not the last in {}",
        seen.records,
        seen.tied,
        seen.other_end,
        seen.unmatched,
        seen.gluon_lines,
        seen.exponents,
        seen.capped,
        seen.worst_exponent,
        seen.renormalisation_scales,
        seen.lowest_is_not_last,
    );
    assert!(seen.records > 100 && seen.unmatched > 5 && seen.gluon_lines == 6);
    assert!(seen.exponents > 70 && seen.capped > 10 && seen.exponents > seen.capped + 10);
    assert!(seen.renormalisation_scales > 200 && seen.lowest_is_not_last > 0);
}

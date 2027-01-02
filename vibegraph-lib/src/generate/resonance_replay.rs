//! Replay of the resonance lines MadEvent writes for diquarks.
//!
//! `validation/madgraph/resonance_records_reference.json` holds events
//! `addmothers` wrote on the public toy model: the configuration each was written
//! in, its legs' momenta and colour lines, and the propagators written as status-2
//! lines with theirs. Each is written here in the same configuration, colour flow
//! and momenta, and the two records are compared line by line.
//!
//! Blind spots: the draw of the configuration and of the colour flow, which the
//! replay takes from MadEvent, and the names of the colour lines, which are
//! arbitrary in both programs. The toy has no gluon, so no line made at an `ε`
//! vertex goes on as a gluon's here ([`crate::lhef::resonance`]'s colour rules
//! have tests of their own for that).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Deserialize;

use super::source::{event_record, resonance_warnings, ResonanceTally};
use crate::diagrams::diagram::Diagram;
use crate::diagrams::schannel::oriented_s_channel_id;
use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
use crate::hadronic::compile_class;
use crate::helas::eval::AmplitudeEvaluator;
use crate::lhef::build::{EventHeader, SubprocessRecord};
use crate::lhef::record::{LheEvent, STATUS_INTERMEDIATE};
use crate::lhef::resonance::SubprocessResonances;
use crate::ufo::slha::ParamCard;
use crate::ufo::{EvaluatedModel, UFOModel};

/// MadGraph's run-card default.
const BWCUTOFF: f64 = 15.0;

#[derive(Deserialize)]
struct Reference {
    rows: Vec<Row>,
}

#[derive(Deserialize)]
struct Row {
    name: String,
    lines: String,
    param_card: String,
    patterns: Vec<Pattern>,
}

#[derive(Deserialize)]
struct Pattern {
    config: usize,
    leading: bool,
    pdg: Vec<i32>,
    colors: Vec<[i32; 2]>,
    lines: Vec<Line>,
    exchanged: Vec<Exchanged>,
    momenta: Vec<Vec<[f64; 4]>>,
}

/// A timelike propagator; `legs` names external legs, the first at bit 0.
#[derive(Deserialize)]
struct Line {
    legs: u64,
    pdg: i32,
    written: bool,
    color: [i32; 2],
}

#[derive(Deserialize)]
struct Exchanged {
    legs: u64,
    pdg: i32,
}

/// A status-2 line by what it stands for: its legs, its code, its mother's legs
/// (0 for the initial state) and its colour pair.
type Written = (u64, i32, u64, [i32; 2]);

struct Process {
    eval: AmplitudeEvaluator,
    diagrams: Vec<Diagram>,
    model: std::sync::Arc<UFOModel>,
    record: SubprocessRecord,
    table: SubprocessResonances,
}

impl Process {
    fn new(row: &Row) -> Process {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../validation/ufo");
        let model = UFOModel::load(&root.join("vibegraph_toy_diquark_UFO"), None).expect("model");
        let card = row.param_card.replace(';', "\n");
        let card: ParamCard = card.parse().expect("param card");
        let evaluated = EvaluatedModel::from_model_card(model.clone(), &card).expect("evaluates");
        let card = format!("generate {}\n", row.lines);
        let card = parse_proc_card(&card, &ParsingOptions::default()).expect("proc card");
        let set = generate_from_proc_card(&card, &model)
            .expect("diagrams")
            .into_iter()
            .find(|set| !set.diagrams.is_empty())
            .expect("a subprocess");
        let eval = compile_class(&set, &model, &evaluated).expect("compiles");
        let record = SubprocessRecord::new(&eval, &model, &evaluated).expect("record");
        let table = SubprocessResonances::new(&eval, &set.diagrams, &model, &evaluated, BWCUTOFF)
            .expect("resonances");
        Process {
            eval,
            diagrams: set.diagrams,
            model,
            record,
            table,
        }
    }

    /// The configuration whose diagram has the pattern's propagators.
    fn config(&self, pattern: &Pattern) -> usize {
        let want: BTreeSet<(u64, i64)> = pattern
            .lines
            .iter()
            .map(|l| (l.legs, i64::from(l.pdg)))
            .chain(
                pattern
                    .exchanged
                    .iter()
                    .map(|l| (l.legs, i64::from(l.pdg.abs()))),
            )
            .collect();
        let found: Vec<usize> = (0..self.eval.n_configs())
            .filter(|&c| {
                let diagram = &self.diagrams[self.eval.config_diagram(c).expect("a diagram")];
                self.propagators(diagram) == want
            })
            .collect();
        assert_eq!(
            found.len(),
            1,
            "MadEvent's configuration {want:?}: {found:?}"
        );
        found[0]
    }

    /// A diagram's propagators: a timelike one under the legs it decays to and its
    /// code towards them, a spacelike one under the side of the first leg and its
    /// code's magnitude.
    fn propagators(&self, diagram: &Diagram) -> BTreeSet<(u64, i64)> {
        let all = (1u64 << diagram.n_ext()) - 1;
        diagram
            .props
            .iter()
            .map(|prop| {
                let side = (0..diagram.n_ext())
                    .filter(|&leg| prop.momentum[leg] != 0)
                    .fold(0u64, |mask, leg| mask | (1 << leg));
                match oriented_s_channel_id(prop, diagram, &self.model) {
                    Some(code) if side & 0b11 != 0 => (all & !side, code),
                    Some(code) => (side, code),
                    None => (
                        if side & 1 != 0 { side } else { all & !side },
                        self.model.particle(prop.particle).pdg_code.abs(),
                    ),
                }
            })
            .collect()
    }

    /// The flow carrying the pattern's external lines, and its labels' names there.
    fn flow(&self, pattern: &Pattern) -> (usize, BTreeMap<i32, i32>) {
        let found: Vec<(usize, BTreeMap<i32, i32>)> = (0..self.record.n_flows())
            .filter_map(|flow| {
                let mut names = BTreeMap::new();
                let ours = self.record.leg_colors(flow);
                let agree = ours.iter().flatten().zip(pattern.colors.iter().flatten());
                for (&own, &theirs) in agree {
                    if *names.entry(own).or_insert(theirs) != theirs {
                        return None;
                    }
                }
                let distinct: BTreeSet<i32> = names.values().copied().collect();
                (distinct.len() == names.len()).then_some((flow, names))
            })
            .collect();
        assert_eq!(found.len(), 1, "one flow has the external lines");
        found.into_iter().next().expect("one")
    }
}

/// The status-2 lines of `event`, their labels renamed by `names`; a label of no
/// external leg is renamed by the `made` lines MadEvent has where it has one.
fn written(
    event: &LheEvent,
    names: &BTreeMap<i32, i32>,
    theirs: &BTreeSet<Written>,
) -> BTreeSet<Written> {
    // 1-based record positions, as the mother pointers use.
    let particles = &event.particles;
    let legs_below = |position: usize| -> u64 {
        let mut leg = 1;
        let mut mask = 0;
        for particle in particles.iter().skip(2) {
            if particle.status == STATUS_INTERMEDIATE {
                continue;
            }
            leg += 1;
            let mut up = particle.mothers[0] as usize;
            while up > 2 {
                if up == position {
                    mask |= 1 << leg;
                }
                up = particles[up - 1].mothers[0] as usize;
            }
        }
        mask
    };
    let mut names = names.clone();
    let mut out = BTreeSet::new();
    for (i, particle) in particles.iter().enumerate() {
        if particle.status != STATUS_INTERMEDIATE {
            continue;
        }
        let legs = legs_below(i + 1);
        let up = particle.mothers[0] as usize;
        let mother = if up > 2 { legs_below(up) } else { 0 };
        assert_eq!(
            particle.mothers,
            if up > 2 { [up as i32; 2] } else { [1, 2] }
        );
        let used: BTreeSet<i32> = names.values().copied().collect();
        if let Some(their) = theirs.iter().find(|w| w.0 == legs) {
            for (own, their) in particle.color.iter().zip(their.3) {
                if !names.contains_key(&own.abs()) && !used.contains(&their.abs()) {
                    names.insert(own.abs(), their.abs());
                }
            }
        }
        let color = particle
            .color
            .map(|label| label.signum() * names.get(&label.abs()).copied().unwrap_or(label.abs()));
        out.insert((legs, particle.pdg, mother, color));
    }
    out
}

/// The one line MadEvent writes that is left out here, by row and PDG code: a `d3~`
/// that comes out of an `ε` vertex beside a `ut~` and decays at another, which
/// Pythia rejects in MadEvent's own file.
const LEFT_OUT: (&str, i32) = ("nested", -9000061);

/// The lines MadEvent wrote, without [`LEFT_OUT`].
fn madevents(row: &str, pattern: &Pattern) -> BTreeSet<Written> {
    let listed: Vec<&Line> = pattern
        .lines
        .iter()
        .filter(|l| l.written && (row, l.pdg) != LEFT_OUT)
        .collect();
    listed
        .iter()
        .map(|line| {
            let mother = listed
                .iter()
                .filter(|up| up.legs != line.legs && line.legs & !up.legs == 0)
                .min_by_key(|up| up.legs.count_ones())
                .map_or(0, |up| up.legs);
            (line.legs, line.pdg, mother, line.color)
        })
        .collect()
}

/// Every pattern of resonance lines MadEvent wrote on the toy is written here the
/// same: which propagators, under which mothers, with which colour lines. The one
/// exception is [`LEFT_OUT`]: everything else of those events agrees too, and every
/// other diquark, single, paired or a sextet, is written as MadEvent writes it.
#[test]
fn diquark_events_carry_the_resonance_lines_madevent_writes() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../validation/madgraph/resonance_records_reference.json");
    let reference: Reference =
        serde_json::from_str(&std::fs::read_to_string(path).expect("reference")).expect("JSON");
    let header = EventHeader {
        process_id: 1,
        weight: 1.0,
        scale: 1000.0,
        alpha_qed: 0.0078,
        alpha_qcd: 0.118,
    };
    let mut failures = Vec::new();
    // Diquark lines compared, by what MadEvent wrote: a triplet's one line, a
    // sextet's two.
    let (mut events, mut triplets, mut sextets, mut left_out) = (0, 0, 0, 0);
    for row in &reference.rows {
        let process = Process::new(row);
        for pattern in &row.patterns {
            assert!(
                pattern.leading,
                "the toy's events are all at leading colour"
            );
            assert_eq!(process.record.pdg(), pattern.pdg, "{}", row.name);
            let config = process.config(pattern);
            let (flow, names) = process.flow(pattern);
            let want = madevents(&row.name, pattern);
            for line in pattern.lines.iter().filter(|l| l.written) {
                let out = (row.name.as_str(), line.pdg) == LEFT_OUT;
                left_out += usize::from(out);
                triplets += usize::from(line.pdg.abs() == 9000061 && !out);
                sextets += usize::from(matches!(line.pdg.abs(), 9000062 | 9000063));
            }
            for momenta in &pattern.momenta {
                let mut tally = ResonanceTally::default();
                let event = event_record(
                    &process.record,
                    momenta,
                    &vec![1; momenta.len()],
                    flow,
                    header,
                    Some((&process.table, None)),
                    (Some(config), true),
                    &mut tally,
                )
                .expect("the event is written");
                events += 1;
                let warnings = resonance_warnings(tally, 1);
                let expected = pattern
                    .lines
                    .iter()
                    .any(|l| l.written && (row.name.as_str(), l.pdg) == LEFT_OUT);
                assert_eq!(warnings.len(), usize::from(expected), "{warnings:?}");
                assert!(warnings.iter().all(|w| w.contains("Pythia 8 rejects")));
                let got = written(&event, &names, &want);
                if got != want {
                    failures.push(format!(
                        "{} configuration {}: MadEvent {want:?}, here {got:?}",
                        row.name, pattern.config
                    ));
                }
            }
        }
    }
    println!(
        "{events} events, {triplets} triplet and {sextets} sextet diquark patterns, \
         {left_out} with the line left out"
    );
    assert!(
        failures.is_empty(),
        "{} of {events} events differ:\n{}",
        failures.len(),
        failures.join("\n")
    );
    assert!(triplets >= 20 && sextets >= 20, "{triplets} {sextets}");
    assert!(left_out > 0, "the left-out line is in the reference");
}

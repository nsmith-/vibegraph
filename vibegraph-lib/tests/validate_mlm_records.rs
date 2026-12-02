//! The `<mgrwt>` record of the banked MLM runs, rebuilt event by event from
//! the banked event file alone.
//!
//! # The oracle
//!
//! Every banked MLM run written with `use_syst = T` (`pp_to_llj_mlm`,
//! `pp_to_ll_0j2j_mlm`, `pp_to_ttx_0j1j_mlm`, and `pp_to_llj_xqcut_only` for
//! the unmatched path that clusters for `xqcut`) carries MadEvent's `<mgrwt>`
//! on each of its 10 000 events: the `<rscale>` power and scale, the `<asrwt>`
//! emission scales, each beam's `<pdfrwt>` density chain and `<totfact>`. This
//! test rebuilds each record the way generation does — the production
//! clustering ([`ScaleChoice::cluster_history`]) on this crate's own channel
//! forests of the event's subprocess, `rewgt` for its flavours, and
//! [`LoRecord::fill`] — and compares every field at the digits `E15.8` prints.
//!
//! # What the event file does not say, and how it is chosen
//!
//! The file names the event's flavours and momenta, not the integration
//! channel MadEvent clustered it in, nor (on its face) which beam the matrix
//! element's first leg came from. The beam order is read off the record's own
//! `<pdfrwt>` order (MadEvent writes the matrix element's first leg first).
//! The channel is searched: the event is clustered in each of its
//! subprocess's configurations, and the configurations whose scales reproduce
//! the event's header (`SCALUP` and `AQCDUP` at their printed digits) and,
//! under matching, its `<scales pt_clust_N>` line are the candidates. MadEvent
//! clustered the event in one of them, so the event is judged on the best one
//! ([`best_candidate`]: the most agreeing fields, then the closest
//! `<totfact>`), and the events whose candidates disagree on a field are
//! counted alongside; one with no candidate is reported, not compared. The momentum fractions are
//! read off the record's first chain entries: the written energies are
//! MadEvent's `xbk·ebeam` only to about 2e-7.
//!
//! # What is gated
//!
//! Every field on every row but those in [`INFORMATIONAL_ROWS`] (where only
//! the QCD power and a floor on the compared events are), on this crate's own
//! forests, judged on the best candidate: a printed field within [`FIELD_UNITS`] units of its last digit,
//! `<totfact>` within [`TOTFACT_AGREEMENT`], and the number of events missing
//! either equal to the count pinned in [`KNOWN_MISSES`] (zero where none is).
//! The replay clusters at momenta rebuilt from eleven printed digits, which
//! moves an emission scale and the chain fractions after it by up to five
//! units of the eighth digit (measured: none between five and a hundred on
//! any row), so the tolerance is ten. The record rule itself is gated on
//! MadEvent's own clustering inputs by `validate_mlm_dumps`; the replay on
//! MadGraph's generated forests is informational.
//!
//! # The forests
//!
//! The replay runs twice: on this crate's own channel forests, which is what
//! generation clusters, and on MadGraph's generated ones (each process
//! directory's `configs.inc`, `config_nqcd.inc`, `config_subproc_map.inc`
//! and `leshouche.inc`, where the bundle carries them), informational. Equal
//! tables say a disagreement with MadEvent's record does not come from the
//! forests.
//!
//! # What this cannot see
//!
//! * In the replay, the beam order, each chain's first code and its `x`:
//!   they are read off MadEvent's record, so the replay's fields there
//!   compare an input with itself. `head_census` gates the beam order and
//!   the first codes against the process directories' `leshouche.inc`
//!   instead.
//! * Anything the header already fixes about the clustering: a wrong
//!   clustering that still reproduces `SCALUP`, `AQCDUP` and `pt_clust` is
//!   taken as a candidate. The fields compared are the ones the header does
//!   not carry: the QCD power, the emission scales, the chains' flavours,
//!   fractions and scales, and `<totfact>`.
//! * The integration channel's QCD power against the clustered graph's:
//!   MadEvent builds its clustering table from the configurations that share
//!   the channel's power (`cluster.f:360`), so the two are one number on every
//!   event, and this crate's table is built the same way.
//! * Events whose matrix-element momenta are a symmetry permutation of
//!   identical final-state legs: MadEvent's first call clusters the
//!   unpermuted point (the permuted-`P1` deviation), and the file does not say
//!   which events those are. They are among the events with no candidate.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use rayon::prelude::*;
use vibegraph::coupling::alphas::AlphaSSource;
use vibegraph::coupling::cluster::configs::{derive_channels, DerivedChannels};
use vibegraph::coupling::cluster::graph::{ChannelSet, ColorTable, ConfigForest, ForestLine};
use vibegraph::coupling::cluster::rewgt::rewgt;
use vibegraph::coupling::scales::{ClusterInput, ScaleChoice, ScaleEvent};
use vibegraph::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
use vibegraph::lhef::build::scalup;
use vibegraph::lhef::parse::LheFile;
use vibegraph::lhef::record::{LheEvent, LheParticle, STATUS_INCOMING, STATUS_OUTGOING};
use vibegraph::pdf::{PdfMember, PdfSet};
use vibegraph::runcard::RunCard;
use vibegraph::systematics::record::{LoRecord, RecordInputs};
use vibegraph::ufo::particles::ParticleId;
use vibegraph::ufo::slha::ParamCard;
use vibegraph::ufo::sm::{sm_model as interned_sm, SMRestrict};
use vibegraph::ufo::{EvaluatedModel, UFOModel};
use vibegraph::validation::mlm_replay::{
    best_candidate, leg_class, relative as rel, tightened_cuts, with_card_value, Candidate,
    CutReplay, Deviation,
};

mod common;

use common::banked_lhe::{banked_text, banner_card};

/// The rows written with `use_syst = T` whose `<mgrwt>` carries the MLM
/// terms or the `xqcut` clustering.
const ROWS: [&str; 5] = [
    "pp_to_llj_mlm",
    "pp_to_llj_xqcut_only",
    "pp_to_ttx_0j1j_mlm",
    "pp_to_ll_0j2j_mlm",
    "pp_to_aj_0j2j_mlm",
];

/// `<totfact>` against MadEvent's, relative. The momentum fractions are read
/// off the record at eight digits (half a unit is up to 5e-8), and the
/// densities amplify that by their slope in `x`: measured up to 1.9e-7 on the
/// unmatched row, where every other field agrees.
const TOTFACT_AGREEMENT: f64 = 1e-6;

/// A printed field agrees within this many units of its last digit.
const FIELD_UNITS: f64 = 10.0;

/// `unwgt.f` writes `AQCDUP` as `g²/4/3.1415926`, `π` truncated.
#[allow(clippy::approx_constant)]
const TRUNCATED_PI: f64 = 3.1415926;

/// `SCALUP` and `AQCDUP` are printed with seven significant digits.
const HEADER_AGREEMENT: f64 = 1e-6;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// `pt_clust_N="v"` of an event's `<scales>` line, as `(N, v)`.
fn pt_clust(event: &LheEvent) -> Option<Vec<(usize, String)>> {
    let line = event
        .trailer
        .iter()
        .find(|l| l.trim_start().starts_with("<scales"))?;
    let mut out = Vec::new();
    for chunk in line.split("pt_clust_").skip(1) {
        let (key, rest) = chunk.split_once("=\"")?;
        let (value, _) = rest.split_once('"')?;
        out.push((key.parse().ok()?, value.to_string()));
    }
    Some(out)
}

/// The SM restriction a row's banked proc card imports (`import model
/// sm-<restriction>`), the default where it names none: the masses its
/// clustering and its cuts read are that restriction's.
fn row_model(name: &str) -> std::sync::Arc<UFOModel> {
    let card = std::fs::read_to_string(root().join(format!(
        "validation/madgraph/output/{name}/Cards/proc_card_mg5.dat"
    )))
    .unwrap_or_else(|e| panic!("{name}: the banked proc card: {e}"));
    let suffix = card.lines().find_map(|l| {
        l.trim()
            .strip_prefix("import model sm-")
            .map(|s| s.trim().to_string())
    });
    let restrict = SMRestrict::from_suffix(suffix.as_deref())
        .unwrap_or_else(|| panic!("{name}: no interned SM restriction {suffix:?}"));
    interned_sm(restrict)
}

/// One row: its card as MadEvent ran it, the prescription this crate compiles
/// from it, and the channel forests of each subprocess its events name.
struct Row {
    card: RunCard,
    choice: ScaleChoice,
    model: std::sync::Arc<UFOModel>,
    evaluated: EvaluatedModel,
    colors: ColorTable,
    alpha_s: AlphaSSource,
    pdf: PdfMember,
    ebeam: [f64; 2],
}

impl Row {
    fn load(name: &str, banner: &str) -> Self {
        let card = RunCard::parse(banner).unwrap_or_else(|e| panic!("{name}: run card: {e}"));
        let choice = ScaleChoice::from_run_card(&card)
            .unwrap_or_else(|e| panic!("{name}: scale prescription: {e}"));
        let model = row_model(name);
        let evaluated = EvaluatedModel::from_model(model.clone());
        let colors = ColorTable::new(
            model.particles.values().map(|p| (p.pdg_code, p.color)),
            card.maxjetflavor,
        );
        let params = ParamCard::from_file(&root().join(format!(
            "validation/madgraph/output/{name}/Cards/param_card.dat"
        )))
        .expect("param card");
        let a_s = params.get("sminputs", &[3]).expect("aS in SMINPUTS");
        let alpha_s = AlphaSSource::from_run_card(
            &card,
            a_s,
            common::pdfset::set_alpha_s_info(&card).as_ref(),
        )
        .unwrap_or_else(|e| panic!("{name}: alpha_s: {e}"));
        let set = "NNPDF23_lo_as_0130_qed";
        assert_eq!(card.lhaid, 247000, "{name}: the PDF set");
        let pdf = PdfSet::load(&root().join("validation/pdf").join(set), set)
            .unwrap_or_else(|e| panic!("{name}: PDF set: {e}"))
            .member(0)
            .expect("PDF member 0");
        let ebeam = [card.ebeam1, card.ebeam2];
        Row {
            card,
            choice,
            model,
            evaluated,
            colors,
            alpha_s,
            pdf,
            ebeam,
        }
    }

    fn name_of(&self, pdg: i64) -> String {
        self.model
            .particles
            .values()
            .find(|p| p.pdg_code == pdg)
            .unwrap_or_else(|| panic!("no particle {pdg}"))
            .name
            .clone()
    }

    /// The channel forests of one concrete subprocess, its legs in the
    /// matrix element's order.
    fn channels(&self, legs: &[i64]) -> Option<DerivedChannels> {
        let names: Vec<String> = legs.iter().map(|&c| self.name_of(c)).collect();
        let line = format!(
            "generate {} {} > {}",
            names[0],
            names[1],
            names[2..].join(" ")
        );
        let parsed = parse_proc_card(&line, &ParsingOptions::default()).ok()?;
        let sets = generate_from_proc_card(&parsed, self.model.as_ref()).ok()?;
        let set = sets.iter().find(|s| {
            !s.diagrams.is_empty()
                && s.particles_in
                    .iter()
                    .chain(&s.particles_out)
                    .collect::<Vec<_>>()
                    == names.iter().collect::<Vec<_>>()
        })?;
        let externals: Vec<ParticleId> = names
            .iter()
            .map(|n| self.model.particle_id(n).expect("external in model"))
            .collect();
        derive_channels(
            &set.diagrams,
            &externals,
            2,
            self.model.as_ref(),
            &self.evaluated,
        )
        .ok()
    }
}

/// A fixed-form source's statements, continuation lines (a non-blank sixth
/// column) joined onto the line they continue.
fn statements(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for raw in text.lines() {
        let continued = raw.len() > 5
            && !raw.starts_with(['C', 'c', '!'])
            && raw[..5].trim().is_empty()
            && !raw[5..6].trim().is_empty();
        if continued {
            out.last_mut()
                .expect("a statement to continue")
                .push_str(raw[6..].trim());
        } else {
            out.push(raw.trim().to_string());
        }
    }
    out
}

/// `DATA (NAME(I,a,b),I=1,n)/v,…/` or `DATA NAME(a,b)/v/`: the two indices
/// after the loop variable and the values.
fn data_args(line: &str, open: &str) -> Option<(i64, i64, Vec<i64>)> {
    let at = line.find(open)?;
    let inner = &line[at + open.len()..];
    let close = inner.find(')')?;
    let head: Vec<&str> = inner[..close].split(',').collect();
    let slash = line.find('/')?;
    let values: Vec<i64> = line[slash + 1..]
        .trim_end()
        .trim_end_matches('/')
        .split(',')
        .map(|v| v.trim().parse().expect("an integer DATA value"))
        .collect();
    let (a, b) = match head.len() {
        3 => (head[1], head[2]),
        2 => (head[0], head[1]),
        _ => (head[0], "0"),
    };
    Some((a.trim().parse().ok()?, b.trim().parse().ok()?, values))
}

/// A process directory as MadGraph generated it: the group's channel forests
/// (`configs.inc`, `config_nqcd.inc`), which subprocess contributes to which
/// channel (`config_subproc_map.inc`), and each subprocess's flavour rows
/// (`leshouche.inc`'s `IDUP(i, ipsel, iproc)`). The masses and widths are the
/// ones the derived forests read, so the two differ only in structure.
struct Generated {
    n_external: usize,
    configs: Vec<ConfigForest>,
    contributes: Vec<Vec<bool>>,
    /// `flavours[iproc - 1]`: every `IDUP` row of the subprocess.
    flavours: Vec<Vec<Vec<i64>>>,
}

impl Generated {
    fn load(dir: &Path, row: &Row) -> Self {
        let read = |name: &str| {
            std::fs::read_to_string(dir.join(name))
                .unwrap_or_else(|e| panic!("{}: {e}", dir.join(name).display()))
        };
        let mut lines: BTreeMap<(usize, i32), ForestLine> = BTreeMap::new();
        fn entry(
            lines: &mut BTreeMap<(usize, i32), ForestLine>,
            c: i64,
            k: i64,
        ) -> &mut ForestLine {
            lines.entry((c as usize, k as i32)).or_insert(ForestLine {
                index: k as i32,
                daughters: [0, 0],
                tprid: 0,
                sprop: Vec::new(),
                mass: 0.0,
                width: 0.0,
                forced: false,
            })
        }
        for line in statements(&read("configs.inc")) {
            if let Some((k, c, v)) = data_args(&line, "(IFOREST(I,") {
                entry(&mut lines, c, k).daughters = [v[0] as i32, v[1] as i32];
            } else if let Some((k, c, v)) = data_args(&line, "(SPROP(I,") {
                entry(&mut lines, c, k).sprop = v;
            } else if let Some((k, c, v)) = data_args(&line, "TPRID(") {
                entry(&mut lines, c, k).tprid = v[0];
            }
        }
        let n_configs = lines.keys().map(|(c, _)| *c).max().expect("a config");
        let mut configs = vec![ConfigForest::default(); n_configs];
        for ((c, _), line) in lines {
            configs[c - 1].lines.push(line);
        }
        let particle = |pdg: i64| {
            let name = row.name_of(pdg.abs());
            row.model.particle_id(&name).expect("in the model")
        };
        for config in &mut configs {
            config.lines.sort_by_key(|line| -line.index);
            let closing = config.lines.last().map(|l| l.index);
            for line in &mut config.lines {
                if line.tprid == 0 {
                    // Timelike: every subprocess with a diagram in the channel
                    // names the same particle up to charge on a line the
                    // clustering weighs.
                    if let Some(&code) = line.sprop.iter().find(|&&c| c != 0) {
                        let id = particle(code);
                        line.mass = row.evaluated.mass(id);
                        line.width = row.evaluated.width(id);
                    }
                } else if Some(line.index) != closing {
                    line.mass = row.evaluated.mass(particle(line.tprid));
                    line.width = row.evaluated.width(particle(line.tprid));
                }
            }
        }
        for raw in read("config_nqcd.inc").lines() {
            if let Some((c, _, v)) = data_args(raw, "NQCD(") {
                configs[c as usize - 1].nqcd = v[0];
            }
        }
        let mut contributes: Vec<Vec<bool>> = Vec::new();
        for line in statements(&read("config_subproc_map.inc")) {
            let Some((c, _, v)) = data_args(&line, "(CONFSUB(I,") else {
                continue;
            };
            if contributes.is_empty() {
                contributes = vec![vec![false; n_configs]; v.len()];
            }
            for (iproc, diagram) in v.iter().enumerate() {
                contributes[iproc][c as usize - 1] = *diagram != 0;
            }
        }
        let mut flavours = vec![Vec::new(); contributes.len()];
        for line in statements(&read("leshouche.inc")) {
            if let Some((_, iproc, v)) = data_args(&line, "(IDUP(I,") {
                flavours[iproc as usize - 1].push(v);
            }
        }
        Generated {
            n_external: configs
                .iter()
                .flat_map(|c| &c.lines)
                .flat_map(|l| l.daughters)
                .max()
                .expect("an external leg") as usize,
            configs,
            contributes,
            flavours,
        }
    }

    /// The channel set and subprocess (from 1) of the event whose legs, in
    /// the matrix element's order, are `legs`.
    fn channels(&self, legs: &[i64]) -> Option<(ChannelSet, usize)> {
        let iproc = self
            .flavours
            .iter()
            .position(|rows| rows.iter().any(|r| r == legs))?;
        let mut configs = self.configs.clone();
        for config in &mut configs {
            for line in &mut config.lines {
                if line.tprid == 0 {
                    let code = line.sprop[iproc];
                    line.sprop = vec![code; self.contributes.len()];
                }
            }
        }
        Some((
            ChannelSet {
                n_external: self.n_external,
                n_incoming: 2,
                configs,
                external_pdg: vec![legs.to_vec(); self.contributes.len()],
                contributes: self.contributes.clone(),
            },
            iproc + 1,
        ))
    }
}

/// What one event's comparison found.
#[derive(Default)]
struct Outcome {
    /// Configurations whose scales reproduce the header.
    candidates: usize,
    /// Per field: whether the best candidate's record agrees with MadEvent's.
    fields: Vec<(&'static str, bool)>,
    /// Per field: how far the best candidate's record is from MadEvent's.
    deviations: Vec<(&'static str, Deviation)>,
    /// The best candidate's `<totfact>` relative deviation.
    totfact: f64,
    /// Candidates disagreeing among themselves on any printed field.
    ambiguous: bool,
    /// Candidates disagreeing on whether some field agrees with MadEvent's:
    /// the events the best-candidate rule decides.
    split: bool,
    /// The best candidate's record and MadEvent's, where a field differs.
    shown: Option<(Vec<String>, Vec<String>)>,
    /// The candidates came from momenta with the photon's transverse momentum
    /// nudged off a clustering tie.
    nudged: bool,
}

const PHOTON: i64 = 22;

/// Relative nudges to an outgoing photon's transverse momentum, tried in turn
/// until some configuration reproduces the header: test-side tie resolution
/// on printed momenta. In a `2 → 2` stage the photon's transverse momentum
/// equals its recoil's, so the merge that radiates the photon and the one that
/// radiates the recoil have equal measures. MadEvent breaks that tie on its
/// own momenta; the eleven printed digits cannot say which way, so each side
/// is tried in turn. The largest nudge moves a replayed scale by at most ten
/// units of the record's eighth digit, within [`FIELD_UNITS`].
const PHOTON_NUDGES: [f64; 7] = [0.0, -1e-9, 1e-9, -1e-8, 1e-8, -1e-7, 1e-7];

fn compare_event(
    row: &Row,
    sets: &HashMap<Vec<i64>, Option<(ChannelSet, usize)>>,
    event: &LheEvent,
) -> Option<Outcome> {
    let theirs = LoRecord::parse(&event.trailer).ok()??;
    let matched = row.choice.rewgt_settings().is_some();
    // The matrix element's first leg is the beam MadEvent writes first.
    let flipped = theirs.beam_order == [2, 1];
    let incoming: Vec<usize> = (0..event.particles.len())
        .filter(|&k| event.particles[k].status == STATUS_INCOMING)
        .collect();
    let outgoing: Vec<usize> = (0..event.particles.len())
        .filter(|&k| event.particles[k].status == STATUS_OUTGOING)
        .collect();
    let me_in = if flipped {
        [incoming[1], incoming[0]]
    } else {
        [incoming[0], incoming[1]]
    };
    let legs: Vec<i64> = me_in
        .iter()
        .chain(&outgoing)
        .map(|&k| i64::from(event.particles[k].pdg))
        .collect();
    let (set, iproc) = sets.get(&legs)?.as_ref()?;

    // The partonic frame, the matrix element's first leg along +z.
    let x_lab = [0, 1].map(|b| event.particles[incoming[b]].momentum[0] / row.ebeam[b]);
    let beta = (x_lab[0] - x_lab[1]) / (x_lab[0] + x_lab[1]);
    let gamma = 1.0 / (1.0 - beta * beta).sqrt();
    let to_cm = |p: [f64; 4]| {
        let e = gamma * (p[0] - beta * p[3]);
        let pz = gamma * (p[3] - beta * p[0]);
        if flipped {
            [e, p[1], -p[2], -pz]
        } else {
            [e, p[1], p[2], pz]
        }
    };
    let momenta: Vec<[f64; 4]> = me_in
        .iter()
        .chain(&outgoing)
        .map(|&k| to_cm(event.particles[k].momentum))
        .collect();
    let labels: [u8; 2] = if flipped { [2, 1] } else { [1, 2] };
    // The momentum fractions are MadEvent's `xbk`, as its record prints them:
    // the written energies are `xbk·ebeam` only to about 2e-7, opposite on
    // the two beams (a rapidity offset of the boost to the lab), which is more
    // than the eighth digit the record keeps.
    let x = labels.map(|l| theirs.beams[usize::from(l) - 1].entries[0].1);
    // Each chain's first code is `ipdgcl(j, igraphs(1))` as `rewgt` reads it
    // after its own clustering (`reweight.f:1479`), a slot `:1439-1440` filled
    // with the event's flavour under the graph the first call named. Where the
    // two calls named different graphs the slot holds the flavour another
    // point of the same subprocess left there, which the file cannot say: such
    // a code is read off the record here, and `head_census` gates that every
    // one is a flavour of the event's own subprocess on that leg.
    let heads = labels.map(|l| theirs.beams[usize::from(l) - 1].entries[0].0);
    let printed_pt = if matched { pt_clust(event) } else { None };

    let mut out = Outcome::default();
    let mut seen: Option<Vec<String>> = None;
    let mut candidates: Vec<(Candidate, Vec<String>)> = Vec::new();
    for nudge in PHOTON_NUDGES {
        if !candidates.is_empty() {
            break;
        }
        if nudge != 0.0 && !legs[2..].contains(&PHOTON) {
            break;
        }
        out.nudged = nudge != 0.0;
        let momenta: Vec<[f64; 4]> = momenta
            .iter()
            .zip(&legs)
            .enumerate()
            .map(|(k, (&p, &pdg))| {
                if k < 2 || pdg != PHOTON || nudge == 0.0 {
                    return p;
                }
                let [_, px, py, pz] = p;
                let (px, py) = (px * (1.0 + nudge), py * (1.0 + nudge));
                [(px * px + py * py + pz * pz).sqrt(), px, py, pz]
            })
            .collect();
        for config in 1..=set.configs.len() {
            if !set.contributes[iproc - 1][config - 1] {
                continue;
            }
            let input = ClusterInput {
                set,
                colors: &row.colors,
                this_config: config,
                iproc: *iproc,
                tables: None,
            };
            let Ok(history) = row.choice.cluster_history(
                &ScaleEvent {
                    incoming: [momenta[0], momenta[1]],
                    outgoing: &momenta[2..],
                },
                &input,
            ) else {
                continue;
            };
            let scales = history.event_scales();
            if rel(scalup(&scales), event.scale) > HEADER_AGREEMENT
                || rel(
                    row.alpha_s.eval(scales.mu_r) * TRUNCATED_PI / std::f64::consts::PI,
                    event.alpha_qcd,
                ) > HEADER_AGREEMENT
            {
                continue;
            }
            if let Some(printed) = &printed_pt {
                let Some(record) = history.matched_record(&row.colors) else {
                    continue;
                };
                // `pt_clust_N` names the event's line N; the outgoing legs keep
                // the file's order.
                let ok = printed.iter().all(|(n, v)| {
                    outgoing
                        .iter()
                        .position(|&k| k + 1 == *n)
                        .is_some_and(|leg| format!("{:.5}", record.ptclus[leg + 2]) == *v)
                });
                if !ok {
                    continue;
                }
            }
            let graph = scales.graph.expect("a clustered event");
            let n_qcd = u32::try_from(set.configs[graph].nqcd).expect("a QCD power");
            let last = history.second.as_ref().unwrap_or(&history.first);
            let factor = match (row.choice.rewgt_settings(), history.rewgt_history()) {
                (Some(settings), Some(h)) => rewgt(
                    &h,
                    &row.colors,
                    &settings,
                    &legs,
                    x,
                    |q| row.alpha_s.eval(q),
                    |pdg, x, q2| row.pdf.xfx_q2(pdg as i32, x, q2),
                )
                .ok(),
                _ => None,
            };
            if matched && factor.is_none() {
                continue;
            }
            let inputs = RecordInputs {
                n_qcd,
                mu_r: last.mu_r,
                incoming: heads,
                x,
                mu_f: last.q2fact.map(f64::sqrt),
                labels,
                asref: if matched {
                    row.alpha_s.eval(history.first.mu_r)
                } else {
                    0.0
                },
                rewgt: factor.as_ref(),
            };
            let Ok(full) =
                LoRecord::fill(&inputs, |pdg, x, q2| row.pdf.try_xfx_q2(pdg as i32, x, q2))
            else {
                continue;
            };
            let ours = full.as_written();
            let lines = ours.lines();
            let printed: Vec<String> = lines[..lines.len() - 2].to_vec();
            if let Some(first) = &seen {
                out.ambiguous |= *first != printed;
            } else {
                seen = Some(printed);
            }
            candidates.push((Candidate::compare(&full, &theirs, FIELD_UNITS), lines));
        }
    }
    out.candidates = candidates.len();
    let comparisons: Vec<Candidate> = candidates.iter().map(|(c, _)| c.clone()).collect();
    if let Some(best) = best_candidate(&comparisons) {
        let (chosen, lines) = &candidates[best];
        out.split = comparisons.iter().any(|c| c.fields != chosen.fields);
        if chosen.fields.iter().any(|(_, ok)| !ok) || chosen.totfact > TOTFACT_AGREEMENT {
            out.shown = Some((lines.clone(), theirs.lines()));
        }
        out.fields = chosen.fields.clone();
        out.deviations = chosen.deviations.clone();
        out.totfact = chosen.totfact;
    }
    Some(out)
}

/// Every subprocess a file's events name, in the matrix element's leg order.
fn event_legs(file: &LheFile) -> Vec<Vec<i64>> {
    let mut keys: Vec<Vec<i64>> = Vec::new();
    for event in &file.events {
        let Ok(Some(record)) = LoRecord::parse(&event.trailer) else {
            continue;
        };
        let incoming: Vec<i64> = event
            .particles
            .iter()
            .filter(|p| p.status == STATUS_INCOMING)
            .map(|p| i64::from(p.pdg))
            .collect();
        let mut legs = if record.beam_order == [2, 1] {
            vec![incoming[1], incoming[0]]
        } else {
            incoming
        };
        legs.extend(
            event
                .particles
                .iter()
                .filter(|p| p.status == STATUS_OUTGOING)
                .map(|p| i64::from(p.pdg)),
        );
        if !keys.contains(&legs) {
            keys.push(legs);
        }
    }
    keys
}

/// Replay every event of `file` against `sets` and print the field table;
/// with `gate`, the gated fields' misses are pushed to `failures`.
fn tabulate(
    name: &str,
    forests: &str,
    file: &LheFile,
    row: &Row,
    sets: &HashMap<Vec<i64>, Option<(ChannelSet, usize)>>,
    gate: bool,
    failures: &mut Vec<String>,
) {
    let outcomes: Vec<Option<Outcome>> = file
        .events
        .par_iter()
        .map(|event| compare_event(row, sets, event))
        .collect();

    let mut fields: BTreeMap<&'static str, (usize, usize)> = BTreeMap::new();
    // Per field: events off by more than one unit, structurally, and the
    // worst finite difference in units and relatively; and a histogram of
    // the finite differences over 1, 2, 5, 10, 100 units.
    let mut spread: BTreeMap<&'static str, (usize, usize, f64, f64, [usize; 6])> = BTreeMap::new();
    let (mut compared, mut no_candidate, mut ambiguous, mut no_set) = (0, 0, 0, 0);
    let mut split = 0usize;
    let mut worst_totfact = 0.0f64;
    // `<totfact>`'s relative deviations over 1e-7, 1e-6, 1e-5, 1e-4, 1e-2.
    let mut totfact_bins = [0usize; 6];
    let mut totfact_ok = 0usize;
    let mut shown: Vec<String> = Vec::new();
    // The events (indices into the file) each field misses on, and those
    // `<totfact>` misses on, for joining against other per-event oracles.
    let mut missed: BTreeMap<&'static str, Vec<usize>> = BTreeMap::new();
    // The events no configuration reproduces, by outgoing-leg count and by
    // whether two outgoing legs share a flavour (where the matrix element may
    // have read a symmetry permutation of them), against all events so.
    let mut unmatched: BTreeMap<(usize, bool), (usize, usize)> = BTreeMap::new();
    let mut nudged = 0usize;
    for (index, outcome) in outcomes.iter().enumerate() {
        let Some(o) = outcome else {
            no_set += 1;
            continue;
        };
        let event = &file.events[index];
        let out: Vec<i32> = event
            .particles
            .iter()
            .filter(|p| p.status == STATUS_OUTGOING)
            .map(|p| p.pdg)
            .collect();
        let shared = out
            .iter()
            .enumerate()
            .any(|(i, a)| out[i + 1..].contains(a));
        let cell = unmatched.entry((out.len(), shared)).or_default();
        cell.1 += 1;
        if o.candidates == 0 {
            no_candidate += 1;
            cell.0 += 1;
            continue;
        }
        compared += 1;
        nudged += usize::from(o.nudged);
        for (field, ok) in &o.fields {
            if !ok {
                missed.entry(field).or_default().push(index);
            }
        }
        if o.totfact > TOTFACT_AGREEMENT {
            missed.entry("<totfact>").or_default().push(index);
        }
        ambiguous += usize::from(o.ambiguous);
        split += usize::from(o.split);
        if let (Some((ours, theirs)), true) = (&o.shown, shown.len() < 6) {
            shown.push(format!(
                "  differs:\n    ours   {}\n    theirs {}",
                ours[1..6].join(" "),
                theirs[1..6].join(" ")
            ));
        }
        for (field, d) in &o.deviations {
            let e = spread.entry(field).or_insert((0, 0, 0.0, 0.0, [0; 6]));
            if d.units.is_infinite() {
                e.1 += 1;
                continue;
            }
            e.0 += usize::from(!d.within(1.0));
            e.2 = e.2.max(d.units);
            e.3 = e.3.max(d.relative);
            let bin = [1.0, 2.0, 5.0, 10.0, 100.0]
                .iter()
                .position(|&edge| d.within(edge))
                .unwrap_or(5);
            e.4[bin] += 1;
        }
        for (field, ok) in &o.fields {
            let entry = fields.entry(field).or_insert((0, 0));
            entry.0 += usize::from(*ok);
            entry.1 += 1;
        }
        worst_totfact = worst_totfact.max(o.totfact);
        totfact_ok += usize::from(o.totfact <= TOTFACT_AGREEMENT);
        let bin = [1e-7, 1e-6, 1e-5, 1e-4, 1e-2]
            .iter()
            .position(|&edge| o.totfact <= edge)
            .unwrap_or(5);
        totfact_bins[bin] += 1;
    }
    println!(
        "\n{name}, {forests}: {} events, {} subprocesses; {compared} compared, {no_candidate} \
         with no configuration reproducing the header, {no_set} without a record or a \
         subprocess; {ambiguous} with candidates disagreeing among themselves, {split} of \
         them on whether a field agrees (judged on the best candidate)",
        file.events.len(),
        sets.len()
    );
    if nudged > 0 {
        println!(
            "  {nudged} compared only with the photon's transverse momentum nudged off a \
             clustering tie"
        );
    }
    for line in &shown {
        println!("{line}");
    }
    if no_candidate > 0 {
        for ((legs, shared), (n, of)) in &unmatched {
            println!(
                "  no configuration reproduces the header: {n} of {of} events with {legs} \
                 outgoing legs{}",
                if *shared {
                    ", two of one flavour"
                } else {
                    ", all flavours distinct"
                }
            );
        }
    }
    // On a row in `INFORMATIONAL_ROWS` only the QCD power is gated, with the
    // compared count held to its floor.
    let floor = INFORMATIONAL_ROWS
        .iter()
        .find(|(r, _)| *r == name)
        .map(|(_, n)| *n);
    let gated = |field: &str| gate && (floor.is_none() || field == QCD_POWER);
    let pinned = |field: &str| {
        KNOWN_MISSES
            .iter()
            .find(|(r, f, _)| *r == name && *f == field)
            .map_or(0, |(_, _, n)| *n)
    };
    for (field, (ok, n)) in &fields {
        let expected = pinned(field);
        println!(
            "  {field:<36} {ok:>6}/{n}{}",
            match (gated(field), expected) {
                (false, _) => "  (info)".to_string(),
                (true, 0) => String::new(),
                (true, k) => format!("  ({k} pinned)"),
            }
        );
        if gated(field) && n - ok != expected {
            failures.push(format!(
                "{name}: {field} {ok}/{n}, {expected} misses pinned"
            ));
        }
    }
    println!(
        "  {:<36} {:>6} {:>6} {:>9} {:>9}  units <=1/2/5/10/100/more",
        "field", "> 1u", "struct", "worst u", "worst rel"
    );
    for (field, (over, structural, units, relative, bins)) in &spread {
        println!("  {field:<36} {over:>6} {structural:>6} {units:>9.1} {relative:>9.2e}  {bins:?}");
    }
    println!(
        "  {:<36} relative <=1e-7/1e-6/1e-5/1e-4/1e-2/more {totfact_bins:?}",
        "<totfact>"
    );
    let expected = pinned("<totfact>");
    println!(
        "  {:<36} {totfact_ok:>6}/{compared}  worst {worst_totfact:.2e}{}",
        "<totfact>",
        match (gated("<totfact>"), expected) {
            (false, _) => "  (info)".to_string(),
            (true, 0) => String::new(),
            (true, k) => format!("  ({k} pinned)"),
        }
    );
    for (field, events) in &missed {
        println!("  {field} misses on events {events:?}");
    }
    if gated("<totfact>") && compared - totfact_ok != expected {
        failures.push(format!(
            "{name}: <totfact> {totfact_ok}/{compared}, {expected} misses pinned"
        ));
    }
    match floor {
        Some(floor) if gate && compared < floor => failures.push(format!(
            "{name}: only {compared} of {} events reached a comparison, under the floor {floor}",
            file.events.len()
        )),
        None if gate && compared * 10 < file.events.len() * 9 => failures.push(format!(
            "{name}: only {compared} of {} events reached a comparison",
            file.events.len()
        )),
        _ => {}
    }
}

/// The field every row gates, informational rows included.
const QCD_POWER: &str = "<rscale> power";

/// Rows whose record fields are informational, each with the number of
/// events that must still reach a comparison.
///
/// * `pp_to_aj_0j2j_mlm`: the replay cannot tell which of two equal
///   clustering measures MadEvent took where the printed momenta leave them
///   tied (the photon nudge resolves the final photon-recoil tie only), nor
///   which permutation of two same-flavour outgoing legs its matrix element
///   read. About an eighth of the events reproduce no header, and some
///   compared ones take another clustering history than MadEvent's. The QCD
///   power stays gated, and the floor keeps the compared count from falling.
const INFORMATIONAL_ROWS: &[(&str, usize)] = &[("pp_to_aj_0j2j_mlm", 8783)];

/// Per row and field, the events this crate's record is known to miss
/// MadEvent's on, beyond [`FIELD_UNITS`] (or [`TOTFACT_AGREEMENT`]); every
/// other field of every row is gated at zero misses.
///
/// * `pp_to_ttx_0j1j_mlm`, beam 2's chain scale: on 9% of the events
///   MadEvent seeds the unclustered beam's chain at the emission scale where
///   this crate seeds it at `μF`, more than a hundred units of the last digit
///   off (none between ten and a hundred). It is not a limit of this replay:
///   on each of these events every contributing configuration clusters, and
///   none, whether or not it reproduces the header, gives MadEvent's seed.
///   It is not MadEvent's unpermuted first call either, which moves no
///   first-call scale on this row. The cause is open.
/// * `pp_to_ttx_0j1j_mlm`, `<totfact>`: off by more than 1e-4 (most by more
///   than 1e-2) on every event above and on 1428 more whose printed fields
///   all agree, so through a density the record does not print (none between
///   1e-6 and 1e-4).
/// * `pp_to_ll_0j2j_mlm`, beam 1's chain on one event: this crate writes a
///   second entry at the same fraction and scale as the first (`2`, then
///   `21`), a step MadEvent leaves out; `<totfact>` agrees, the step's
///   density ratio being one.
const KNOWN_MISSES: &[(&str, &str, usize)] = &[
    ("pp_to_ttx_0j1j_mlm", "<pdfrwt beam=2> q", 892),
    ("pp_to_ttx_0j1j_mlm", "<totfact>", 2320),
    ("pp_to_ll_0j2j_mlm", "<pdfrwt beam=1> count and codes", 1),
    ("pp_to_ll_0j2j_mlm", "<pdfrwt beam=1> x", 1),
    ("pp_to_ll_0j2j_mlm", "<pdfrwt beam=1> q", 1),
];

/// Per row, the chain heads that are not the written flavour of their leg,
/// counted per beam over the banked file: MadEvent's slot left by another
/// point (see `compare_event`), on the rows with symmetry-permuted channels.
const STALE_HEADS: [(&str, usize); 5] = [
    ("pp_to_llj_mlm", 0),
    ("pp_to_llj_xqcut_only", 0),
    ("pp_to_ttx_0j1j_mlm", 219),
    ("pp_to_ll_0j2j_mlm", 31),
    ("pp_to_aj_0j2j_mlm", 469),
];

/// Every subprocess of a row's process directories, one entry per
/// `(directory, IPROC)`, each holding its `IDUP(i, IPSEL, IPROC)` rows; empty
/// where the bundle carries no `leshouche.inc`.
fn idup_tables(name: &str) -> Vec<Vec<Vec<i64>>> {
    let mut tables = Vec::new();
    for dir in process_directories(name) {
        let Ok(text) = std::fs::read_to_string(dir.join("leshouche.inc")) else {
            continue;
        };
        let mut by_iproc: BTreeMap<i64, Vec<Vec<i64>>> = BTreeMap::new();
        for line in statements(&text) {
            if let Some((_, iproc, v)) = data_args(&line, "(IDUP(I,") {
                by_iproc.entry(iproc).or_default().push(v);
            }
        }
        tables.extend(by_iproc.into_values());
    }
    tables
}

/// What the banked records say of each event's incoming partons, against the
/// subprocess tables, gated:
///
/// * the beam order: the record writes the matrix element's first leg under
///   beam 2 (`unwgt.f`'s `flip`, `P1`'s first leg along −z) exactly where the
///   written flavours, beam 1 first, are no subprocess's row and beam 2 first
///   are one (`IMIRROR = 2`);
/// * each chain head that is not its leg's written flavour is a flavour
///   another `IPSEL` of the event's own `IPROC` carries on that leg, as a slot
///   only that subprocess's points write can hold, and their number is the
///   one pinned in [`STALE_HEADS`].
fn head_census(name: &str, file: &LheFile, failures: &mut Vec<String>) {
    let tables = idup_tables(name);
    if tables.is_empty() {
        vibegraph::validation::require(
            GATE,
            "the process directories' leshouche.inc",
            format!("validation/madgraph/output/{name}/SubProcesses"),
        );
    }
    let find = |legs: &[i64]| tables.iter().position(|t| t.iter().any(|r| r == legs));
    let (mut order_ok, mut compared, mut stale, mut foreign) = (0usize, 0usize, 0usize, 0usize);
    let mut pairs: BTreeMap<(i64, i64), usize> = BTreeMap::new();
    for event in &file.events {
        let Ok(Some(theirs)) = LoRecord::parse(&event.trailer) else {
            continue;
        };
        let mut incoming: Vec<&LheParticle> = event
            .particles
            .iter()
            .filter(|p| p.status == STATUS_INCOMING)
            .collect();
        incoming.sort_by(|a, b| b.momentum[3].total_cmp(&a.momentum[3]));
        let outgoing = event
            .particles
            .iter()
            .filter(|p| p.status == STATUS_OUTGOING)
            .map(|p| i64::from(p.pdg));
        let beam = [i64::from(incoming[0].pdg), i64::from(incoming[1].pdg)];
        let direct: Vec<i64> = beam.iter().copied().chain(outgoing.clone()).collect();
        let mirror: Vec<i64> = [beam[1], beam[0]].into_iter().chain(outgoing).collect();
        let (expected, legs, table) = match (find(&direct), find(&mirror)) {
            (Some(t), _) => ([1u8, 2], direct, t),
            (None, Some(t)) => ([2, 1], mirror, t),
            (None, None) => continue,
        };
        compared += 1;
        order_ok += usize::from(theirs.beam_order == expected);
        for j in 0..2 {
            let label = usize::from(expected[j]);
            let Some(&(head, _, _)) = theirs.beams[label - 1].entries.first() else {
                continue;
            };
            if head != legs[j] {
                stale += 1;
                *pairs.entry((legs[j], head)).or_default() += 1;
                foreign += usize::from(!tables[table].iter().any(|r| r[j] == head));
            }
        }
    }
    let pinned = STALE_HEADS
        .iter()
        .find(|(row, _)| *row == name)
        .map(|(_, n)| *n);
    println!(
        "\n{name}: head census over {compared} events: beam order the mirror reading on \
         {order_ok}/{compared}; chain heads other than the written flavour: {stale} (pinned \
         {pinned:?}), of which outside the event's own subprocess {foreign}; (written, head) {pairs:?}"
    );
    if order_ok != compared {
        failures.push(format!(
            "{name}: beam order not the mirror reading on {} events",
            compared - order_ok
        ));
    }
    if foreign != 0 || Some(stale) != pinned {
        failures.push(format!(
            "{name}: {stale} stale chain heads (pinned {pinned:?}), {foreign} outside the event's subprocess"
        ));
    }
    if compared * 10 < file.events.len() * 9 {
        failures.push(format!(
            "{name}: the head census read only {compared} of {} events",
            file.events.len()
        ));
    }
}

/// The gate's name, for an input it finds missing.
const GATE: &str = "the_mgrwt_record_is_madevents_on_every_banked_mlm_event";

/// Every entry of a row's `SubProcesses` directory, sorted.
fn process_directories(name: &str) -> Vec<PathBuf> {
    let subprocesses = root()
        .join("validation/madgraph/output")
        .join(name)
        .join("SubProcesses");
    let entries = std::fs::read_dir(&subprocesses).unwrap_or_else(|e| {
        vibegraph::validation::require(
            GATE,
            "the banked process directories",
            format!("{}: {e}", subprocesses.display()),
        )
    });
    let mut dirs: Vec<PathBuf> = entries
        .map(|e| e.expect("a directory entry reads").path())
        .collect();
    dirs.sort();
    dirs
}

#[test]
fn the_mgrwt_record_is_madevents_on_every_banked_mlm_event() {
    let mut failures = Vec::new();
    for name in ROWS {
        let text = banked_text(name);
        let file = LheFile::parse(&text).expect("the banked file parses");
        let row = Row::load(name, &banner_card(&text));
        assert!(row.card.get("use_syst").expect("known").as_bool());
        head_census(name, &file, &mut failures);
        let keys = event_legs(&file);
        let derived: HashMap<Vec<i64>, Option<(ChannelSet, usize)>> = keys
            .par_iter()
            .map(|legs| (legs.clone(), row.channels(legs).map(|d| (d.set, 1))))
            .collect();
        tabulate(
            name,
            "this crate's forests",
            &file,
            &row,
            &derived,
            true,
            &mut failures,
        );

        // The same replay on MadGraph's generated forests, where the bundle
        // carries the process directories' `configs.inc`.
        let mut directories: Vec<Generated> = Vec::new();
        for dir in process_directories(name) {
            if dir.join("configs.inc").is_file() && dir.join("config_subproc_map.inc").is_file() {
                directories.push(Generated::load(&dir, &row));
            }
        }
        if directories.is_empty() {
            println!("{name}: no generated configs.inc in the bundle");
            continue;
        }
        let generated: HashMap<Vec<i64>, Option<(ChannelSet, usize)>> = keys
            .iter()
            .map(|legs| {
                (
                    legs.clone(),
                    directories.iter().find_map(|d| d.channels(legs)),
                )
            })
            .collect();
        tabulate(
            name,
            "MadGraph's configs.inc",
            &file,
            &row,
            &generated,
            false,
            &mut failures,
        );
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Every banked MLM event passes the cuts this crate compiles from the run
/// card MadEvent ran, at the written lab-frame momenta where generation
/// applies them; and each active cut, tightened on its own (a minimum raised
/// by half, a maximum lowered by a fifth), rejects some of them. A cut this
/// crate reads wrongly or not at all fails the first or goes unnamed by the
/// second.
///
/// What this cannot see: a cut whose tightened value no banked event lies
/// beyond on the cut's own observable (the counts are printed per cut), and a
/// cut wrong only near its threshold by less than the written momenta's
/// eleven digits. The clustering veto is the record replay's, not this one's.
#[test]
fn every_banked_mlm_event_passes_the_compiled_cuts_and_each_cut_is_named() {
    let mut failures = Vec::new();
    for name in ROWS {
        let text = banked_text(name);
        let file = LheFile::parse(&text).expect("the banked file parses");
        let card_text = banner_card(&text);
        let row = Row::load(name, &card_text);
        let mass = |pdg: i32| {
            let id = row
                .model
                .particle_id(&row.name_of(i64::from(pdg).abs()))
                .expect("in the model");
            row.evaluated.mass(id)
        };
        let mut replay = CutReplay::new(row.card.clone(), mass);
        let rejected = replay
            .rejected(&file.events)
            .unwrap_or_else(|e| panic!("{name}: the card's cuts compile: {e}"));
        println!(
            "\n{name}: {} events, {} rejected by the card's own cuts",
            file.events.len(),
            rejected.len()
        );
        if !rejected.is_empty() {
            failures.push(format!(
                "{name}: the card's own cuts reject {} events (first: event {})",
                rejected.len(),
                rejected[0]
            ));
        }
        // The most legs of each class any one event carries.
        let mut present: Vec<char> = Vec::new();
        for event in &file.events {
            let mut classes: Vec<char> = event
                .particles
                .iter()
                .filter(|p| p.status == STATUS_OUTGOING)
                .filter_map(|p| leg_class(p.pdg, row.card.maxjetflavor))
                .collect();
            classes.sort_unstable();
            for c in ['a', 'b', 'j', 'l'] {
                let have = present.iter().filter(|&&x| x == c).count();
                let here = classes.iter().filter(|&&x| x == c).count();
                present.extend(std::iter::repeat_n(c, here.saturating_sub(have)));
            }
        }
        let tightened = tightened_cuts(&row.card, &present);
        assert!(!tightened.is_empty(), "{name}: no active cut to tighten");
        for (key, value) in tightened {
            let mutated = with_card_value(&card_text, key, value);
            let mut replay = CutReplay::parse(&mutated, mass)
                .unwrap_or_else(|e| panic!("{name}: {key} = {value}: {e}"));
            let n = replay
                .rejected(&file.events)
                .unwrap_or_else(|e| panic!("{name}: {key} = {value} compiles: {e}"))
                .len();
            println!("  {key:<8} -> {value:<10} rejects {n:>6}");
            if n == 0 {
                failures.push(format!(
                    "{name}: {key} tightened to {value} rejects no event"
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

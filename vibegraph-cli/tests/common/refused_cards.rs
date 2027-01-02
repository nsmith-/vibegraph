//! Reading a `validation/madgraph/<group>_sigma_reference.json` table: cards this
//! crate refuses or integrates to another number, beside controls that agree.
//!
//! Each row of a table is checked as one [`Today`]:
//!
//! * [`Today::Agrees`] gates: five seeds a side, the pull of the two seed means,
//!   this side's χ²/dof about its mean, each seed's own pull.
//! * [`Today::Refuses`] holds the card to the refusal it gets, by a phrase of it.
//!   MadEvent's cross section is printed and compared with nothing. Once the card
//!   integrates the check fails, naming the row, and the row becomes `Agrees`.
//! * [`Today::Deviates`] is a registered difference from MadEvent: the two seed
//!   means must be apart, by more than [`MEAN_PULL_LIMIT`].
//! * [`Today::NoCrossSection`] is the refusal of a card whose MadEvent number is
//!   no reference, so the row never becomes `Agrees`.
//!
//! A cross section sees an amplitude, a cut or a sampling limit only integrated:
//! two errors that compensate pass.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Output;

use serde::Deserialize;

use super::common::{self, PdfDataPath};
use super::seeds;

/// Integration seeds per row.
const SEEDS: [u64; 5] = [11, 22, 33, 44, 55];
/// The seed mean against MadEvent's, in combined standard errors.
const MEAN_PULL_LIMIT: f64 = 3.0;
/// Any one seed against MadEvent's mean.
const SEED_PULL_LIMIT: f64 = 4.0;
/// This side's seeds about their own mean. Four degrees of freedom put the 0.1%
/// and 99.9% points of χ²/dof at 0.02 and 4.6.
const SEED_CHI2_RANGE: (f64, f64) = (0.02, 4.6);

pub enum Today {
    /// Integrates to MadEvent's number, at this relative target.
    Agrees { target_rel: f64 },
    /// Integrates to another number, at this relative target.
    #[allow(dead_code)]
    Deviates { target_rel: f64 },
    /// Refused, with this phrase in the message.
    #[allow(dead_code)]
    Refuses(&'static str),
    /// Refused, and MadEvent's number is no cross section.
    #[allow(dead_code)]
    NoCrossSection(&'static str),
}

#[derive(Deserialize)]
pub struct Table {
    pub rows: BTreeMap<String, Row>,
}

#[derive(Deserialize)]
pub struct Row {
    /// The proc card's lines, after `import model sm` where they import no other.
    pub proc_lines: Vec<String>,
    /// The committed base card, and the `key=value;...` set on it.
    pub run_card: String,
    pub overrides: String,
    /// `block code value` entries set on the model's default parameter card.
    #[serde(default)]
    pub params: Vec<String>,
    /// Each parameter as MadGraph wrote it for its Fortran.
    #[allow(dead_code)]
    pub compiled: BTreeMap<String, String>,
    pub runs: Vec<Run>,
}

#[derive(Deserialize)]
pub struct Run {
    pub value: f64,
    pub err: f64,
    /// The cross section of each `P` directory.
    #[allow(dead_code)]
    pub lines: BTreeMap<String, Line>,
}

#[derive(Deserialize)]
pub struct Line {
    #[allow(dead_code)]
    pub value: f64,
}

impl Table {
    pub fn load(file: &str) -> Table {
        let path = common::validation_dir().join(file);
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
        serde_json::from_str(&text).unwrap_or_else(|e| panic!("{file}: {e}"))
    }

    /// Check the rows as `today` says, each entry with its second field
    /// (`key=value;...`) added to this side's card only. Together they name every
    /// row of the table, so a row cannot be banked and left unread.
    pub fn check(&self, today: &[(&str, &str, Today)]) {
        let named: BTreeSet<&str> = today.iter().map(|(name, _, _)| *name).collect();
        let banked: BTreeSet<&str> = self.rows.keys().map(String::as_str).collect();
        assert_eq!(named, banked, "rows read against rows banked");
        let tmp = tempfile::tempdir().unwrap();
        for (name, extra, state) in today {
            self.check_row(tmp.path(), name, extra, state);
        }
    }

    fn check_row(&self, dir: &Path, name: &str, extra: &str, today: &Today) {
        let row = &self.rows[name];
        let mg = self.madevent(name);
        match today {
            Today::Agrees { target_rel } | Today::Deviates { target_rel } => {
                let ours: Vec<(f64, f64)> = SEEDS
                    .iter()
                    .map(|&seed| {
                        integrated(name, &row.integrate(dir, name, extra, seed, *target_rel))
                    })
                    .collect();
                let read = seeds::combine(&ours);
                let pull = pull((read.mean, read.err), mg);
                eprintln!(
                    "[{name} {extra}] here {:.6e} ± {:.1e} pb, MadEvent {:.6e} ± {:.1e}, rel {:+.3e}, \
                     pull {pull:+.2}, χ²/dof {:.2}",
                    read.mean,
                    read.err,
                    mg.0,
                    mg.1,
                    read.mean / mg.0 - 1.0,
                    read.chi2_per_dof
                );
                let deviates = matches!(today, Today::Deviates { .. });
                assert_eq!(
                    pull.abs() > MEAN_PULL_LIMIT,
                    deviates,
                    "[{name} {extra}] pull {pull:.2}"
                );
                assert!(
                    (SEED_CHI2_RANGE.0..SEED_CHI2_RANGE.1).contains(&read.chi2_per_dof),
                    "[{name}] χ²/dof {:.2} of this side's seeds",
                    read.chi2_per_dof
                );
                for &seed in ours.iter().filter(|_| !deviates) {
                    let p = self::pull(seed, mg);
                    assert!(p.abs() < SEED_PULL_LIMIT, "[{name}] seed {seed:?}: {p:.2}");
                }
            }
            Today::Refuses(phrase) | Today::NoCrossSection(phrase) => {
                let output = row.integrate(dir, name, extra, SEEDS[0], 1e-2);
                assert!(
                    !output.status.success(),
                    "[{name}] integrates now, to {:?} pb against MadEvent's {mg:?}: \
                     a row that says Refuses becomes Agrees",
                    integrated(name, &output)
                );
                let stderr = common::stderr_of(&output);
                assert!(
                    stderr.contains(phrase),
                    "[{name}] refused without {phrase:?}:\n{stderr}"
                );
                eprintln!(
                    "[{name} {extra}] refused here ({phrase}); MadEvent {:.6e} ± {:.1e} pb",
                    mg.0, mg.1
                );
            }
        }
    }

    /// MadEvent's seeds of a row, combined.
    pub fn madevent(&self, name: &str) -> (f64, f64) {
        let runs: Vec<(f64, f64)> = self.rows[name]
            .runs
            .iter()
            .map(|r| (r.value, r.err))
            .collect();
        assert!(runs.len() >= 5, "[{name}] {} MadEvent seeds", runs.len());
        let read = seeds::combine(&runs);
        (read.mean, read.err)
    }
}

/// The difference of two measurements in units of its standard error.
pub fn pull(a: (f64, f64), b: (f64, f64)) -> f64 {
    (a.0 - b.0) / a.1.hypot(b.1)
}

fn integrated(name: &str, output: &Output) -> (f64, f64) {
    assert!(
        output.status.success(),
        "vibegraph integrate {name} failed:\n{}",
        common::stderr_of(output)
    );
    let stdout = common::stdout_of(output);
    let result = common::result_line(&stdout);
    (result.value, result.error)
}

impl Row {
    fn integrate(&self, dir: &Path, name: &str, extra: &str, seed: u64, target_rel: f64) -> Output {
        let proc_card = dir.join(format!("{name}_proc_card.dat"));
        let imports = self
            .proc_lines
            .iter()
            .any(|l| l.starts_with("import model"));
        let model = if imports { "" } else { "import model sm\n" };
        let text = format!("{model}{}\n", self.proc_lines.join("\n"));
        std::fs::write(&proc_card, text).unwrap();
        let run_card = dir.join(format!("{name}_run_card.dat"));
        std::fs::write(&run_card, self.run_card_text(extra)).unwrap();
        let param_card = dir.join(format!("{name}_param_card.dat"));
        let entries = self.params.iter().map(|entry| {
            let (block, value) = entry.split_once(' ').unwrap();
            format!("Block {block}\n  {value}\n")
        });
        std::fs::write(&param_card, entries.collect::<String>()).unwrap();
        let params: &[&std::ffi::OsStr] = if self.params.is_empty() {
            &[]
        } else {
            &["--param-card".as_ref(), param_card.as_ref()]
        };
        common::vibegraph(dir, dir)
            .pdf_data_path(pdf_dir())
            .args(["integrate", "--no-network", "--no-maxima-scan", "--force"])
            .arg(&proc_card)
            .arg("--run-card")
            .arg(&run_card)
            .args(params)
            .args(["--ufo-dir".as_ref(), ufo_dir().as_os_str()])
            .arg("--out")
            .arg(dir.join(format!("{name}_{seed}")))
            .args(["--seed", &seed.to_string()])
            .args(["--target-rel", &target_rel.to_string()])
            .output()
            .expect("spawn vibegraph")
    }

    /// The card MadEvent read: the base with the overrides applied. `use_syst` is
    /// turned off at fixed beams, where this crate refuses it for want of a
    /// density to vary and MadEvent's cross section does not read it.
    fn run_card_text(&self, extra: &str) -> String {
        let base = std::fs::read_to_string(common::validation_dir().join(&self.run_card)).unwrap();
        let mut lines: Vec<String> = base.lines().map(str::to_owned).collect();
        let key_of = |line: &str| {
            let body = line.split(['!', '#']).next().unwrap_or("");
            body.split_once('=')
                .map(|(value, key)| (value.trim().to_owned(), key.trim().to_lowercase()))
        };
        let fixed = lines
            .iter()
            .filter_map(|l| key_of(l))
            .any(|(value, key)| key == "lpp1" && value == "0");
        let mut pairs: Vec<(&str, &str)> = self
            .overrides
            .split(';')
            .chain(extra.split(';').filter(|kv| !kv.is_empty()))
            .map(|kv| kv.split_once('=').unwrap())
            .collect();
        if fixed {
            pairs.push(("use_syst", "False"));
        }
        for (key, value) in pairs {
            let set = format!("  {value} = {key}");
            let mut at = lines
                .iter_mut()
                .filter(|l| key_of(l).is_some_and(|(_, k)| k == key.to_lowercase()));
            match (at.next(), at.next()) {
                (Some(line), None) => *line = set,
                (None, _) => lines.push(set),
                _ => panic!("{key} is set twice in {}", self.run_card),
            }
        }
        lines.join("\n") + "\n"
    }
}

/// MadGraph's own models, for a row that imports one.
fn ufo_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../research/refs/mg5amcnlo/models")
}

/// The fetched PDF sets. A fixed-energy row reads none.
fn pdf_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../validation/pdf")
}

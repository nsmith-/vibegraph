//! What the CLI integration tests share: the binary with no route to data a test
//! did not set up (or, for tests that read the ambient configuration, the bare
//! binary), its stderr and stdout, the ldjson stream, signals, the fixed-energy
//! run cards, copies of a UFO model and the MadGraph validation inputs.
//!
//! Each test binary compiles this module whole and calls part of it, so every
//! helper that some binary leaves unused carries its own `allow(dead_code)`; an
//! item added without one is reported by the first binary that does not call it.

use std::ffi::OsStr;
use std::fmt::{Display, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output};

use serde_json::Value;
use vibegraph::cache::pinned::DEFAULT_PDF_SET;

/// The binary in `cwd`, with `VIBEGRAPH_HOME` pointed at `home` so `cache_root()`
/// never touches the real `$HOME`, the CVMFS PDF tier switched off so that a host
/// that mounts it resolves what one without it does, and none of the
/// environment's overrides of the network policy, the PDF data path or the UFO
/// directory.
#[allow(dead_code)]
pub fn vibegraph(cwd: &Path, home: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_vibegraph"));
    cmd.current_dir(cwd)
        .env("VIBEGRAPH_HOME", home)
        .env("VIBEGRAPH_CVMFS_SETS", "")
        .env_remove("VIBEGRAPH_NO_NETWORK")
        .env_remove("LHAPDF_DATA_PATH")
        .env_remove("LHAPATH")
        .env_remove("VIBEGRAPH_PDF_DIR")
        .env_remove("VIBEGRAPH_UFO_DIR");
    cmd
}

/// The binary in the test process's own working directory and environment,
/// untouched. For tests that read the ambient configuration on purpose and name
/// their data explicitly (`--pdf-dir`, `$LHAPDF_DATA_PATH`); a test with no
/// such need uses [`vibegraph`].
#[allow(dead_code)]
pub fn vibegraph_ambient() -> Command {
    Command::new(env!("CARGO_BIN_EXE_vibegraph"))
}

/// [`vibegraph`] with `ALL_PROXY` pointed at `127.0.0.1:1`, where nothing
/// listens, and `NO_PROXY`/`no_proxy` removed. For tests that run under the
/// default network policy and must still never download: a fetch that a refusal
/// failed to stop fails in milliseconds instead of reaching the network.
#[allow(dead_code)]
pub fn vibegraph_behind_dead_proxy(cwd: &Path, home: &Path) -> Command {
    let mut cmd = vibegraph(cwd, home);
    cmd.env("ALL_PROXY", "http://127.0.0.1:1")
        .env_remove("NO_PROXY")
        .env_remove("no_proxy");
    cmd
}

/// Pointing a command's PDF lookup at one directory, the way a user's LHAPDF
/// installation does: `$LHAPDF_DATA_PATH` set to it, and the other variables
/// that could resolve a set (`$LHAPATH`, the retired `$VIBEGRAPH_PDF_DIR`)
/// removed.
#[allow(dead_code)]
pub trait PdfDataPath {
    fn pdf_data_path(&mut self, dir: impl AsRef<OsStr>) -> &mut Self;
}

impl PdfDataPath for Command {
    fn pdf_data_path(&mut self, dir: impl AsRef<OsStr>) -> &mut Self {
        self.env("LHAPDF_DATA_PATH", dir)
            .env_remove("LHAPATH")
            .env_remove("VIBEGRAPH_PDF_DIR")
    }
}

#[allow(dead_code)]
pub fn stderr_of(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[allow(dead_code)]
pub fn stdout_of(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// Every line of an `--output-ldjson` stream, parsed. Panics on a line that is not
/// JSON, naming it.
#[allow(dead_code)]
pub fn ldjson_objects(stdout: &str) -> Vec<Value> {
    stdout
        .lines()
        .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("{e}: {l}")))
        .collect()
}

/// The object an `--output-ldjson` stream ends on, its `result` or `refusal`.
#[allow(dead_code)]
pub fn last_ldjson_object(output: &Output) -> Value {
    ldjson_objects(&stdout_of(output))
        .pop()
        .expect("an object on stdout")
}

/// A child process that is killed when the test lets go of it, so that a test
/// that fails leaves no long run behind.
#[allow(dead_code)]
pub struct Running(Child);

#[allow(dead_code)]
impl Running {
    pub fn spawn(command: &mut Command) -> Running {
        Running(command.spawn().expect("spawn vibegraph"))
    }
}

impl std::ops::Deref for Running {
    type Target = Child;
    fn deref(&self) -> &Child {
        &self.0
    }
}

impl std::ops::DerefMut for Running {
    fn deref_mut(&mut self) -> &mut Child {
        &mut self.0
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// How long a test waits for a run to get somewhere before it calls it stuck:
/// far past what a loaded machine needs.
#[allow(dead_code)]
pub const STUCK: std::time::Duration = std::time::Duration::from_secs(300);

/// Sends `child` the signal of this name (`TERM`, `INT`).
#[allow(dead_code)]
pub fn send_signal(child: &Child, name: &str) {
    let status = Command::new("kill")
        .arg(format!("-{name}"))
        .arg(child.id().to_string())
        .status()
        .expect("kill");
    assert!(status.success());
}

/// A copy of the UFO model directory `model`, under its own name in `into`, for a
/// test that adds to it or edits it. Its files only: a compiled-Python directory
/// beside them stays behind.
#[allow(dead_code)]
pub fn copy_ufo_model(model: &Path, into: &Path) -> PathBuf {
    let copy = into.join(model.file_name().expect("a model directory"));
    std::fs::create_dir_all(&copy).unwrap();
    for entry in std::fs::read_dir(model).unwrap() {
        let path = entry.unwrap().path();
        if path.is_file() {
            std::fs::copy(&path, copy.join(path.file_name().unwrap())).unwrap();
        }
    }
    copy
}

/// The run-card lines for fixed-energy (`lpp = 0`) beams of the given energies;
/// every other parameter keeps MadGraph's default.
#[allow(dead_code)]
pub fn fixed_beams(ebeam1: impl Display, ebeam2: impl Display) -> String {
    format!("  0 = lpp1\n  0 = lpp2\n  {ebeam1} = ebeam1\n  {ebeam2} = ebeam2\n")
}

/// `card` with each `(key, value)` of `pairs` set as the generator scripts of the
/// banked references set it: on the line that carries the key, or on a new one at
/// the end. Panics on a key the card sets twice.
#[allow(dead_code)]
pub fn with_overrides<'a>(
    card: &str,
    pairs: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> String {
    let sets = |line: &str, key: &str| {
        line.split(['!', '#'])
            .next()
            .and_then(|body| body.split_once('='))
            .is_some_and(|(_, k)| k.trim().eq_ignore_ascii_case(key))
    };
    let mut lines: Vec<String> = card.lines().map(str::to_owned).collect();
    for (key, value) in pairs {
        let set = format!("  {value} = {key}");
        let mut at = lines.iter_mut().filter(|l| sets(l, key));
        match (at.next(), at.next()) {
            (Some(line), None) => *line = set,
            (None, _) => lines.push(set),
            _ => panic!("the card sets {key} twice"),
        }
    }
    lines.join("\n") + "\n"
}

/// The pairs of a reference row's `key=value;...`.
#[allow(dead_code)]
pub fn override_pairs(overrides: &str) -> impl Iterator<Item = (&str, &str)> {
    overrides
        .split(';')
        .filter(|kv| !kv.is_empty())
        .map(|kv| kv.split_once('=').expect("key=value"))
}

/// The directory holding MadGraph's cards and references for the Drell-Yan runs.
#[allow(dead_code)]
pub fn validation_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../validation/madgraph")
}

/// `integrate` on the Drell-Yan cards from `cwd`, with the cache root at
/// `cache_root`, downloads refused (`VIBEGRAPH_NO_NETWORK=1`) and every other
/// PDF resolution route removed.
#[allow(dead_code)]
pub fn integrate_from_bare_cwd(
    cwd: &Path,
    cache_root: &Path,
    out: &Path,
    extra: &[&str],
) -> Output {
    vibegraph(cwd, cache_root)
        .env("VIBEGRAPH_NO_NETWORK", "1")
        .arg("integrate")
        .arg(validation_dir().join("dy13_proc_card.dat"))
        .arg("--run-card")
        .arg(validation_dir().join("dy13_default_run_card.dat"))
        .arg("--out")
        .arg(out)
        .args(["--neval", "2000", "--niter", "2"])
        .args(extra)
        .output()
        .expect("spawn vibegraph")
}

/// A measurement as `integrate` prints it, `σ = <v> ± <e> <prefix>b` or
/// `Γ = <v> ± <e> <prefix>eV`, read back.
#[allow(dead_code)]
#[derive(Debug)]
pub struct ResultLine<'a> {
    /// The whole line the measurement was read from.
    pub line: &'a str,
    /// `σ` or `Γ`.
    pub symbol: &'a str,
    /// The two numbers as printed, in the printed unit.
    pub value_text: &'a str,
    pub error_text: &'a str,
    /// The printed unit, prefix included (`ab`, `eV`).
    pub unit: &'a str,
    /// The value and its error in the unit the artifact records: pb for a cross
    /// section, GeV for a width.
    pub value: f64,
    pub error: f64,
}

/// The first result line of `stdout`. Panics, naming the line, on any other
/// shape or on a unit that is not an SI-prefixed barn (σ) or electronvolt (Γ).
#[allow(dead_code)]
pub fn result_line(stdout: &str) -> ResultLine<'_> {
    let line = stdout
        .lines()
        .find(|l| l.starts_with("σ = ") || l.starts_with("Γ = "))
        .unwrap_or_else(|| panic!("no result line in:\n{stdout}"));
    measurement(line, line)
}

/// The cross section a mixed-multiplicity run's summary gives the part with
/// `n_out` outgoing legs, `N outgoing legs (…): σ = <v> ± <e> <prefix>b over M
/// channels`, read back as [`result_line`] reads the total.
#[allow(dead_code)]
pub fn part_line(stderr: &str, n_out: usize) -> ResultLine<'_> {
    let line = stderr
        .lines()
        .find(|l| l.contains(&format!(" {n_out} outgoing legs (@")))
        .unwrap_or_else(|| panic!("no {n_out}-leg part line in:\n{stderr}"));
    let start = line
        .find("σ = ")
        .unwrap_or_else(|| panic!("{line:?} has no σ"));
    let end = line
        .rfind(" over ")
        .unwrap_or_else(|| panic!("{line:?} has no channel count"));
    measurement(line, &line[start..end])
}

/// `text`, `<symbol> = <value> ± <error> <unit>`, read off `line`.
fn measurement<'a>(line: &'a str, text: &'a str) -> ResultLine<'a> {
    let fields: Vec<&str> = text.split_whitespace().collect();
    let [symbol, "=", value_text, "±", error_text, unit] = fields[..] else {
        panic!("{line:?} is not `<symbol> = <value> ± <error> <unit>`");
    };
    // The exponent of the unit artifacts record (pb = 1e-12 b, GeV = 1e9 eV).
    let (base, recorded_exp) = match symbol {
        "σ" => ("b", -12),
        _ => ("eV", 9),
    };
    let prefix = unit
        .strip_suffix(base)
        .unwrap_or_else(|| panic!("{line:?}: {symbol} is not in a unit of {base}"));
    let prefix_exp = match prefix {
        "z" => -21,
        "a" => -18,
        "f" => -15,
        "p" => -12,
        "n" => -9,
        "\u{b5}" => -6,
        "m" => -3,
        "" => 0,
        "k" => 3,
        "M" => 6,
        "G" => 9,
        "T" => 12,
        other => panic!("{line:?}: unknown SI prefix {other:?}"),
    };
    // One multiplication or division by an exact power of ten.
    let shift = prefix_exp - recorded_exp;
    let in_recorded = |text: &str| -> f64 {
        let x: f64 = text
            .parse()
            .unwrap_or_else(|_| panic!("{line:?}: {text:?} is not a number"));
        if shift >= 0 {
            x * 10f64.powi(shift)
        } else {
            x / 10f64.powi(-shift)
        }
    };
    ResultLine {
        line,
        symbol,
        value_text,
        error_text,
        unit,
        value: in_recorded(value_text),
        error: in_recorded(error_text),
    }
}

/// A one-member LHAPDF set under [`DEFAULT_PDF_SET`]'s name in `base`: every
/// parton's `x f(x, Q)` a positive power law in `x` and `1 - x`, the same at
/// every `Q`, and `αs` falling through its tabulated points.
#[allow(dead_code)]
pub fn synthetic_pdf_set(base: &Path) {
    let dir = base.join(DEFAULT_PDF_SET);
    std::fs::create_dir_all(&dir).unwrap();
    let flavors = [-5, -4, -3, -2, -1, 1, 2, 3, 4, 5, 21];
    let flavor_list = flavors.map(|f| f.to_string()).join(", ");
    let info = format!(
        "SetDesc: \"synthetic stand-in grid for a hermetic test\"\n\
         SetIndex: 247000\n\
         Format: lhagrid1\n\
         DataVersion: 1\n\
         NumMembers: 1\n\
         Particle: 2212\n\
         Flavors: [{flavor_list}]\n\
         OrderQCD: 0\n\
         FlavorScheme: variable\n\
         NumFlavors: 5\n\
         ErrorType: replicas\n\
         XMin: 1e-07\n\
         XMax: 1\n\
         QMin: 1\n\
         QMax: 100000\n\
         MZ: 91.1876\n\
         MUp: 0\n\
         MDown: 0\n\
         MStrange: 0\n\
         MCharm: 1.275\n\
         MBottom: 4.18\n\
         MTop: 173.07\n\
         AlphaS_MZ: 0.118\n\
         AlphaS_OrderQCD: 0\n\
         AlphaS_Type: ipol\n\
         AlphaS_Qs: [1.0, 3.0, 10.0, 30.0, 91.1876, 300.0, 1000.0, 3000.0, 10000.0, 100000.0]\n\
         AlphaS_Vals: [0.45, 0.25, 0.18, 0.145, 0.118, 0.101, 0.089, 0.080, 0.073, 0.062]\n"
    );
    std::fs::write(dir.join(format!("{DEFAULT_PDF_SET}.info")), info).unwrap();

    let x: Vec<f64> = (0..=28)
        .map(|k| {
            if k == 28 {
                1.0
            } else {
                10f64.powf(-7.0 + 7.0 * f64::from(k) / 28.0) * 0.999
            }
        })
        .collect();
    let q = [1.0, 10.0, 100.0, 1000.0, 10000.0, 100000.0];
    let xf = |flavor: i32, x: f64| -> f64 {
        let sea = 0.2 * x.powf(-0.1) * (1.0 - x).powi(7);
        match flavor {
            21 => 1.5 * x.powf(-0.1) * (1.0 - x).powi(5),
            2 => sea + 2.0 * x.sqrt() * (1.0 - x).powi(3),
            1 => sea + x.sqrt() * (1.0 - x).powi(4),
            f if f.abs() >= 4 => 0.3 * sea,
            _ => sea,
        }
    };
    let mut dat = String::from("PdfType: central\nFormat: lhagrid1\n---\n");
    let row = |values: &[f64]| {
        values
            .iter()
            .map(|v| format!("{v:.8e}"))
            .collect::<Vec<_>>()
            .join(" ")
    };
    writeln!(dat, "{}", row(&x)).unwrap();
    writeln!(dat, "{}", row(&q)).unwrap();
    writeln!(dat, "{}", flavors.map(|f| f.to_string()).join(" ")).unwrap();
    for &xi in &x {
        for _ in &q {
            let values: Vec<f64> = flavors.iter().map(|&f| xf(f, xi)).collect();
            writeln!(dat, "{}", row(&values)).unwrap();
        }
    }
    dat.push_str("---\n");
    std::fs::write(dir.join(format!("{DEFAULT_PDF_SET}_0000.dat")), dat).unwrap();
}

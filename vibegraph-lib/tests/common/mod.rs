#![allow(dead_code)]

pub mod banked_lhe;
pub mod leshouche;
pub mod manifest;
pub mod mg_graphs;
pub mod pdfset;
pub mod report;
pub mod seed_record;
pub mod seeds;

// Here rather than beside either item: `report.rs` and `seeds.rs` are each
// included by path into test targets that do not carry the other.
impl seeds::SeedValue for report::SeedResult {
    fn value_and_err(&self) -> (f64, f64) {
        (self.sigma_pb, self.sigma_err_pb)
    }
}

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

use vibegraph::diagrams::{generate_from_proc_card, parse_proc_card, DiagramSet, ParsingOptions};
use vibegraph::helas::LorentzVector;

/// The banked runs whose model declares no strong coupling, and the `αs(M_Z)`
/// MadGraph ran them with.
///
/// A UFO with no `aS` among its external parameters leaves `SMINPUTS` out of the
/// generated parameter card altogether, so the cards do not say what MadGraph's
/// own `αs(M_Z)` was — the value below is the one `setrun.f` printed into every
/// one of these runs' logs, which is what makes them ordinary participants in the
/// `AQCDUP` oracle instead of runs a gate has to skip. Declaring it here rather
/// than reading it back out of the log is what keeps the log an independent
/// oracle: `validate_alphas::banked_run_logs_pin_the_alpha_s_source_rule` asserts
/// the printed line against this number.
pub const UNDECLARED_ALPHA_S_MZ: f64 = 1.3799843265950287;

/// The runs [`UNDECLARED_ALPHA_S_MZ`] applies to.
pub const UNDECLARED_ALPHA_S_RUNS: &[&str] = &[
    "ll_to_qqx_toy_dipole",
    "ll_to_qqx_toy_tensor",
    "ll_to_qqx_toy_yukawa",
    "p3r3_to_p3r3_toy_epsilon",
    "p3r3_to_p3r3_toy_sextet",
    "qqx_to_o8o8_toy_dcolor",
];

/// Banked proton runs carded on MadGraph's built-in `nn23lo1`, whose `αs`
/// gates are reported here and not compared until each row is re-carded onto
/// `pdlabel = lhapdf`, `lhaid = 247000` and rebanked.
///
/// This crate reads parton densities only from LHAPDF6 grids and refuses every
/// built-in `pdlabel` on proton beams, so no `αs` source exists for these cards;
/// the decision taken is to re-card and rebank the rows, not to keep MadGraph's
/// `nn23lo1` coupling alive for them. Each entry is a measurement
/// ([`awaiting_rebank`]): a rebanked card stops being refused and fails the
/// gate until its row is removed from this list.
pub const AWAITING_REBANK_RUNS: &[(&str, &str)] = &[];

/// Whether the banked run `name` is one [`AWAITING_REBANK_RUNS`] declares, and
/// if so prints why it is not compared. The declaration is asserted rather than
/// trusted: the run's card must still be refused for its `nn23lo1` label.
pub fn awaiting_rebank(name: &str, card: &vibegraph::runcard::RunCard) -> bool {
    let Some((_, why)) = AWAITING_REBANK_RUNS.iter().find(|(row, _)| *row == name) else {
        return false;
    };
    match card.pdf_choice() {
        Err(refused) if refused.label == "nn23lo1" => {}
        other => panic!(
            "{name}: declared awaiting a rebank, but its run card resolves to {other:?}; \
             remove it from AWAITING_REBANK_RUNS so its alpha_s is compared again"
        ),
    }
    println!("{name}: not compared, {why}");
    true
}

/// The banked run cards this crate refuses, by the row whose `Cards/` holds them,
/// with what makes the refusal the right answer.
///
/// A refusal is a claim about the estimator, not a gap: the card asks for a
/// quantity that is not the one the rest of this crate computes, and accepting it
/// would mean silently computing something else. Every gate that sweeps the banked
/// cards reads this list, and `validate_scales::banked_run_cards_are_accepted`
/// checks it both ways — a listed card that starts parsing fails there.
pub const REFUSED_RUN_CARDS: &[(&str, &str)] = &[(
    "wpwm_to_wpwmz_cw",
    "`w+ w- > w+ w- z` puts a weak boson on both beams, which is MadGraph's \
     effective-vector-approximation branch (`banner.py`: `eva_in_b1 and eva_in_b2`). \
     That branch sets `nhel = 1` -- Monte Carlo over helicities in place of the \
     explicit sum -- along with `pdlabel = eva` and `fixed_fac_scale`, and the \
     script\'s `set lpp1 0` overrides the beams it also set but not those. A sampled \
     helicity is a different estimator and a different per-event weight, so the card \
     is refused rather than read as an explicit sum",
)];
use vibegraph::ufo::parameters::{ParamNature, Parameter};
use vibegraph::ufo::slha::ParamCard;
use vibegraph::ufo::sm::{sm_model as interned_sm, SMRestrict};
use vibegraph::ufo::UFOModel;

pub fn ufo_models_dir() -> std::path::PathBuf {
    let manifest = env!("CARGO_MANIFEST_DIR");
    std::path::Path::new(manifest).join("../research/refs/mg5amcnlo/models")
}

pub fn ufo_path(model: &str) -> std::path::PathBuf {
    ufo_models_dir().join(model)
}

pub fn sm_model() -> Arc<UFOModel> {
    interned_sm(SMRestrict::Default)
}

/// SM loaded with the `lepton_masses` restriction (`import model sm-lepton_masses`),
/// which keeps Me/MM/MTA non-zero — unlike `restrict_default`, which locks them to
/// zero. Use this when a test needs settable, physical lepton masses.
pub fn sm_lepton_masses_model() -> Arc<UFOModel> {
    interned_sm(SMRestrict::LeptonMasses)
}

pub fn generate(process: &str) -> Vec<DiagramSet> {
    generate_with(process, sm_model().as_ref())
}

pub fn generate_with(process: &str, model: &UFOModel) -> Vec<DiagramSet> {
    let opts = ParsingOptions::default();
    let card = parse_proc_card(&format!("generate {process}"), &opts).unwrap();
    generate_from_proc_card(&card, model).unwrap()
}

/// The accepted-point floor as a run realised it, one line.
///
/// The floor promises coverage in accepted points and is paid for in drawn ones,
/// so both are printed: the per-channel acceptance the correction read, the spend
/// it bought at, the spend an uncapped correction would have asked for, and the
/// coverage and zero-variance-iteration counts that say whether the promise was
/// kept.
pub fn floor_coverage_line(spend: &vibegraph::budget::ConvergenceReport) -> String {
    use vibegraph::budget::{MAX_FLOOR_ACCEPTANCE_SCALE, MIN_CHANNEL_NEVAL};

    let n = spend.channel_points.len();
    let acceptance: Vec<f64> = spend
        .channel_accepted
        .iter()
        .zip(&spend.channel_points)
        .map(|(&a, &p)| if p > 0 { a as f64 / p as f64 } else { 0.0 })
        .collect();
    let mut sorted = acceptance.clone();
    sorted.sort_by(f64::total_cmp);
    let q = |p: f64| sorted[(((sorted.len() - 1) as f64) * p).round() as usize];
    let dead = acceptance.iter().filter(|&&a| a == 0.0).count();
    // What the correction would have asked for with no cap on it: the number the
    // cap exists to keep an iteration away from. Channels that accepted nothing
    // have no finite ask at all, so they are counted separately rather than
    // folded in as an infinity.
    let uncapped: f64 = acceptance
        .iter()
        .filter(|&&a| a > 0.0)
        .map(|&a| (MIN_CHANNEL_NEVAL as f64 / a).ceil())
        .sum();
    format!(
        "{n} channels | acceptance min {:.4} p10 {:.4} p50 {:.4} p90 {:.4} max {:.4} \
         | zero-acceptance {dead} | capped (<1/{MAX_FLOOR_ACCEPTANCE_SCALE}) {} \
         | floor spend {MIN_CHANNEL_NEVAL}×n {} → realised {}/iter (uncapped floors would ask {:.3e}) \
         | min accepted/channel/iter {} | zero-variance kept iters {} \
         | points {} | achieved_rel {:.5} scaled_rel {:.5} | floor-bound channels {}",
        q(0.0),
        q(0.10),
        q(0.50),
        q(0.90),
        q(1.0),
        spend.floor_capped_channels,
        n * MIN_CHANNEL_NEVAL,
        spend.points_per_iteration,
        uncapped,
        spend.min_channel_accepted,
        spend.zero_variance_iterations,
        spend.points,
        spend.achieved_rel,
        spend.scaled_rel,
        spend.floor_bound_channels,
    )
}

/// The model a manifest row's gate evaluates in: the interned Standard Model
/// where the row names none or names it (`model = "sm"`) under a restriction,
/// and the vendored UFO directory under its restrict card otherwise.
///
/// The `Err` is the message an informational cell carries: a row whose model
/// this crate cannot read is reported with the refusal as its measurement rather
/// than hidden, so the failure is returned, never unwrapped. A gated row's caller
/// fails on it.
pub fn model_for_row(key: &str) -> Result<Arc<UFOModel>, String> {
    // Reading a UFO directory is not cheap and a sweep asks for the same row's
    // model once per subprocess, so the outcome -- the failure as much as the
    // model -- is kept.
    static CACHE: OnceLock<Mutex<ModelCache>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(BTreeMap::new()));
    if let Some(hit) = cache.lock().unwrap().get(key) {
        return hit.clone();
    }
    let loaded = load_model_for_row(key);
    cache
        .lock()
        .unwrap()
        .insert(key.to_string(), loaded.clone());
    loaded
}

/// What [`model_for_row`] remembers: the load's outcome per row key.
type ModelCache = BTreeMap<String, Result<Arc<UFOModel>, String>>;

fn load_model_for_row(key: &str) -> Result<Arc<UFOModel>, String> {
    match manifest::row_models().get(key) {
        Some(row) => load_row_model(row),
        None => Ok(sm_model()),
    }
}

/// The model a row that names one evaluates in: the interned Standard Model
/// under the named restriction, or the UFO directory under its restrict card.
pub fn load_row_model(row: &manifest::RowModel) -> Result<Arc<UFOModel>, String> {
    if row.is_interned_sm() {
        return SMRestrict::from_suffix(row.restrict.as_deref())
            .map(interned_sm)
            .ok_or_else(|| {
                format!(
                    "the interned SM has no restriction `{}` (it has: {})",
                    row.restrict.as_deref().unwrap_or(""),
                    SMRestrict::ALL.map(SMRestrict::suffix).join(", ")
                )
            });
    }
    let dir = row.dir_path();
    let card = row.restrict_card();
    if let Some(card) = card.as_ref() {
        if !card.exists() {
            return Err(format!(
                "no restrict card at {} for `{}`",
                card.display(),
                row.restrict.as_deref().unwrap_or("")
            ));
        }
    }
    UFOModel::load(&dir, card.as_deref()).map_err(|e| {
        format!(
            "cannot load {}{}: {e}",
            row.dir,
            row.restrict
                .as_ref()
                .map(|r| format!("-{r}"))
                .unwrap_or_default()
        )
    })
}

/// The `import model` line of a row's `.mg5` script, as `<dir>-<restrict>`.
///
/// The manifest is what the Rust side reads and the script is what MadGraph
/// read; a gate compares the two so a row cannot silently be generated under one
/// card and checked under another.
pub fn script_model_import(script: &str) -> Option<String> {
    script.lines().find_map(|line| {
        line.split('#')
            .next()
            .unwrap_or("")
            .trim()
            .strip_prefix("import model ")
            .map(|rest| rest.trim().to_string())
    })
}

/// The coupling-order constraints of a MadGraph process string, as written.
///
/// The tokens carrying a comparison — `QCD=0`, `NP<=1`, `QED<=2` — separated from
/// the particle content, so two statements of the same process can be compared on
/// the bounds alone. They are what decides which diagrams exist at all in a model
/// whose orders are not the Standard Model's: SMEFTsim gives `NP` hierarchy 99,
/// so MadGraph's default WEIGHTED search drops every diagram carrying a Wilson
/// coefficient and `b b~ > h` is a different process from `b b~ > h NP<=1`.
pub fn order_constraints(process: &str) -> BTreeSet<String> {
    process
        .split_whitespace()
        .filter(|token| token.contains('='))
        .map(|token| token.to_string())
        .collect()
}

/// The `generate` line of a row's `.mg5` script, without the keyword.
pub fn script_process(script: &str) -> Option<String> {
    script.lines().find_map(|line| {
        line.split('#')
            .next()
            .unwrap_or("")
            .trim()
            .strip_prefix("generate ")
            .map(|rest| rest.trim().to_string())
    })
}

/// The `.mg5` script that generated a row's MadGraph reference.
pub fn script_for_row(key: &str) -> Result<String, String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../validation/madgraph/scripts")
        .join(format!("{key}.mg5"));
    std::fs::read_to_string(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))
}

/// The manifest row a generated subprocess file belongs to.
///
/// MadGraph writes each run into `validation/madgraph/output/<key>/`, and
/// `<key>` is what the manifest keys the row by, so a sweep that walks
/// `SubProcesses/P*/…` recovers the row from the path it is already holding.
pub fn row_key_of(path: &Path) -> String {
    path.ancestors()
        .nth(3)
        .and_then(|p| p.file_name())
        .and_then(|n| n.to_str())
        .unwrap_or("?")
        .to_string()
}

/// Whether a row's amplitude-level gates assert or only report.
///
/// The colour basis is a factor of the amplitude, not a category of its own, so
/// the colour oracles take their enforcement from the row's `amplitudes` cell:
/// a row that cell declares `info` is measured and printed, and one that
/// declares `gate` -- or declares no mode at all, which is every row that was
/// enforced before any cell was informational -- is asserted.
pub fn amplitudes_enforced(key: &str) -> bool {
    static INFO: OnceLock<BTreeSet<String>> = OnceLock::new();
    let info = INFO.get_or_init(|| {
        manifest::category_modes("amplitudes")
            .into_iter()
            .filter(|(_, mode)| mode == "info")
            .map(|(key, _)| key)
            .collect()
    });
    !info.contains(key)
}

/// Run a comparison whose failure is only being reported, turning a panic into
/// its message.
///
/// A row registered informational is measured against code that does not claim
/// to handle it yet, and "does not handle it" arrives as an `Err` from a loader
/// or as a panic from deeper in — the colour algebra refusing to reduce a
/// structure it has no rule for, say — with equal legitimacy. Both are the
/// measurement. Only the non-enforced path goes through here: a panic on a row
/// that is asserted stays a panic.
pub fn catching_panics<T>(f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|payload| {
        let message = payload
            .downcast_ref::<&str>()
            .map(|s| (*s).to_string())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "panic payload of an unprintable type".to_string());
        Err(format!("panicked: {message}"))
    })
}

/// An upper bound on how far the Standard Model's tree-level `σ(e⁺e⁻ → μ⁺μ⁻)`
/// sits from the QED `4πα²/3s` at `s`, relative to the latter, from the model's
/// own `MZ`, `WZ` and `sw2`.
///
/// With massless leptons the total cross section is
/// `σ_QED [1 ± 2 v² Re χ + (v² + a²)² |χ|²]`, where `v = −½ + 2 sin²θ_W`,
/// `a = −½` and `χ = s / (4 sin²θ_W cos²θ_W (s − M_Z² + i M_Z Γ_Z))`. The bound is
/// the sum of the two terms' magnitudes, so it holds whichever relative sign the
/// interference carries; at `√s = 10 GeV` it is about `1.2e-4`.
pub fn ee_to_mumu_z_bound(evaluated: &vibegraph::ufo::EvaluatedModel, s: f64) -> f64 {
    let param = |name: &str| {
        evaluated
            .param_values
            .get(name)
            .unwrap_or_else(|| panic!("the model has no parameter {name}"))
            .re
    };
    let (mz, wz, sw2) = (param("MZ"), param("WZ"), param("sw2"));
    let kappa = 1.0 / (4.0 * sw2 * (1.0 - sw2));
    let den = (s - mz * mz).powi(2) + (mz * wz).powi(2);
    let chi_re = kappa * s * (s - mz * mz) / den;
    let chi_abs2 = kappa * kappa * s * s / den;
    let v = -0.5 + 2.0 * sw2;
    let a = -0.5f64;
    2.0 * v * v * chi_re.abs() + (v * v + a * a).powi(2) * chi_abs2
}

/// Fail when an integrand's per-point configuration draw fell back to the
/// sampling channel on any point.
///
/// The draw falls back when the squared amplitudes it draws from give it no
/// probability to normalise — a NaN or an all-zero `AMP2` — and it says so only
/// through the integrand's counter. A builder that runs points through the
/// production integrand and never reads the counter leaves that path silent.
/// `what` names the run in the message.
pub fn assert_no_scale_draw_fallbacks(fallbacks: u64, what: &str) {
    assert_eq!(
        fallbacks, 0,
        "[{what}] the scale-configuration draw fell back to the sampling channel on \
         {fallbacks} points: their squared amplitudes summed to something the draw could \
         not normalise"
    );
}

/// The SLHA block and code an external parameter reads from its param card.
pub fn lha_slot(p: &Parameter) -> (&str, &[i32]) {
    let ParamNature::External {
        lha_block,
        lha_code,
        ..
    } = &p.nature
    else {
        unreachable!("externals are external")
    };
    (lha_block, lha_code)
}

/// The param card a banked table (amplitude or coupling) carries, as MadGraph
/// wrote it for the run. The table must bank one: a missing or empty card would
/// parse to the model's defaults, which is the substitution a banked card rules out.
pub fn banked_param_card(table: &serde_json::Value) -> ParamCard {
    let key = table["key"].as_str().unwrap_or("?");
    let lines = table["param_card"]
        .as_array()
        .unwrap_or_else(|| panic!("[{key}] the table banks no param card"));
    assert!(!lines.is_empty(), "[{key}] the banked param card is empty");
    lines
        .iter()
        .map(|l| l.as_str().expect("param card line"))
        .collect::<Vec<_>>()
        .join("\n")
        .parse()
        .unwrap_or_else(|e| panic!("[{key}] banked param card: {e:?}"))
}

/// The authored model with the hierarchies QED=2, NP=1 and five vertices, used
/// by the automatic WEIGHTED search tests.
pub fn toy_weighted_model() -> Arc<UFOModel> {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../validation/ufo/vibegraph_toy_weighted_UFO");
    UFOModel::load(&dir, None).expect("the toy WEIGHTED model loads")
}

/// `p` boosted by the velocity `beta`.
pub fn boost(p: &LorentzVector<f64>, beta: [f64; 3]) -> LorentzVector<f64> {
    let v = [p.px(), p.py(), p.pz()];
    let b2: f64 = beta.iter().map(|b| b * b).sum();
    let gamma = 1.0 / (1.0 - b2).sqrt();
    let bp: f64 = beta.iter().zip(v).map(|(b, x)| b * x).sum();
    let along = (gamma - 1.0) * bp / b2 + gamma * p.e();
    LorentzVector::new(
        gamma * (p.e() + bp),
        v[0] + along * beta[0],
        v[1] + along * beta[1],
        v[2] + along * beta[2],
    )
}

//! The collator end to end on small manifests and row files written to a scratch
//! directory: what each cell shows, which of several measurements it reports, and which
//! disagreements between the manifest and the measurements are problems.
//!
//! The expected texts are written out here. What this cannot see: whether the gates
//! write the fields these fixtures do (the writer is
//! `vibegraph-lib/tests/common/report.rs`), nor `main`'s own file output and exit code.

use std::collections::BTreeMap;

use serde_json::{json, Value};

use crate::manifest::{Category, Manifest, CATEGORIES};
use crate::{cells, check_standalone_tasks, number_notes, render, resolve};

/// A cell nothing measures and nothing is wrong with.
const GAP: &str = "tier = \"uncovered\"\nnote = \"a gap\"";
const GATE: &str = "tier = \"banked\"\nmode = \"gate\"";
const INFO: &str = "tier = \"banked\"\nmode = \"info\"\nnote = \"known\"";

/// One `[[process]]`, every category [`GAP`] except those in `cells`.
fn process(key: &str, class: &str, n_final: u32, cells: &[(Category, &str)]) -> String {
    let mut text = format!(
        "[[process]]\nkey = \"{key}\"\nprocess = \"a b > c d\"\nclass = \"{class}\"\n\
         n_final = {n_final}\nrationale = \"r\"\n"
    );
    for category in CATEGORIES {
        let cell = cells
            .iter()
            .find(|(c, _)| *c == category)
            .map_or(GAP, |(_, text)| text);
        text += &format!("[process.categories.{}]\n{cell}\n", category.as_str());
    }
    text
}

/// A manifest of one single-channel row `alpha` whose `category` cell is `cell`.
fn one(category: Category, cell: &str) -> String {
    process("alpha", "single-channel", 2, &[(category, cell)])
}

/// A passing gate's row file for `alpha`.
fn measurement(category: Category) -> Value {
    let mut row = json!({
        "schema": 1,
        "row": "alpha",
        "variant": null,
        "category": category.as_str(),
        "mode": "gate",
        "status": "pass",
        "process": "a b > c d",
    });
    let fields = match category {
        Category::Diagrams => json!({"ours": 7, "theirs": 7, "ours_all_subprocesses": 21}),
        Category::Amplitudes => json!({
            "n_graphs": 5, "n_flows": 2, "n_configs": 4,
            "points_grid": 10, "points_event": 20,
            "max_rel_grid": 1.5e-13, "max_rel_event": 2.5e-12,
            "per_diagram": 3.5e-12, "per_flow": 4.5e-12, "jamp2": 5.5e-12,
            "per_config": 6.5e-12, "amp2": 7.5e-12, "amp2_pruned": 8.5e-12,
        }),
        Category::Integrals => json!({
            "pull": 0.5, "chi2_dof": 1.25, "rel": 0.0125,
            "sigma_vg_pb": 2.0, "sigma_vg_err_pb": 0.25,
            "sigma_mg_pb": 3.0, "sigma_mg_err_pb": 0.5,
            "seeds": [1, 2, 3], "neval": 1000, "niter": 8,
        }),
        Category::Samples => json!({
            "min_ks_p": 0.25, "min_chi2_p": 0.5, "p_floor": 1e-6, "mg_events": 10000,
            "labelling": "pt-ordered", "worst_ks_observable": "pt1",
            "worst_chi2_column": "flow",
        }),
    };
    set(&mut row, fields);
    row
}

/// Overwrite `row`'s fields with those of the object `fields`.
fn set(row: &mut Value, fields: Value) {
    let row = row.as_object_mut().unwrap();
    for (k, v) in fields.as_object().unwrap() {
        row.insert(k.clone(), v.clone());
    }
}

/// [`measurement`] with `fields` overwritten.
fn with(category: Category, fields: Value) -> Value {
    let mut row = measurement(category);
    set(&mut row, fields);
    row
}

struct Cell {
    mark: &'static str,
    body: String,
    note: Option<String>,
    note_ref: Option<usize>,
    detail: Vec<String>,
    sources: Vec<String>,
}

struct Report {
    /// The row keys in table order.
    keys: Vec<String>,
    cells: BTreeMap<(String, Category), Cell>,
    problems: Vec<String>,
    markdown: String,
    json: Value,
}

impl Report {
    fn cell(&self, key: &str, category: Category) -> &Cell {
        &self.cells[&(key.to_string(), category)]
    }

    /// The mark and text of `alpha`'s cell.
    fn alpha(&self, category: Category) -> (&str, &str) {
        let cell = self.cell("alpha", category);
        (cell.mark, &cell.body)
    }

    /// Exactly one problem was reported, and it contains each of `needles`.
    #[track_caller]
    fn one_problem(&self, needles: &[&str]) {
        assert_eq!(self.problems.len(), 1, "{:?}", self.problems);
        for needle in needles {
            assert!(
                self.problems[0].contains(needle),
                "{needle:?} is not in {:?}",
                self.problems[0]
            );
        }
    }

    #[track_caller]
    fn clean(&self) {
        assert!(self.problems.is_empty(), "{:?}", self.problems);
    }
}

/// What `main` does with `manifest` and `files` (path under the report directory, and
/// contents), without the exit.
fn collate(manifest: &str, files: &[(&str, &Value)]) -> Report {
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let manifest_path = scratch.path().join("manifest.toml");
    let text = format!(
        "schema = 1\n[refdata]\nversion = 9\narchive = \"bundle.tar\"\nurl = \"u\"\n\
         sha256 = \"s\"\nsize_bytes = 1\npublished = true\n{manifest}"
    );
    std::fs::write(&manifest_path, text).unwrap();
    let report_dir = scratch.path().join("report");
    for (name, contents) in files {
        let path = report_dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, contents.to_string()).unwrap();
    }

    let manifest = Manifest::load(&manifest_path).expect("the fixture manifest");
    let (rows, mut problems) = cells::load_all(&report_dir);
    check_standalone_tasks(&manifest, &mut problems);
    let mut resolved = resolve(&manifest, &rows, &mut problems);
    number_notes(&mut resolved);
    let markdown = render::markdown(&manifest, &resolved, &report_dir, &problems);
    let json = render::json(&manifest, &resolved, &report_dir, &problems);
    let mut cells = BTreeMap::new();
    let mut keys = Vec::new();
    for row in resolved {
        keys.push(row.process.key.clone());
        for cell in row.cells {
            cells.insert(
                (row.process.key.clone(), cell.category),
                Cell {
                    mark: cell.mark,
                    body: cell.body,
                    note: cell.note,
                    note_ref: cell.note_ref,
                    detail: cell.detail,
                    sources: cell.sources,
                },
            );
        }
    }
    Report {
        keys,
        cells,
        problems,
        markdown,
        json: serde_json::from_str(&json).expect("report.json parses"),
    }
}

/// `alpha`'s one cell measured by one file.
fn measured(category: Category, cell: &str, row: &Value) -> Report {
    let name = format!("{}/alpha.json", category.as_str());
    collate(&one(category, cell), &[(&name, row)])
}

// ── What a cell shows ─────────────────────────────────────────────────────────

#[test]
fn each_category_shows_its_metric_and_detail() {
    for (category, fields, body, detail) in [
        (
            Category::Diagrams,
            json!({"ours": 7, "theirs": 8}),
            "7/8",
            "default: 7 diagrams counted MadGraph's way against 8, over 21 across every \
             concrete subprocess",
        ),
        (
            Category::Amplitudes,
            json!({}),
            "max rel 2.50e-12",
            "default: NGRAPHS 5, NCOLOR 2; |M|^2 max rel 1.50e-13 over 10 grid points and \
             2.50e-12 over 20 event points; per-diagram 3.50e-12, per-flow 4.50e-12, JAMP2 \
             5.50e-12; 4 configurations: amplitude 6.50e-12, AMP2 7.50e-12, helicity pruning \
             moves AMP2 by 8.50e-12",
        ),
        (
            Category::Integrals,
            json!({}),
            "pull +0.50, chi2/dof 1.25",
            "default: sigma 2.000000 +- 0.250000 pb against MadGraph 3.000000 +- 0.500000 pb, \
             rel +1.2500%, 3 seed(s) at 1000 x 8",
        ),
        (
            Category::Samples,
            json!({}),
            "KS p 0.250, chi2 p 0.500",
            "default: 10000 MadGraph events, pt-ordered labelling, p-floor 1.00e-6; worst \
             observable pt1 at KS p 0.250, worst column flow at chi2 p 0.500; incoming legs not \
             compared; scales not compared",
        ),
    ] {
        let report = measured(category, GATE, &with(category, fields));
        report.clean();
        assert_eq!(report.alpha(category), ("✅", body));
        assert_eq!(report.cell("alpha", category).detail, [detail]);
    }
}

/// The deviation shown is the larger of the two point sets', whichever holds it.
#[test]
fn an_amplitude_cell_shows_the_larger_deviation() {
    let row = with(
        Category::Amplitudes,
        json!({"max_rel_grid": 9e-11, "max_rel_event": 1e-15}),
    );
    let report = measured(Category::Amplitudes, GATE, &row);
    assert_eq!(report.alpha(Category::Amplitudes).1, "max rel 9.00e-11");
}

/// A comparison over no points is not a deviation of zero; one over either kind of
/// point alone is a comparison.
#[test]
fn an_amplitude_cell_over_no_points_is_no_comparison() {
    for (grid, event, body) in [
        (0, 0, "no comparison"),
        (1, 0, "max rel 0.00e0"),
        (0, 1, "max rel 0.00e0"),
    ] {
        let row = with(
            Category::Amplitudes,
            json!({
                "points_grid": grid, "points_event": event,
                "max_rel_grid": 0.0, "max_rel_event": 0.0,
                "mode": "info", "status": "info",
            }),
        );
        let report = measured(Category::Amplitudes, INFO, &row);
        report.clean();
        assert_eq!(report.alpha(Category::Amplitudes), ("⚠️", body));
    }
}

/// A χ² that is no longer a statistic and a p-value too small for decimals switch to
/// scientific notation; a p-value that underflowed says so.
#[test]
fn extreme_statistics_stay_readable() {
    for (chi2, text) in [(9999.0, "9999.00"), (1e4, "1.00e4"), (3e200, "3.00e200")] {
        let row = with(
            Category::Integrals,
            json!({"chi2_dof": chi2, "pull": -2.345}),
        );
        let report = measured(Category::Integrals, GATE, &row);
        let body = format!("pull -2.35, chi2/dof {text}");
        assert_eq!(report.alpha(Category::Integrals).1, body);
    }
    for (p, text) in [(1e-3, "0.001"), (9.9e-4, "9.9e-4"), (0.0, "<1e-300")] {
        let row = with(Category::Samples, json!({"min_ks_p": p}));
        let report = measured(Category::Samples, GATE, &row);
        let body = format!("KS p {text}, chi2 p 0.500");
        assert_eq!(report.alpha(Category::Samples).1, body);
    }
}

/// A beam or scale comparison that is measured and not enforced says so, and an
/// enforced one does not.
#[test]
fn a_sample_detail_says_which_record_fields_are_enforced() {
    let fields = |mode: &str| {
        json!({
            "worst_beam_field": "pz1", "beam_mode": mode, "max_beam_dev": 1e-9,
            "beam_tol": 1e-8, "min_beam_ks_p": 0.125,
            "worst_scale_field": "SCALUP", "scale_mode": mode, "max_scale_dev": 2e-9,
            "scale_tol": 2e-8, "min_scale_ks_p": 0.375,
        })
    };
    let detail = |fields: Value| {
        let report = measured(Category::Samples, GATE, &with(Category::Samples, fields));
        report.cell("alpha", Category::Samples).detail[0].clone()
    };
    let enforced = detail(fields("gate"));
    assert!(
        enforced.ends_with(
            "; incoming legs: worst pz1 deviates 1.00e-9 against the record's printed 1.00e-8, \
             min beam KS p 0.125; scales: worst SCALUP deviates 2.00e-9 against the record's \
             printed 2.00e-8, min scale KS p 0.375"
        ),
        "{enforced}"
    );
    let informational = detail(fields("info"));
    assert_eq!(informational.matches(", measured not enforced").count(), 2);

    let mut partly = fields("gate");
    set(
        &mut partly,
        json!({
            "unenforced_scale_fields": ["AQCDUP"], "max_unenforced_scale_dev": 0.5,
            "unenforced_scale_tol": 0.25, "unenforced_scale_reason": "injected aS",
        }),
    );
    let partly = detail(partly);
    assert!(
        partly.ends_with(
            "; AQCDUP measured and not enforced, deviating 5.00e-1 against the record's printed \
             2.50e-1 (injected aS)"
        ),
        "{partly}"
    );
}

/// A measurement of a process that specialises the row's names it; one of the row's own
/// process does not.
#[test]
fn a_detail_names_a_process_that_is_not_the_rows() {
    let row = with(
        Category::Diagrams,
        json!({"process": "a a > c d", "variant": "aa"}),
    );
    let report = measured(Category::Diagrams, GATE, &row);
    let detail = &report.cell("alpha", Category::Diagrams).detail[0];
    assert!(detail.starts_with("aa (`a a > c d`): 7 "), "{detail}");
}

// ── Which measurement a cell reports ──────────────────────────────────────────

/// Two measurements per category, the worse one second in file order, then first. The
/// cell reports the worse, lists both with the worse first, and its sources follow.
#[test]
fn a_cell_reports_the_worst_of_its_measurements() {
    for (category, better, worse, body) in [
        (
            // A surplus of 1 against a deficit of 2.
            Category::Diagrams,
            json!({"ours": 8}),
            json!({"ours": 5}),
            "5/7 (worst of 2: worse 5/7; better 8/7)",
        ),
        (
            Category::Amplitudes,
            json!({"max_rel_event": 1e-13}),
            json!({"max_rel_event": 1e-9}),
            "max rel 1.00e-9 (worst of 2: worse 1.00e-9; better 1.50e-13)",
        ),
        (
            // The larger modulus is the negative pull.
            Category::Integrals,
            json!({"pull": 1.5}),
            json!({"pull": -2.5}),
            "pull -2.50, chi2/dof 1.25 (worst of 2: worse pull -2.50; better pull +1.50)",
        ),
        (
            // The smallest p-value is the worse row's χ² one.
            Category::Samples,
            json!({"min_ks_p": 0.125, "min_chi2_p": 0.75}),
            json!({"min_ks_p": 0.5, "min_chi2_p": 0.0625}),
            "KS p 0.500, chi2 p 0.062 (worst of 2: worse KS p 0.500; better KS p 0.125)",
        ),
    ] {
        let mut better = with(category, better);
        set(&mut better, json!({"variant": "better"}));
        let mut worse = with(category, worse);
        set(&mut worse, json!({"variant": "worse"}));
        for names in [["alpha__a", "alpha__b"], ["alpha__b", "alpha__a"]] {
            let paths = names.map(|n| format!("{}/{n}.json", category.as_str()));
            let report = collate(
                &one(category, GATE),
                &[(&paths[0], &better), (&paths[1], &worse)],
            );
            report.clean();
            assert_eq!(report.alpha(category), ("✅", body));
            let sources = [format!("{}.json", names[1]), format!("{}.json", names[0])];
            let cell = report.cell("alpha", category);
            assert_eq!(cell.sources, sources);
            assert!(cell.detail[0].starts_with("worse: "), "{:?}", cell.detail);
        }
    }
}

/// A failed gate is the cell's measurement whatever its numbers: here every passing
/// measurement is further off than the failing one.
#[test]
fn a_failed_gate_outranks_a_passing_measurement_with_worse_numbers() {
    for (category, failing, passing) in [
        (Category::Diagrams, json!({}), json!({"ours": 90})),
        (
            Category::Amplitudes,
            json!({"max_rel_event": 0.0, "max_rel_grid": 0.0}),
            json!({"max_rel_event": 1.0}),
        ),
        (
            Category::Integrals,
            json!({"pull": 0.0}),
            json!({"pull": 1e3}),
        ),
        (
            Category::Samples,
            json!({"min_ks_p": 1.0, "min_chi2_p": 1.0}),
            json!({"min_ks_p": 0.0}),
        ),
    ] {
        let mut failing = with(category, failing);
        set(
            &mut failing,
            json!({"status": "fail", "variant": "failing", "note": "what broke"}),
        );
        let mut passing = with(category, passing);
        set(&mut passing, json!({"variant": "passing"}));
        for names in [["alpha__a", "alpha__b"], ["alpha__b", "alpha__a"]] {
            let paths = names.map(|n| format!("{}/{n}.json", category.as_str()));
            let report = collate(
                &one(category, GATE),
                &[(&paths[0], &failing), (&paths[1], &passing)],
            );
            report.one_problem(&[
                &format!("alpha / {}", category.as_str()),
                "the gate failed — what broke",
            ]);
            let (mark, body) = report.alpha(category);
            assert_eq!(mark, "❌");
            assert!(body.contains("(worst of 2: failing "), "{body}");
        }
    }
}

// ── Mode and status ───────────────────────────────────────────────────────────

/// Every combination of declared mode, written mode and status: the mark, and the
/// problems by what they name.
#[test]
fn a_cells_mode_and_status_must_agree_with_its_declaration() {
    let mode_differs = "the manifest declares mode";
    let status_differs = "reports status";
    let failed = "the gate failed";
    for (declared, written, status, mark, problems) in [
        ("gate", "gate", "pass", "✅", vec![]),
        ("gate", "gate", "info", "✅", vec![status_differs]),
        ("gate", "gate", "fail", "❌", vec![failed]),
        ("gate", "info", "pass", "✅", vec![mode_differs]),
        (
            "gate",
            "info",
            "info",
            "✅",
            vec![mode_differs, status_differs],
        ),
        ("gate", "info", "fail", "❌", vec![mode_differs, failed]),
        ("info", "info", "info", "⚠️", vec![]),
        ("info", "info", "pass", "⚠️", vec![status_differs]),
        ("info", "info", "fail", "❌", vec![failed]),
        ("info", "gate", "info", "⚠️", vec![mode_differs]),
        (
            "info",
            "gate",
            "pass",
            "⚠️",
            vec![mode_differs, status_differs],
        ),
        ("info", "gate", "fail", "❌", vec![mode_differs, failed]),
    ] {
        let case = format!("declared {declared}, written {written}, status {status}");
        let row = with(
            Category::Diagrams,
            json!({"mode": written, "status": status}),
        );
        let cell = format!("tier = \"banked\"\nmode = \"{declared}\"\nnote = \"known\"");
        let report = measured(Category::Diagrams, &cell, &row);
        assert_eq!(report.alpha(Category::Diagrams).0, mark, "{case}");
        assert_eq!(
            report.problems.len(),
            problems.len(),
            "{case}: {:?}",
            report.problems
        );
        for (reported, expected) in report.problems.iter().zip(&problems) {
            assert!(reported.contains(expected), "{case}: {reported}");
        }
    }
}

/// The check runs over every measurement of a cell, not the reported one alone.
#[test]
fn a_milder_measurement_in_the_wrong_mode_is_a_problem() {
    let worst = with(Category::Integrals, json!({"pull": 2.0}));
    let mild = with(Category::Integrals, json!({"pull": 0.0, "mode": "info"}));
    let report = collate(
        &one(Category::Integrals, GATE),
        &[
            ("integrals/alpha__a.json", &worst),
            ("integrals/alpha__b.json", &mild),
        ],
    );
    report.one_problem(&["mode 'gate'", "alpha__b.json was written as 'info'"]);
}

#[test]
fn a_measured_tier_must_declare_a_mode() {
    for tier in ["hermetic", "banked"] {
        let report = measured(
            Category::Diagrams,
            &format!("tier = \"{tier}\""),
            &measurement(Category::Diagrams),
        );
        report.one_problem(&[&format!("is tier '{tier}' and declares no mode")]);
        assert_eq!(report.alpha(Category::Diagrams), ("❌", "no mode declared"));
    }
}

/// An informational cell names its discrepancy: the manifest's account first, the
/// measurement's own where the manifest is silent, and a problem where both are. A
/// green cell's note is background and leaves the note list.
#[test]
fn an_informational_cell_names_its_discrepancy() {
    let silent = "tier = \"banked\"\nmode = \"info\"";
    let info = json!({"mode": "info", "status": "info"});
    let noted = json!({"mode": "info", "status": "info", "note": "the gate's"});
    for (cell, fields, note) in [
        (INFO, &noted, Some("known")),
        (INFO, &info, Some("known")),
        (silent, &noted, Some("the gate's")),
        (silent, &info, None),
    ] {
        let report = measured(
            Category::Diagrams,
            cell,
            &with(Category::Diagrams, fields.clone()),
        );
        assert_eq!(
            report.cell("alpha", Category::Diagrams).note.as_deref(),
            note
        );
        match note {
            Some(_) => report.clean(),
            None => report.one_problem(&["is informational and names no discrepancy"]),
        }
    }

    let green = format!("{GATE}\nnote = \"background\"");
    let report = measured(Category::Diagrams, &green, &measurement(Category::Diagrams));
    report.clean();
    assert_eq!(report.cell("alpha", Category::Diagrams).note, None);
    assert!(report
        .markdown
        .contains("- `alpha` · diagrams — manifest: background\n"));
}

/// A failed gate cell with no note anywhere is one problem, the failure: it is not
/// informational, so it owes no named discrepancy.
#[test]
fn a_failed_gate_without_a_note_is_reported_once() {
    let report = measured(
        Category::Diagrams,
        GATE,
        &with(Category::Diagrams, json!({"status": "fail"})),
    );
    report.one_problem(&["the gate failed"]);
    assert_eq!(report.cell("alpha", Category::Diagrams).note, None);
}

#[test]
fn a_factorization_claim_is_checked_against_the_measurement() {
    for (claimed, observed) in [(true, false), (false, true), (true, true)] {
        let report = measured(
            Category::Amplitudes,
            &format!("{GATE}\nfactorized = {claimed}"),
            &with(Category::Amplitudes, json!({"factorized": observed})),
        );
        if claimed == observed {
            report.clean();
        } else {
            report.one_problem(&[&format!(
                "states factorized = {claimed} and the gate measured {observed}"
            )]);
        }
    }
}

// ── Tiers ─────────────────────────────────────────────────────────────────────

/// Each tier without a row file, and with one: `hermetic` and `banked` need it, `long`
/// takes it when its driver ran, and for the other three it is unexpected.
#[test]
fn each_tier_expects_or_refuses_a_row_file() {
    let green = ("✅", "7/7");
    for (cell, unmeasured, missing, with_file, unexpected) in [
        (
            "tier = \"hermetic\"\nmode = \"gate\"",
            ("❌", "not measured"),
            Some("declared 'hermetic' and no gate wrote it"),
            green,
            None,
        ),
        (
            GATE,
            ("❌", "not measured"),
            Some("declared 'banked' and no gate wrote it"),
            green,
            None,
        ),
        (
            "tier = \"long\"\nmode = \"gate\"",
            ("⏳", "oracle layer"),
            None,
            green,
            None,
        ),
        (
            "tier = \"blocked\"\nblocker = \"widget\"",
            ("⛔", "`widget`"),
            None,
            ("⛔", "`widget`"),
            Some("declared 'blocked' and yet 1 row file(s) measured it"),
        ),
        (
            "tier = \"covered-by\"\nrows = [\"beta\", \"gamma\"]",
            ("—", "covered by `beta`, `gamma`"),
            None,
            ("—", "covered by `beta`, `gamma`"),
            Some("declared 'covered-by' and yet 1 row file(s) measured it"),
        ),
        (
            GAP,
            ("", "uncovered"),
            None,
            ("", "uncovered"),
            Some("declared 'uncovered' and yet 1 row file(s) measured it"),
        ),
    ] {
        let category = Category::Diagrams;
        let without = collate(&one(category, cell), &[]);
        assert_eq!(without.alpha(category), unmeasured, "{cell}");
        match missing {
            Some(problem) => without.one_problem(&["alpha / diagrams", problem]),
            None => without.clean(),
        }
        let with = measured(category, cell, &measurement(category));
        assert_eq!(with.alpha(category), with_file, "{cell}");
        match unexpected {
            Some(problem) => with.one_problem(&["alpha / diagrams", problem]),
            None => with.clean(),
        }
    }
}

/// A `long` cell whose driver ran is held to the same checks as a banked one.
#[test]
fn a_driven_long_cell_is_checked_like_a_banked_one() {
    let row = with(
        Category::Diagrams,
        json!({"status": "fail", "note": "what broke"}),
    );
    let report = measured(Category::Diagrams, "tier = \"long\"\nmode = \"gate\"", &row);
    report.one_problem(&["the gate failed — what broke"]);
    assert_eq!(report.alpha(Category::Diagrams).0, "❌");
}

#[test]
fn a_tier_that_needs_an_explanation_must_carry_one() {
    for (cell, problem) in [
        ("tier = \"blocked\"", "is blocked and names no blocker"),
        ("tier = \"covered-by\"", "is covered-by and names no rows"),
        (
            "tier = \"uncovered\"",
            "is uncovered and says nothing about what would fill it",
        ),
    ] {
        collate(&one(Category::Samples, cell), &[]).one_problem(&["alpha / samples", problem]);
    }
}

#[test]
fn an_oracle_gate_must_name_its_task() {
    let standalone = |layer: &str, task: &str| {
        format!(
            "{}[[standalone]]\nkey = \"gate\"\nlayer = \"{layer}\"\nrationale = \"r\"\n{task}",
            one(Category::Diagrams, GAP)
        )
    };
    collate(&standalone("oracle", ""), &[])
        .one_problem(&["standalone 'gate' declares layer 'oracle' but names no task"]);
    collate(&standalone("oracle", "task = \"t\"\n"), &[]).clean();
    collate(&standalone("banked", ""), &[]).clean();
}

// ── Row files ─────────────────────────────────────────────────────────────────

/// A file the collator cannot place is a problem that names the file, and does not fill
/// a cell.
#[test]
fn a_row_file_that_cannot_be_placed_is_a_problem() {
    let category = Category::Diagrams;
    let mut incomplete = measurement(category);
    incomplete.as_object_mut().unwrap().remove("status");
    for (row, problem) in [
        (
            with(category, json!({"schema": 2})),
            "is schema 2 and this collator reads schema 1",
        ),
        (
            with(category, json!({"category": "sigma"})),
            "names the category 'sigma'",
        ),
        (
            with(category, json!({"category": "integrals"})),
            "is filed under diagrams/ and calls itself integrals",
        ),
        (
            with(category, json!({"row": "omega"})),
            "measures the row 'omega', which no [[process]] of the manifest declares",
        ),
        (incomplete, "is missing a common field"),
    ] {
        let report = measured(category, GAP, &row);
        report.one_problem(&["alpha.json", problem]);
        assert_eq!(report.alpha(category), ("", "uncovered"));
    }
}

/// A measurement without the field its column shows is unreadable, not blank.
#[test]
fn a_measurement_without_its_metric_is_a_problem() {
    let mut row = measurement(Category::Integrals);
    row.as_object_mut().unwrap().remove("pull");
    let report = measured(Category::Integrals, GATE, &row);
    report.one_problem(&["alpha.json: no numeric 'pull'"]);
    assert_eq!(report.alpha(Category::Integrals).1, "unreadable");
}

// ── The rendered report ───────────────────────────────────────────────────────

/// Rows run single-channel first and by multiplicity within a class, whatever order the
/// manifest lists them in.
#[test]
fn rows_are_ordered_by_class_then_multiplicity() {
    let manifest = [
        process("m2", "multi-channel", 2, &[]),
        process("s3", "single-channel", 3, &[]),
        process("s2b", "single-channel", 2, &[]),
        process("s2a", "single-channel", 2, &[]),
    ]
    .concat();
    let report = collate(&manifest, &[]);
    report.clean();
    assert_eq!(report.keys, ["s2b", "s2a", "s3", "m2"]);
    let multi = report.markdown.find("| **multi-channel** |").unwrap();
    assert!(report.markdown.find("| `s3` ").unwrap() < multi);
    assert!(multi < report.markdown.find("| `m2` ").unwrap());
}

/// Cells sharing a note share its number, numbers run in table order, and the markdown
/// and JSON carry the cells, the notes, the count of each mark and the problems.
#[test]
fn the_rendered_report_carries_cells_notes_and_problems() {
    let blocked = "tier = \"blocked\"\nblocker = \"widget\"\nnote = \"waits\"";
    let quiet = "tier = \"covered-by\"\nrows = [\"alpha\"]\nnote = \"dropped\"";
    let manifest = [
        process(
            "alpha",
            "single-channel",
            2,
            &[
                (Category::Diagrams, GATE),
                (Category::Amplitudes, INFO),
                (Category::Integrals, blocked),
                (Category::Samples, GATE),
            ],
        ),
        process(
            "beta",
            "single-channel",
            3,
            &[
                (Category::Diagrams, blocked),
                (Category::Amplitudes, GATE),
                (Category::Integrals, quiet),
                (Category::Samples, "tier = \"long\"\nmode = \"gate\""),
            ],
        ),
    ]
    .concat();
    let info = with(
        Category::Amplitudes,
        json!({"mode": "info", "status": "info"}),
    );
    let report = collate(
        &manifest,
        &[
            ("diagrams/alpha.json", &measurement(Category::Diagrams)),
            ("amplitudes/alpha.json", &info),
            ("samples/alpha.json", &measurement(Category::Samples)),
        ],
    );
    report.one_problem(&["beta / amplitudes is declared 'banked' and no gate wrote it"]);
    let refs = |key: &str| CATEGORIES.map(|c| report.cell(key, c).note_ref);
    assert_eq!(refs("alpha"), [None, Some(1), Some(2), None]);
    assert_eq!(refs("beta"), [Some(2), None, None, None]);

    for line in [
        "| `alpha` `a b > c d` | 2 | ✅ 7/7 | ⚠️ max rel 2.50e-12 [1] | ⛔ `widget` [2] | ✅ KS p \
         0.250, chi2 p 0.500 |",
        "| `beta` `a b > c d` | 3 | ⛔ `widget` [2] | ❌ not measured | — covered by `alpha` | ⏳ \
         oracle layer |",
        "1. `alpha` · amplitudes — known",
        "2. `alpha` · integrals, `beta` · diagrams — waits",
        "2 rows × 4 categories = 8 cells: 4 measured in the layers this run drove (2 ✅, 1 ⚠️, 1 \
         ❌, 1 ⏳, 2 ⛔, 1 — / uncovered).",
        "The report does not match the manifest:",
    ] {
        assert!(
            report.markdown.lines().any(|l| l == line),
            "no line {line:?} in\n{}",
            report.markdown
        );
    }
    assert!(report
        .markdown
        .contains(&format!("- {}\n", report.problems[0])));

    assert_eq!(report.json["ok"], json!(false));
    assert_eq!(report.json["problems"], json!(report.problems));
    let cell = &report.json["rows"][0]["cells"]["amplitudes"];
    for (field, value) in [
        ("tier", json!("banked")),
        ("mode", json!("info")),
        ("mark", json!("⚠️")),
        ("metric", json!("max rel 2.50e-12")),
        ("note", json!("known")),
        ("sources", json!(["alpha.json"])),
    ] {
        assert_eq!(cell[field], value, "{field}");
    }

    let clean = collate(&one(Category::Diagrams, GAP), &[]);
    assert_eq!(clean.json["ok"], json!(true));
    assert!(!clean.markdown.contains("does not match the manifest"));
}

//! The version string must come from a `v*` tag even when a newer tag of
//! another kind (the reference-data bundles) is reachable.

#[path = "../build_support/describe.rs"]
mod describe;

use std::path::Path;
use std::process::Command;

fn git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .current_dir(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.org"])
        .args(args)
        .status()
        .expect("git runs");
    assert!(status.success(), "git {args:?} failed");
}

fn commit(dir: &Path, n: u32) {
    std::fs::write(dir.join("f"), n.to_string()).unwrap();
    git(dir, &["add", "f"]);
    git(dir, &["commit", "-q", "-m", &format!("c{n}")]);
}

#[test]
fn a_newer_reference_data_tag_does_not_name_the_version() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    git(dir, &["init", "-q"]);
    commit(dir, 1);
    git(dir, &["tag", "v0.1.0"]);
    commit(dir, 2);
    commit(dir, 3);
    git(dir, &["tag", "-a", "-m", "data", "refdata-9"]);

    let described = describe::git_describe(Some(dir)).expect("describes");
    assert!(
        described.starts_with("v0.1.0-2-g"),
        "expected the v* tag, got {described}"
    );
}

#[test]
fn without_any_release_tag_the_hash_is_reported() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    git(dir, &["init", "-q"]);
    commit(dir, 1);
    git(dir, &["tag", "refdata-9"]);

    let described = describe::git_describe(Some(dir)).expect("describes");
    assert!(
        !described.contains("refdata") && !described.starts_with('v'),
        "expected a bare hash, got {described}"
    );
}

#[test]
fn a_release_candidate_tag_is_a_version_tag() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    git(dir, &["init", "-q"]);
    commit(dir, 1);
    git(dir, &["tag", "v0.2.0-rc1"]);

    assert_eq!(
        describe::git_describe(Some(dir)).as_deref(),
        Some("v0.2.0-rc1")
    );
}

#[test]
fn release_check_accepts_and_refuses_the_expected_inputs() {
    script_passes("test-release-check.sh");
}

/// The rule for GitHub's "Latest" flag: the highest final version, compared as
/// numbers, whatever order the lines are released in.
#[test]
fn only_the_highest_final_version_is_the_latest_release() {
    script_passes("test-release-latest.sh");
}

/// Runs a self-testing script from `scripts/`, showing its output on failure.
fn script_passes(name: &str) {
    let script = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../scripts")
        .join(name);
    let output = Command::new("bash")
        .arg(&script)
        .output()
        .expect("bash runs");
    assert!(
        output.status.success(),
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

/// Only a tag push may publish. A `workflow_dispatch` runs `release-check` in
/// report-only mode, so a dispatch that reached `publish` would release without
/// the enforcing check, whatever ref it named.
#[test]
fn only_a_tag_push_publishes_a_release() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.github/workflows/release.yml");
    let text = std::fs::read_to_string(&path).expect("release.yml reads");
    let workflow: yaml_serde::Value = yaml_serde::from_str(&text).expect("release.yml parses");
    let condition = workflow["jobs"]["publish"]["if"]
        .as_str()
        .expect("the publish job has an `if` condition");
    let clauses: Vec<&str> = condition.split("&&").map(str::trim).collect();
    assert!(
        clauses.contains(&"github.event_name == 'push'"),
        "publish must require a push event, got `{condition}`"
    );
    assert!(
        clauses.contains(&"startsWith(github.ref, 'refs/tags/')"),
        "publish must require a tag ref, got `{condition}`"
    );
    assert!(
        !condition.contains("||"),
        "an alternative clause could reopen publishing, got `{condition}`"
    );
}

/// Every release states whether it is the latest, from `release-latest.sh` over
/// the repository's tags. Those exist only in a checkout with full history.
#[test]
fn publishing_sets_the_latest_flag_from_the_tags() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.github/workflows/release.yml");
    let text = std::fs::read_to_string(&path).expect("release.yml reads");
    let workflow: yaml_serde::Value = yaml_serde::from_str(&text).expect("release.yml parses");
    let steps = workflow["jobs"]["publish"]["steps"]
        .as_sequence()
        .expect("the publish job's steps");
    let checkout = steps
        .iter()
        .find(|step| {
            step["uses"]
                .as_str()
                .is_some_and(|uses| uses.starts_with("actions/checkout@"))
        })
        .expect("publish checks the repository out");
    assert_eq!(
        checkout["with"]["fetch-depth"].as_u64(),
        Some(0),
        "a shallow checkout has no tags to compare"
    );
    let create = steps
        .iter()
        .find(|step| step["name"].as_str() == Some("create release"))
        .and_then(|step| step["run"].as_str())
        .expect("the create release step");
    for line in [
        r#"latest="$(git tag --list | bash scripts/release-latest.sh "$TAG")""#,
        r#"flags+=("--latest=$latest")"#,
    ] {
        assert!(
            create.lines().any(|l| l.trim() == line),
            "the create release step must run `{line}`"
        );
    }
}

/// The lane width each release asset evaluates at without `--lanes`: both
/// x86_64 Linux assets (the baseline build and the x86-64-v3 one) and the Apple
/// Silicon asset set `default_lanes: 4`; the Intel macOS asset, whose lane
/// ratio has not been measured, sets none and evaluates one point at a time.
/// The build step hands a leg's value to the compiler as
/// `VIBEGRAPH_DEFAULT_LANES`, and the smoke test reads the built binary's
/// `--lanes` default back against it.
#[test]
fn each_release_asset_compiles_in_its_measured_lane_default() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.github/workflows/release.yml");
    let text = std::fs::read_to_string(&path).expect("release.yml reads");
    let workflow: yaml_serde::Value = yaml_serde::from_str(&text).expect("release.yml parses");
    let build = &workflow["jobs"]["build"];
    let legs = build["strategy"]["matrix"]["include"]
        .as_sequence()
        .expect("the build job has a matrix of legs");
    let lanes_of = |target: &str| -> Vec<Option<u64>> {
        legs.iter()
            .filter(|leg| leg["target"].as_str() == Some(target))
            .map(|leg| leg["default_lanes"].as_u64())
            .collect()
    };
    assert_eq!(
        lanes_of("x86_64-unknown-linux-musl"),
        [Some(4), Some(4)],
        "the baseline and x86-64-v3 Linux legs must default to four lanes"
    );
    assert_eq!(
        lanes_of("aarch64-apple-darwin"),
        [Some(4)],
        "the Apple Silicon leg must default to four lanes"
    );
    assert_eq!(
        lanes_of("x86_64-apple-darwin"),
        [None],
        "the Intel macOS leg is unmeasured and must evaluate one point at a time"
    );
    let steps = build["steps"].as_sequence().expect("the build job's steps");
    let compile = steps
        .iter()
        .find(|step| step["name"].as_str() == Some("cargo build --release"))
        .expect("the build step");
    assert_eq!(
        compile["env"]["VIBEGRAPH_DEFAULT_LANES"].as_str(),
        Some("${{ matrix.default_lanes }}"),
        "the build step must compile each leg's default in"
    );
    let smoke = steps
        .iter()
        .find(|step| step["name"].as_str() == Some("smoke test"))
        .and_then(|step| step["run"].as_str())
        .expect("the smoke test");
    assert!(
        smoke.contains("[default: ${{ matrix.default_lanes || 1 }}]"),
        "the smoke test must read the built default back"
    );
}

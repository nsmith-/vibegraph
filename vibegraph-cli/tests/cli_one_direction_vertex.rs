//! The warning for a model that writes a vertex without its Hermitian conjugate.
//!
//! Enumeration reads a vertex's particles all-incoming, so such a vertex gives its diagrams
//! in the direction MadGraph has none and none in the direction MadGraph has them. The
//! second loss has no other sign: the process enumerates with the diagrams that are left.
//!
//! Hermetic: a committed toy model, edited in a scratch directory.

use std::path::{Path, PathBuf};

const MODEL: &str = "vibegraph_toy_boson_UFO";

/// A scratch directory holding the toy model with `vertices` appended to it.
fn ufo_dir(vertices: &str) -> tempfile::TempDir {
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../validation/ufo")
        .join(MODEL);
    let scratch = tempfile::tempdir().unwrap();
    let model = scratch.path().join(MODEL);
    std::fs::create_dir(&model).unwrap();
    for entry in std::fs::read_dir(&src).unwrap() {
        let path = entry.unwrap().path();
        if path.is_file() {
            let name = path.file_name().unwrap();
            let mut text = std::fs::read_to_string(&path).unwrap();
            if name == "vertices.py" {
                text += vertices;
            }
            std::fs::write(model.join(name), text).unwrap();
        }
    }
    scratch
}

/// The standard error of `vibegraph enumerate` on `process`.
fn enumerate(ufo: &Path, process: &str) -> String {
    let tmp = tempfile::tempdir().unwrap();
    let card = tmp.path().join("proc_card.dat");
    std::fs::write(&card, format!("import model {MODEL}\ngenerate {process}\n")).unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_vibegraph"))
        .env("VIBEGRAPH_HOME", tmp.path().join("home"))
        .env_remove("VIBEGRAPH_UFO_DIR")
        .arg("--no-network")
        .arg("enumerate")
        .arg(&card)
        .args(["--ufo-dir".as_ref(), ufo.as_os_str()])
        .arg("--out")
        .arg(tmp.path().join("out"))
        .output()
        .expect("spawn vibegraph");
    String::from_utf8_lossy(&output.stderr).into_owned()
}

const ONE_WAY: &str = "
V_contact = Vertex(name='V_contact', particles=[P.wt__minus__, P.hp__plus__, P.st, P.st],
                   color=['1'], lorentz=[L.VSS1], couplings={(0, 0): C.GC_A})
";

/// A model with a one-direction vertex is warned of once, by the vertex's name and
/// particles, where the process still has diagrams; the same model with the conjugate
/// written too, and the committed one, are not.
#[test]
fn a_vertex_without_its_conjugate_is_warned_of_once() {
    let needle = "'V_contact' (wt- hp+ st st) but not its conjugate; processes that need the \
                  conjugate direction may lack diagrams that MadGraph has";
    let process = "ut dt~ > hp+ st st";
    let stderr = enumerate(ufo_dir(ONE_WAY).path(), process);
    let flat = stderr.split_whitespace().collect::<Vec<_>>().join(" ");
    assert_eq!(flat.matches(needle).count(), 1, "{stderr}");

    let back = ONE_WAY
        .replace("V_contact", "V_contactc")
        .replace("wt__minus__, P.hp__plus__", "wt__plus__, P.hp__minus__");
    for vertices in ["", &format!("{ONE_WAY}{back}")] {
        let stderr = enumerate(ufo_dir(vertices).path(), process);
        assert!(!stderr.contains("conjugate"), "{stderr}");
    }
}

//! A charged vertex that has no value: one whose Hermitian conjugate the model does not
//! write, or writes in a form that cannot be matched with it, or that joins two particles
//! through a gamma matrix. Diagram enumeration binds such a vertex read all-incoming, where
//! it stands for its conjugate, so evaluating it would take a coupling the model does not
//! give.
//!
//! Each case appends vertices to a committed toy model. Not seen here: what MadGraph makes
//! of the same model. It evaluates a one-direction vertex in the one direction it has, and
//! this crate enumerates the other.

use std::path::PathBuf;
use std::sync::Arc;

use vibegraph::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
use vibegraph::helas::eval::AmplitudeEvaluator;
use vibegraph::ufo::UFOModel;

/// The committed toy model `name`, loaded from a scratch copy with each `(file, tail)`
/// appended to its file.
fn toy_with(name: &str, appends: &[(&str, &str)]) -> Arc<UFOModel> {
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../validation/ufo")
        .join(name);
    let scratch = tempfile::tempdir().expect("create a scratch directory");
    for entry in std::fs::read_dir(&src).expect("read the toy model directory") {
        let path = entry.expect("read a toy model entry").path();
        if path.is_file() {
            let name = path.file_name().unwrap();
            let mut text = std::fs::read_to_string(&path).unwrap();
            for (file, tail) in appends {
                if name == *file {
                    text += &format!("\n{tail}\n");
                }
            }
            std::fs::write(scratch.path().join(name), text).unwrap();
        }
    }
    UFOModel::load(scratch.path(), None).expect("the edited toy model loads")
}

/// The error compiling `process` in `model`, or `None` where it compiles.
fn compile_error(process: &str, model: &UFOModel) -> Option<String> {
    let card = parse_proc_card(&format!("generate {process}"), &ParsingOptions::default()).unwrap();
    let sets = generate_from_proc_card(&card, model).expect("the process has diagrams");
    AmplitudeEvaluator::compile(&sets[0], model)
        .err()
        .map(|e| e.to_string())
}

fn vertex(name: &str, particles: &str, lorentz: &str, coupling: &str) -> String {
    format!(
        "{name} = Vertex(name='{name}', particles=[{particles}], color=['1'], \
         lorentz=[L.{lorentz}], couplings={{(0, 0): C.{coupling}}})\n"
    )
}

fn assert_refused(process: &str, model: &UFOModel, needles: &[&str]) {
    let error = compile_error(process, model).unwrap_or_else(|| panic!("{process} compiles"));
    for needle in needles {
        assert!(error.contains(needle), "{needle:?} not in: {error}");
    }
}

/// `ubar d H+ S` contacts for `vibegraph_toy_boson_UFO`, `name` on `particles`.
fn yukawa_contact(name: &str, particles: &str, coupling: &str) -> String {
    vertex(name, particles, "FFSS1", coupling)
}

const FFSS1: (&str, &str) = (
    "lorentz.py",
    "FFSS1 = Lorentz(name='FFSS1', spins=[2, 2, 1, 1], structure='ProjM(2,1)')",
);

/// A charged two-fermion vertex without its conjugate is refused by name, with what is
/// missing; the same vertex beside its conjugate compiles.
#[test]
fn a_two_fermion_vertex_without_its_conjugate_is_refused() {
    let one = yukawa_contact(
        "V_oneway",
        "P.ut__tilde__, P.dt, P.hp__plus__, P.st",
        "GC_H",
    );
    let back = yukawa_contact("V_back", "P.dt__tilde__, P.ut, P.hp__minus__, P.st", "GC_H");
    let process = "ut~ dt > hp- st";
    let model = toy_with("vibegraph_toy_boson_UFO", &[FFSS1, ("vertices.py", &one)]);
    assert_refused(
        process,
        &model,
        &[
            "vertex 'V_oneway' (ut~ dt hp+ st) is not supported",
            "no vertex for its Hermitian conjugate (ut dt~ hp- st)",
        ],
    );
    let both = one + &back.replace("FFSS1", "FFSS2");
    let image = "FFSS2 = Lorentz(name='FFSS2', spins=[2, 2, 1, 1], structure='ProjP(2,1)')";
    let model = toy_with(
        "vibegraph_toy_boson_UFO",
        &[FFSS1, ("lorentz.py", image), ("vertices.py", &both)],
    );
    assert_eq!(compile_error(process, &model), None);
}

/// The same for a charged vertex of bosons alone.
#[test]
fn a_boson_vertex_without_its_conjugate_is_refused() {
    let one = vertex(
        "V_oneway",
        "P.hp__plus__, P.wt__minus__, P.zt, P.zt",
        "SVVV1",
        "GC_A",
    );
    let structure = "SVVV1 = Lorentz(name='SVVV1', spins=[1, 3, 3, 3], \
                     structure='P(2,1)*Metric(3,4)')";
    let model = toy_with(
        "vibegraph_toy_boson_UFO",
        &[("vertices.py", &one), ("lorentz.py", structure)],
    );
    assert_refused(
        "wt- zt > hp- zt",
        &model,
        &[
            "vertex 'V_oneway' (hp+ wt- zt zt) is not supported",
            "no vertex for its Hermitian conjugate (hp- wt+ zt zt)",
        ],
    );
}

/// A conjugate that carries another coupling order is no partner: which order the vertex
/// counts would depend on the direction.
#[test]
fn a_conjugate_at_another_coupling_order_is_refused() {
    let coupling = "GC_TWO = Coupling(name='GC_TWO', value='complex(0,1)*yh', order={'QED': 2})";
    let vertices = yukawa_contact("V_one", "P.ut__tilde__, P.dt, P.hp__plus__, P.st", "GC_H")
        + &yukawa_contact(
            "V_two",
            "P.dt__tilde__, P.ut, P.hp__minus__, P.st",
            "GC_TWO",
        );
    let model = toy_with(
        "vibegraph_toy_boson_UFO",
        &[
            FFSS1,
            ("vertices.py", &vertices),
            ("couplings.py", coupling),
        ],
    );
    assert_refused(
        "ut~ dt > hp- st",
        &model,
        &[
            "vertex 'V_one'",
            "(ut dt~ hp- st: V_two) has other colour structures or coupling orders",
        ],
    );
}

/// Two particles joined through a gamma matrix are refused, whichever fermion the conjugate
/// lists first: read from its other end the chain is `CΓᵀC⁻¹`, another structure, and the
/// file does not say which end is meant.
#[test]
fn two_particles_joined_by_a_gamma_are_refused() {
    let structure = "FFSV1 = Lorentz(name='FFSV1', spins=[2, 2, 1, 3], \
                     structure='Gamma(4,2,-1)*ProjM(-1,1)')";
    for conjugate in [
        "P.at__tilde__, P.bt__tilde__, P.dq, P.vt",
        "P.bt__tilde__, P.at__tilde__, P.dq, P.vt",
    ] {
        let vertices = vertex(
            "V_pair",
            "P.at, P.bt, P.dq__tilde__, P.vt",
            "FFSV1",
            "GC_AV",
        ) + &vertex("V_pairc", conjugate, "FFSV1", "GC_AV");
        let model = toy_with(
            "vibegraph_toy_fnv_UFO",
            &[("vertices.py", &vertices), ("lorentz.py", structure)],
        );
        assert_refused(
            "at bt > dq vt",
            &model,
            &[
                "vertex 'V_pair",
                "joins two particles, or two antiparticles",
            ],
        );
    }
}

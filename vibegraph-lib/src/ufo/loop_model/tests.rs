use super::*;

#[cfg(feature = "extended-validation")]
mod loop_sm;

/// The error of a model that has no counterterm files, before any of them is
/// looked for by name.
#[test]
fn a_tree_level_model_is_refused_as_such() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../validation/ufo/vibegraph_toy_UFO");
    let error = LoopModel::load(&path, None).err().unwrap();
    assert!(
        matches!(error, LoopModelError::NoLoopContent { .. }),
        "{error}"
    );
}

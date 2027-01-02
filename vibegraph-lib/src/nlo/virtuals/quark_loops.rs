//! Which quarks run in the closed loops of a `[QCD]` card.

use thiserror::Error;

use crate::diagrams::resolve::{forbidden_propagator_names, model_aliases};
use crate::diagrams::{generate_from_proc_card, DiagramError, DiagramSet, SupportedCard};
use crate::oneloop::amplitude::provider::QuarkLoops;
use crate::ufo::EvaluatedModel;

/// Why the `/ X` of a `[QCD]` line cannot be honoured.
#[derive(Debug, Error)]
pub enum ExclusionRefusal {
    #[error(transparent)]
    Diagrams(#[from] DiagramError),
    #[error(
        "'{process}' excludes {excluded}: a [QCD] line can exclude the massive quarks of its \
         model from the closed loops, all of them together{}",
        match .massive.as_str() {
            "" => ", and this model has none; remove the exclusion".to_owned(),
            massive => format!("; write '/ {massive}', or remove the exclusion"),
        }
    )]
    NotTheMassiveQuarks {
        process: String,
        excluded: String,
        /// The massive quarks of the model, separated by blanks.
        massive: String,
    },
    #[error(
        "'{first}' and '{other}' differ in the quarks they exclude; the lines of a card are \
         computed with the same loops, so write the same exclusion on each"
    )]
    Mixed { first: String, other: String },
    #[error(
        "'{process}' excludes quarks that lines of its tree diagrams carry; on a [QCD] line an \
         exclusion acts on the closed loops only"
    )]
    InTrees { process: String },
}

/// The massive quarks of `model` by name, in the order of their PDG codes.
pub fn massive_quarks(model: &EvaluatedModel) -> Vec<String> {
    let ufo = model.model();
    let mut quarks: Vec<_> = (0..ufo.particles.len())
        .filter(|&id| {
            let particle = ufo.particle(id.into());
            particle.color == 3 && particle.spin == super::SPIN_HALF && model.mass(id.into()) != 0.0
        })
        .map(|id| ufo.particle(id.into()))
        .filter(|particle| particle.pdg_code > 0)
        .collect();
    quarks.sort_by_key(|particle| particle.pdg_code);
    quarks.iter().map(|q| q.name.clone()).collect()
}

/// The quarks in the closed loops of `card`, whose Born diagrams are `borns`: every quark of
/// the model, or the massless ones alone where each line excludes the massive ones (`/ b t`
/// where the `b` is massive, `/ t` where it is not), which is what MadGraph computes for the
/// same lines.
///
/// An exclusion is accepted only where it does nothing else. The real emission is enumerated
/// without it, so a line whose trees have a propagator it names is refused.
pub fn quark_loops(
    card: &SupportedCard,
    borns: &[DiagramSet],
    model: &EvaluatedModel,
) -> Result<QuarkLoops, ExclusionRefusal> {
    let ufo = model.model().as_ref();
    let massive = massive_quarks(model);
    let mut chosen = None;
    for process in &card.processes {
        let aliases = model_aliases(&process.aliases, ufo);
        let excluded = forbidden_propagator_names(ufo, &process.forbidden_particles, &aliases)
            .map_err(DiagramError::from)?;
        let all_massive = || {
            massive.iter().all(|quark| excluded.contains(quark))
                && excluded.len() == 2 * massive.len()
        };
        let quarks = match excluded.is_empty() {
            true => QuarkLoops::Every,
            false if all_massive() => QuarkLoops::MasslessOnly,
            false => {
                return Err(ExclusionRefusal::NotTheMassiveQuarks {
                    process: process.to_string(),
                    excluded: process.forbidden_particles.join(" "),
                    massive: massive.join(" "),
                })
            }
        };
        match chosen {
            Some((_, first)) if first != quarks => {
                return Err(ExclusionRefusal::Mixed {
                    first: card.processes[0].to_string(),
                    other: process.to_string(),
                })
            }
            _ => chosen = Some((process, quarks)),
        }
    }
    let Some((process, quarks)) = chosen else {
        return Ok(QuarkLoops::Every);
    };
    if quarks == QuarkLoops::MasslessOnly {
        let mut whole = card.clone();
        for process in &mut whole.processes {
            process.forbidden_particles.clear();
        }
        let count = |sets: &[DiagramSet]| sets.iter().map(|s| s.diagrams.len()).sum::<usize>();
        if count(&generate_from_proc_card(&whole, ufo)?) != count(borns) {
            return Err(ExclusionRefusal::InTrees {
                process: process.to_string(),
            });
        }
    }
    Ok(quarks)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagrams::{parse_proc_card, ParsingOptions};
    use crate::ufo::sm::{sm_model, SMRestrict};

    fn of(lines: &str, restrict: SMRestrict) -> Result<QuarkLoops, String> {
        let model = EvaluatedModel::from_model(sm_model(restrict));
        let card = parse_proc_card(lines, &ParsingOptions::default()).unwrap();
        let borns = generate_from_proc_card(&card, model.model()).unwrap();
        quark_loops(&card, &borns, &model).map_err(|e| e.to_string())
    }

    /// Nothing excluded is every quark, and the massive quarks excluded, by their own names or
    /// a label or an antiquark's, the massless ones; which those are depends on the model.
    ///
    /// Blind to whether the amplitudes obey.
    #[test]
    fn a_line_without_the_massive_quarks_has_the_massless_loops() {
        let (four, five) = (SMRestrict::Default, SMRestrict::NoBMass);
        for (line, restrict, quarks) in [
            ("u u~ > e+ e- g [QCD]", four, QuarkLoops::Every),
            ("u u~ > e+ e- g [QCD]", five, QuarkLoops::Every),
            ("u u~ > e+ e- g / b t [QCD]", four, QuarkLoops::MasslessOnly),
            (
                "u u~ > e+ e- g / t~ b [QCD]",
                four,
                QuarkLoops::MasslessOnly,
            ),
            ("u u~ > e+ e- g / t [QCD]", five, QuarkLoops::MasslessOnly),
        ] {
            assert_eq!(
                of(&format!("generate {line}"), restrict),
                Ok(quarks),
                "{line}"
            );
        }
        let label = "define heavy = b b~ t t~\ngenerate u u~ > e+ e- g / heavy [QCD]";
        assert_eq!(of(label, four), Ok(QuarkLoops::MasslessOnly));
    }

    /// Every other exclusion is refused, with what to write instead: one of two massive
    /// quarks, a massless quark, a boson, a quark that the trees need, and lines that differ.
    #[test]
    fn what_is_not_the_massive_quarks_is_refused() {
        let (four, five) = (SMRestrict::Default, SMRestrict::NoBMass);
        for (line, restrict, said) in [
            ("generate u u~ > e+ e- g / t [QCD]", four, "write '/ b t'"),
            ("generate u u~ > e+ e- g / b t [QCD]", five, "write '/ t'"),
            (
                "generate u u~ > e+ e- g / a b t [QCD]",
                four,
                "excludes a b t",
            ),
            ("generate u u~ > e+ e- g / a [QCD]", four, "write '/ b t'"),
            (
                "generate b b~ > w+ w- / t [QCD]",
                five,
                "lines of its tree diagrams",
            ),
            (
                "generate u u~ > e+ e- / b t [QCD] @0\nadd process u u~ > e+ e- g [QCD] @1",
                four,
                "write the same exclusion on each",
            ),
        ] {
            let refused = of(line, restrict).unwrap_err();
            assert!(refused.contains(said), "{line}: {refused}");
        }
    }
}

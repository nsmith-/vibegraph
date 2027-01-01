//! Protons to partons beside a colourless system, over FKS sectors.

use std::sync::Arc;

use vibegraph::budget::{Budget, StopSignal};
use vibegraph::diagrams::DiagramSet;
use vibegraph::nlo::fks::copies::FlavourMap;
use vibegraph::nlo::fks::integrand::{
    Beams, BornCrossSection, ConstantScales, FksCrossSection, FksIntegrand, FksIntegrandError,
    Part, Scales, Settings, Survey,
};
use vibegraph::nlo::fks::point::{BornTerm, FksProcess};
use vibegraph::nlo::integrand::observable::JetCuts;
use vibegraph::nlo::integrand::process::Renormalisation;
use vibegraph::nlo::integrand::Estimate;
use vibegraph::nlo::virtuals::VirtualProvider;
use vibegraph::pdf::PdfMember;
use vibegraph::proton::ProtonBeams;
use vibegraph::runcard::{BeamMode, RunCard};
use vibegraph::ufo::{EvaluatedModel, UFOModel};

use super::{process_error, BornObject, Outcome, PartObject, PartRow};
use crate::error::{err, CliError, ErrorKind};

/// Whether the FKS integrand takes the process: one that has a parton in the final state
/// of a Born, at proton beams. The dipole integrand refuses exactly these.
pub(super) fn takes(rc: &RunCard, sets: &[DiagramSet], model: &UFOModel) -> bool {
    let coloured = |name: &String| {
        model
            .particle_id(name)
            .is_some_and(|id| model.particle(id).color != 1)
    };
    rc.beam_mode() == BeamMode::Proton
        && (sets.iter()).any(|set| set.particles_out.iter().any(coloured))
}

pub(super) struct SectorRun {
    process: FksProcess,
}

impl SectorRun {
    pub(super) fn new(
        sets: &[DiagramSet],
        evaluated: &EvaluatedModel,
        provider: &dyn VirtualProvider,
    ) -> Result<Self, CliError> {
        let process = FksProcess::folded(sets, evaluated, provider).map_err(process_error)?;
        Ok(Self { process })
    }

    pub(super) fn process(&self) -> &FksProcess {
        &self.process
    }

    fn partons(&self) -> usize {
        let of_each = self.process.borns().iter().map(|b| b.outgoing_partons());
        of_each.max().unwrap_or(0)
    }

    pub(super) fn integrand<'a>(
        &'a self,
        densities: &'a PdfMember,
        beams: ProtonBeams,
        renormalisation: Renormalisation,
        mu_f: [f64; 2],
        rc: &RunCard,
    ) -> Result<FksIntegrand<'a>, CliError> {
        let card = |text: String| err(ErrorKind::Card, text);
        if mu_f[0] != mu_f[1] {
            return Err(card(format!(
                "dsqrt_q2fact1 = {} and dsqrt_q2fact2 = {} differ; with partons in the final \
                 state both beams have one factorisation scale, set them equal",
                mu_f[0], mu_f[1]
            )));
        }
        if JetCuts::from_card(rc)
            .map_err(|e| card(e.to_string()))?
            .is_none()
        {
            return Err(card(
                "the process has a parton in its final state, so its leading-order cross \
                 section diverges without a cut on jets; set ptj to a positive value, with \
                 jetalgo and jetradius"
                    .to_owned(),
            ));
        }
        let scales = Scales {
            mu_r: renormalisation.mu_r(),
            mu_f: mu_f[0],
        };
        let alpha_s = renormalisation.alpha_s();
        FksIntegrand::new(
            &self.process,
            Beams::Protons { beams, densities },
            Arc::new(ConstantScales::new(scales)),
            Arc::new(move |_| alpha_s),
            Settings {
                virtual_share: virtual_share(self.partons()),
                ..Settings::default()
            },
            rc,
        )
        .map_err(|e| match e {
            FksIntegrandError::Observable(_) | FksIntegrandError::Draw(_) => card(e.to_string()),
            other => process_error(other),
        })
    }

    pub(super) fn sample(
        &self,
        integrand: &mut FksIntegrand,
        budget: Budget,
        seed: u64,
        stop: &StopSignal,
    ) -> Outcome {
        integrand.train(SURVEY, seed);
        outcome(integrand.integrate(budget, seed, stop), &self.process)
    }
}

const SURVEY: Survey = Survey {
    points: 5000,
    rounds: 4,
    one_loop_points: 200,
};

/// The share of the points that evaluate the one-loop amplitude: near where time times
/// variance is least. It takes 0.8 ms with one parton in the Born and about 15 ms with two,
/// against some 0.02 and 0.1 ms for the rest of a point.
fn virtual_share(partons: usize) -> f64 {
    if partons < 2 {
        0.005
    } else {
        0.003
    }
}

/// The subprocesses that a Born stands for, and their cross section.
fn born_object(born: &BornTerm, sigma: BornCrossSection) -> BornObject {
    let legs = born.legs();
    let copy = |map: &FlavourMap| legs.pdg().iter().map(|&pdg| map.apply(pdg)).collect();
    BornObject {
        subprocesses: born.copies().iter().map(copy).collect(),
        sigma: sigma.nlo.into(),
        lo: sigma.lo.into(),
        parts: (Part::ALL.into_iter().zip(sigma.parts))
            .map(|(part, estimate)| (names(part).1, estimate.into()))
            .collect(),
    }
}

/// How a part is printed, and its name in the record.
fn names(part: Part) -> (&'static str, &'static str) {
    match part {
        Part::Virtual => ("V", "virtual"),
        Part::Integrated => ("I", "integrated"),
        Part::Real => ("R - C", "real_minus_counterevents"),
        Part::Remnants => ("remnants", "remnants"),
    }
}

fn outcome(sigma: FksCrossSection, process: &FksProcess) -> Outcome {
    let row = |label: &str, part, sigma: Estimate| PartRow {
        label: label.to_owned(),
        object: PartObject {
            part,
            sigma: sigma.into(),
            sigma_abs: None,
            chi2_per_dof: None,
        },
    };
    let mut parts = vec![row("B", "born", sigma.lo)];
    for (part, estimate) in Part::ALL.into_iter().zip(sigma.parts) {
        let (label, name) = names(part);
        parts.push(row(label, name, estimate));
    }
    let (lo, correction) = (sigma.lo, sigma.correction);
    let ratio = correction.value / lo.value;
    Outcome {
        lo,
        nlo: sigma.nlo,
        k_factor: Estimate {
            value: 1.0 + ratio,
            error: (correction.error / lo.value).hypot(ratio * lo.error / lo.value),
        },
        modulus: sigma.modulus,
        parts,
        borns: Some(
            (process.borns().iter().zip(&sigma.borns))
                .map(|(born, &sigma)| born_object(born, sigma))
                .collect(),
        ),
        virtual_points: sigma.virtual_points,
        lost: if sigma.lo_without_virtual.value == 0.0 {
            0.0
        } else {
            sigma.lo_without_virtual.value / lo.value
        },
        report: sigma.report,
    }
}

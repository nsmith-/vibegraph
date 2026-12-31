//! The matched cross section of a run card.

use std::sync::Arc;

use thiserror::Error;

use super::integrand::{MatchedIntegrand, MatchedSettings};
use super::start::FromKinematics;
use crate::coupling::alphas::AlphaSSource;
use crate::lhef::LhefError;
use crate::nlo::fks::integrand::{
    Beams, ConstantScales, FksIntegrand, FksIntegrandError, Scales, Settings,
};
use crate::nlo::fks::point::FksProcess;
use crate::nlo::integrand::run_card::{fixed_scales, FixedScales, UnsupportedRunCard};
use crate::pdf::PdfMember;
use crate::proton::ProtonBeams;
use crate::runcard::{BeamMode, RunCard};

/// Why a run card has no matched cross section.
#[derive(Debug, Error)]
pub enum MatchedRunError {
    #[error(transparent)]
    Card(#[from] UnsupportedRunCard),
    #[error("events matched to a shower are generated at proton beams only; set lpp1 = lpp2 = 1")]
    Beams,
    #[error(
        "the beams have different factorisation scales, dsqrt_q2fact1 = {0} and dsqrt_q2fact2 = \
         {1} GeV; a matched cross section has one"
    )]
    FactorisationScales(f64, f64),
    #[error(transparent)]
    Integrand(#[from] FksIntegrandError),
    #[error(transparent)]
    Events(#[from] LhefError),
}

/// The settings of `rc` that a matched run reads before its densities, or why it cannot
/// honour them.
pub fn matched_scales(rc: &RunCard) -> Result<Scales, MatchedRunError> {
    let FixedScales { mu_r, mu_f } = fixed_scales(rc)?;
    if rc.beam_mode() != BeamMode::Proton {
        return Err(MatchedRunError::Beams);
    }
    if mu_f[0] != mu_f[1] {
        return Err(MatchedRunError::FactorisationScales(mu_f[0], mu_f[1]));
    }
    Ok(Scales {
        mu_r,
        mu_f: mu_f[0],
    })
}

impl<'a> MatchedIntegrand<'a> {
    /// With the beams, fixed scales, cuts and `bwcutoff` of `rc`, and the starting scales
    /// of aMC@NLO at a `shower_scale_factor` of one.
    ///
    /// What an artifact records determines all of it, so that `generate` has the integrand
    /// that was integrated.
    pub fn from_run_card(
        process: &'a FksProcess,
        densities: &'a PdfMember,
        alpha_s: AlphaSSource,
        rc: &RunCard,
    ) -> Result<Self, MatchedRunError> {
        let scales = matched_scales(rc)?;
        let beams = ProtonBeams::from_run_card(rc);
        let start = Arc::new(FromKinematics::new(beams.sqrt_s()));
        let fks = FksIntegrand::new(
            process,
            Beams::Protons { beams, densities },
            Arc::new(ConstantScales::new(scales)),
            Arc::new(move |mu_r| alpha_s.eval(mu_r)),
            Settings::default(),
            rc,
        )?;
        let settings = MatchedSettings {
            bwcutoff: rc.float("bwcutoff"),
            ..MatchedSettings::new(start)
        };
        Ok(Self::new(fks, settings)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CARD: &str = "0 = ptj\n-1 = etaj\n0 = drjj\n0 = draj\n0 = drjl\n\
                        True = fixed_ren_scale\nTrue = fixed_fac_scale\n80 = scale\n\
                        90 = dsqrt_q2fact1\n90 = dsqrt_q2fact2\n";

    /// Catches a setting that would be read as another one: a second factorisation scale
    /// dropped, or leptons given to a hadronic starting scale.
    #[test]
    fn a_card_it_cannot_honour_is_refused_by_its_field() {
        let read = |more: &str| {
            let rc = RunCard::parse(&format!("{CARD}{more}")).unwrap();
            matched_scales(&rc).map_err(|e| e.to_string())
        };
        let scales = read("1 = lpp1\n1 = lpp2\n").unwrap();
        assert_eq!((scales.mu_r, scales.mu_f), (80.0, 90.0));
        let said = read("0 = lpp1\n0 = lpp2\n").unwrap_err();
        assert!(said.contains("lpp1"), "{said}");
        let two = CARD.replace("90 = dsqrt_q2fact2", "95 = dsqrt_q2fact2");
        let said = matched_scales(&RunCard::parse(&two).unwrap())
            .unwrap_err()
            .to_string();
        assert!(said.contains("dsqrt_q2fact2 = 95"), "{said}");
    }

    /// The committed card of the comparison with aMC@NLO is one that a matched run takes,
    /// at the reference's scales and densities. The comparison itself needs the densities.
    #[test]
    fn the_card_of_the_reference_setup_is_read() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../validation/nlo/dy13_4f_matched_run_card.dat");
        let rc = RunCard::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
        let scales = matched_scales(&rc).unwrap();
        assert_eq!((scales.mu_r, scales.mu_f), (91.188, 91.188));
        assert_eq!(rc.lhaid, 260400);
    }
}

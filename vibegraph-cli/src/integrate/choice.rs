//! What a run of a `[QCD]` process card computes where the command line leaves it open:
//! whether the cross section is matched to a shower, and where the one-loop amplitudes come
//! from.
//!
//! An option decides wherever it is given. Without one the run card decides the first, and
//! the process the second. Either way the run says what it is and why, in the log and in
//! the [`ModeObject`] and [`Source`] of its result.

use serde::Serialize;
use tracing::{info, warn};
use vibegraph::diagrams::DiagramSet;
use vibegraph::nlo::virtuals::left_out::quarks_left_out;
use vibegraph::nlo::virtuals::{QuarkLineProvider, VirtualRefusal};
use vibegraph::oneloop::amplitude::provider::QuarkLoops;
use vibegraph::runcard::amcatnlo::NloRunCard;
use vibegraph::runcard::BeamMode;
use vibegraph::ufo::EvaluatedModel;

use super::{ShowerArg, VirtualArg};
use crate::error::{err, CliError, ErrorKind};

/// What a next-to-leading-order run computes, and why.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(super) struct ModeObject {
    /// `fixed_order` or `matched`.
    run: &'static str,
    /// The shower of a matched run, `pythia8`; `null` at fixed order.
    shower: Option<&'static str>,
    /// `fxfx` where the run card merges multiplicities (`ickkw = 3`), or `null`.
    merging: Option<&'static str>,
    /// The option or the run-card line that decided it.
    because: String,
}

impl ModeObject {
    pub(super) fn is_matched(&self) -> bool {
        self.shower.is_some()
    }

    /// The mode of a run: that of `--matched`, else the shower that the run card's
    /// `parton_shower` line names, else FxFx merging for Pythia 8 under `ickkw = 3`, else
    /// fixed order.
    ///
    /// # Errors
    ///
    /// A shower other than Pythia 8 that the card asks for, and a matched run that it asks
    /// for at beams without parton densities.
    pub(super) fn of(option: Option<ShowerArg>, read: &NloRunCard) -> Result<Self, CliError> {
        let merges = read.card.merges_next_to_leading();
        let matched = |because: String| ModeObject {
            run: "matched",
            shower: Some("pythia8"),
            merging: merges.then_some("fxfx"),
            because,
        };
        let fixed_order = |because: &str| ModeObject {
            run: "fixed_order",
            shower: None,
            merging: None,
            because: because.to_owned(),
        };
        let mode = match (option, &read.parton_shower) {
            (Some(ShowerArg::Pythia8), _) => return Ok(matched("--matched pythia8".to_owned())),
            (Some(ShowerArg::None), _) => return Ok(fixed_order("--matched none")),
            (None, Some(shower)) if shower.eq_ignore_ascii_case("pythia8") => {
                matched(format!("the run card's parton_shower = {shower}"))
            }
            (None, Some(shower)) => {
                return Err(err(
                    ErrorKind::Card,
                    format!(
                        "the run card asks for events matched to parton_shower = {shower}, and \
                         the only shower that is implemented is PYTHIA8; set parton_shower = \
                         PYTHIA8, or give --matched none for the fixed-order cross section"
                    ),
                ))
            }
            (None, None) if merges => matched("the run card's ickkw = 3".to_owned()),
            (None, None) => {
                return Ok(fixed_order(
                    "neither --matched nor a parton_shower line or ickkw = 3 in the run card",
                ))
            }
        };
        if read.card.beam_mode() != BeamMode::Proton {
            return Err(err(
                ErrorKind::Card,
                format!(
                    "{} asks for events matched to a shower, which are generated at proton \
                     beams only; give --matched none for the fixed-order cross section, or set \
                     lpp1 = lpp2 = 1",
                    mode.because
                ),
            ));
        }
        Ok(mode)
    }

    pub(super) fn log(&self) {
        let what = match (self.shower, self.merging) {
            (None, _) => "fixed order",
            (Some(_), None) => "events matched to Pythia 8",
            (Some(_), Some(_)) => "events matched to Pythia 8, merged by FxFx",
        };
        info!("mode:     {what}, by {}", self.because);
    }
}

/// Where the one-loop amplitudes of a run come from, why, and what they lack.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(super) struct Source {
    /// `analytic` or `loops`, as `--virtual` names them.
    pub(super) provider: &'static str,
    /// The option, or what of the process decided it.
    because: String,
    /// The massive quarks whose closed loops the amplitudes leave out because the process card
    /// excludes them, by name. Empty where nothing is left out.
    quarks_left_out: Vec<String>,
}

impl Source {
    pub(super) fn of_option(option: VirtualArg) -> Self {
        let (provider, because) = match option {
            VirtualArg::Analytic => ("analytic", "--virtual analytic"),
            VirtualArg::Loops => ("loops", "--virtual loops"),
        };
        Self {
            provider,
            because: because.to_owned(),
            quarks_left_out: Vec::new(),
        }
    }

    /// The closed form, if it covers every one of `borns`; else why it does not.
    pub(super) fn closed_form(
        borns: &[DiagramSet],
        model: &EvaluatedModel,
    ) -> Result<Self, VirtualRefusal> {
        for born in borns.iter().filter(|born| !born.diagrams.is_empty()) {
            QuarkLineProvider.admit(born, model)?;
        }
        Ok(Self {
            provider: "analytic",
            because: "the closed form covers every subprocess".to_owned(),
            quarks_left_out: Vec::new(),
        })
    }

    pub(super) fn loops_for_want_of(closed_form: &VirtualRefusal) -> Self {
        Self {
            provider: "loops",
            because: format!("the closed form does not cover the process: {closed_form}"),
            quarks_left_out: Vec::new(),
        }
    }

    /// Record what the loops leave out of the amplitudes of `borns`, and warn of it. The
    /// closed form has no closed loop to leave out.
    pub(super) fn note_left_out(
        &mut self,
        borns: &[DiagramSet],
        model: &EvaluatedModel,
        quarks: QuarkLoops,
    ) {
        if self.provider != "loops" {
            return;
        }
        self.quarks_left_out = quarks_left_out(borns, model, quarks);
        if !self.quarks_left_out.is_empty() {
            warn!(
                "the one-loop amplitudes leave out the closed loops of the massive quarks {}, as \
                 the process card asks",
                self.quarks_left_out.join(", ")
            );
        }
    }

    pub(super) fn log(&self) {
        info!("virtual:  {}, by {}", self.provider, self.because);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vibegraph::runcard::process_defaults::ProcessFacts;
    use vibegraph::runcard::RunCardError;

    fn mode(option: Option<ShowerArg>, card: &str) -> Result<ModeObject, String> {
        let facts = || Ok::<_, RunCardError>(ProcessFacts::default());
        let read = NloRunCard::parse(card, facts).unwrap();
        ModeObject::of(option, &read).map_err(|e| e.to_string())
    }

    /// Every way a mode is chosen: by the option first, then by the shower the card writes,
    /// then by its merging, and fixed order of a card that says neither. aMC@NLO's own
    /// default shower is no wish of the card's.
    #[test]
    fn the_option_decides_then_the_shower_then_the_merging() {
        let amc = "0.01 = req_acc_FO\n";
        let (py8, none) = (Some(ShowerArg::Pythia8), Some(ShowerArg::None));
        for (option, card, run, merging, because) in [
            (None, "", "fixed_order", None, "neither"),
            (None, amc, "fixed_order", None, "neither"),
            (None, "3 = ickkw\n", "matched", Some("fxfx"), "ickkw = 3"),
            (
                None,
                "3 = ickkw\n1 = reweight_scale\n"
                    .replace("1 =", "True =")
                    .as_str(),
                "matched",
                Some("fxfx"),
                "ickkw = 3",
            ),
            (
                None,
                "Pythia8 = parton_shower\n",
                "matched",
                None,
                "parton_shower = Pythia8",
            ),
            (
                None,
                "PYTHIA8 = parton_shower\n3 = ickkw\n",
                "matched",
                Some("fxfx"),
                "parton_shower = PYTHIA8",
            ),
            (py8, "", "matched", None, "--matched pythia8"),
            (
                py8,
                "HERWIG6 = parton_shower\n",
                "matched",
                None,
                "--matched pythia8",
            ),
            (
                none,
                "HERWIG6 = parton_shower\n",
                "fixed_order",
                None,
                "--matched none",
            ),
            (none, "3 = ickkw\n", "fixed_order", None, "--matched none"),
        ] {
            let chosen = mode(option, card).unwrap();
            assert_eq!(chosen.run, run, "{card}");
            assert_eq!(chosen.is_matched(), run == "matched");
            assert_eq!(chosen.merging, merging, "{card}");
            assert!(chosen.because.contains(because), "{card}: {chosen:?}");
        }
    }

    /// Another shower is refused by its name and not replaced by the one there is, and so is
    /// a matched run that the card asks for at lepton beams. Both say how to get the cross
    /// section.
    #[test]
    fn what_the_card_cannot_have_is_refused_by_name() {
        for shower in ["HERWIG6", "HERWIGPP", "PYTHIA6Q", "PYTHIA6PT"] {
            let said = mode(None, &format!("{shower} = parton_shower\n")).unwrap_err();
            assert!(
                said.contains(&format!("parton_shower = {shower}")),
                "{said}"
            );
            assert!(said.contains("--matched none"), "{said}");
        }
        let leptons = "PYTHIA8 = parton_shower\n0 = lpp1\n0 = lpp2\n";
        let said = mode(None, leptons).unwrap_err();
        assert!(said.contains("proton beams only"), "{said}");
        assert!(mode(Some(ShowerArg::None), leptons).is_ok());
    }
}

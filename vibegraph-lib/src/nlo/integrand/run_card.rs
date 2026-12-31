//! What a next-to-leading-order calculation reads from a run card, and every setting
//! it cannot honour, found in one pass.
//!
//! A run card's defaults are those of a leading-order run: scales chosen per event and
//! cuts on the separation of partons. Neither has a meaning here, so the default card is
//! refused. The refusal names each field with the value that would be accepted; nothing
//! is switched off on the card's behalf. `ptj` and `etaj` are read as cuts on jets
//! ([`JetCuts`]).

use std::fmt;

use thiserror::Error;

use super::observable::{parton_cuts, JetCuts, ObservableError};
use crate::nlo::fxfx::weights::MergingSettings;
use crate::runcard::RunCard;

/// The scales of a run, GeV.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FixedScales {
    pub mu_r: f64,
    /// Per beam. The value of a beam without parton densities is not used.
    pub mu_f: [f64; 2],
}

/// A setting of the run card with no meaning at next-to-leading order here.
#[derive(Debug, Error)]
pub enum RunCardRefusal {
    /// The virtual correction, the densities and `αs` are evaluated at one scale of the
    /// whole run.
    #[error(
        "{flag} = False chooses the {scale} scale per event, and only fixed scales are \
         supported; set {flag} = True and {value} to a scale in GeV"
    )]
    DynamicalScale {
        flag: &'static str,
        scale: &'static str,
        /// The field, or fields, the fixed scale is read from.
        value: &'static str,
    },
    #[error("{field} = {value} GeV is not a scale; set a positive one")]
    NotAScale { field: &'static str, value: f64 },
    /// Matching reweights leading-order matrix elements.
    #[error(
        "ickkw = {ickkw} matches leading-order samples of different multiplicity; set ickkw = 0"
    )]
    Matching { ickkw: i64 },
    #[error(
        "ickkw = 3 merges samples of events for a shower, and a fixed-order run has none; \
         match the run to a shower, or set ickkw = 0"
    )]
    MergedFixedOrder,
    /// The merging reads scales off its clustering, and its cut has one jet definition.
    #[error("ickkw = 3 chooses the scales and the jets itself, and has no {field} = {value}; set {field} = {only}")]
    OfTheMerging {
        field: &'static str,
        value: String,
        only: &'static str,
    },
    #[error(
        "ickkw = 3 merges at the transverse momentum ptj, which cannot be {0}; set a positive one"
    )]
    NoMergingCut(f64),
    #[error(transparent)]
    Observable(#[from] ObservableError),
}

/// Every [`RunCardRefusal`] of a card.
#[derive(Debug, Error)]
pub struct UnsupportedRunCard(pub Vec<RunCardRefusal>);

impl fmt::Display for UnsupportedRunCard {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the run card has no next-to-leading-order reading:")?;
        for refusal in &self.0 {
            write!(f, "\n  - {refusal}")?;
        }
        Ok(())
    }
}

/// The scales of `rc`, or everything that keeps it from a next-to-leading-order run.
///
/// A factorisation scale is asked for only of a beam that has parton densities. What
/// the cuts may be on the legs of a process is checked where they are compiled
/// ([`RunCardCuts`](super::observable::RunCardCuts)).
pub fn fixed_scales(rc: &RunCard) -> Result<FixedScales, UnsupportedRunCard> {
    let mut refused = Vec::new();
    let mut scale = |field, value: f64| {
        if !(value > 0.0 && value.is_finite()) {
            refused.push(RunCardRefusal::NotAScale { field, value });
        }
    };
    let flag = |name: &str| rc.get(name).is_some_and(|v| v.as_bool());
    let dynamical = |flag, scale, value| RunCardRefusal::DynamicalScale { flag, scale, value };

    let mut per_event = Vec::new();
    if rc.fixed_ren_scale {
        scale("scale", rc.scale);
    } else {
        per_event.push(dynamical("fixed_ren_scale", "renormalisation", "scale"));
    }
    let beams = [
        (
            rc.lpp1,
            "fixed_fac_scale1",
            "dsqrt_q2fact1",
            rc.dsqrt_q2fact1,
        ),
        (
            rc.lpp2,
            "fixed_fac_scale2",
            "dsqrt_q2fact2",
            rc.dsqrt_q2fact2,
        ),
    ];
    let mut missing = Vec::new();
    for (lpp, own_flag, field, value) in beams {
        if lpp == 0 {
            continue;
        }
        if rc.fixed_fac_scale || flag(own_flag) {
            scale(field, value);
        } else {
            missing.push((own_flag, field));
        }
    }
    match missing[..] {
        [] => {}
        [(own_flag, field)] => per_event.push(dynamical(own_flag, "factorisation", field)),
        _ => per_event.push(dynamical(
            "fixed_fac_scale",
            "factorisation",
            "dsqrt_q2fact1 and dsqrt_q2fact2",
        )),
    }
    refused.splice(0..0, per_event);

    let ickkw = rc.int("ickkw");
    if rc.merges_next_to_leading() {
        refused.push(RunCardRefusal::MergedFixedOrder);
    } else if ickkw != 0 {
        refused.push(RunCardRefusal::Matching { ickkw });
    }
    let cuts = parton_cuts(rc);
    if !cuts.is_empty() {
        refused.push(ObservableError::PartonCuts(cuts).into());
    }
    if let Err(error) = JetCuts::from_card(rc) {
        refused.push(ObservableError::Jets(error).into());
    }
    if refused.is_empty() {
        Ok(FixedScales {
            mu_r: rc.scale,
            mu_f: [rc.dsqrt_q2fact1, rc.dsqrt_q2fact2],
        })
    } else {
        Err(UnsupportedRunCard(refused))
    }
}

/// The settings of the merging of `rc`, a card with `ickkw = 3`, or everything that it
/// cannot honour.
///
/// MadGraph sets the scale flags and the jet definition of such a card itself; here a card
/// that says otherwise is refused.
pub fn merging_settings(rc: &RunCard) -> Result<MergingSettings, UnsupportedRunCard> {
    let mut refused = Vec::new();
    let flags = [
        "fixed_ren_scale",
        "fixed_fac_scale",
        "fixed_fac_scale1",
        "fixed_fac_scale2",
    ];
    for field in flags {
        if rc.get(field).is_some_and(|v| v.as_bool()) {
            refused.push(RunCardRefusal::OfTheMerging {
                field,
                value: "True".to_string(),
                only: "False",
            });
        }
    }
    let values = [
        ("dynamical_scale_choice", "-1", -1.0),
        ("scalefact", "1", 1.0),
        ("jetalgo", "1", 1.0),
        ("jetradius", "1", 1.0),
    ];
    for (field, only, wanted) in values {
        let value = rc.float(field);
        if value != wanted {
            refused.push(RunCardRefusal::OfTheMerging {
                field,
                value: value.to_string(),
                only,
            });
        }
    }
    let ptj = rc.float("ptj");
    if !(ptj > 0.0) {
        refused.push(RunCardRefusal::NoMergingCut(ptj));
    }
    let etaj = rc.float("etaj");
    if etaj >= 0.0 {
        refused.push(RunCardRefusal::OfTheMerging {
            field: "etaj",
            value: etaj.to_string(),
            only: "-1",
        });
    }
    let cuts = parton_cuts(rc);
    if !cuts.is_empty() {
        refused.push(ObservableError::PartonCuts(cuts).into());
    }
    if refused.is_empty() {
        Ok(MergingSettings {
            ptj,
            maxjetflavor: rc.int("maxjetflavor"),
            bwcutoff: rc.float("bwcutoff"),
            sudakov: true,
        })
    } else {
        Err(UnsupportedRunCard(refused))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NO_PARTON_CUTS: &str = "0 = ptj\n-1 = etaj\n0 = drjj\n0 = draj\n0 = drjl\n";
    const FIXED: &str = "True = fixed_ren_scale\nTrue = fixed_fac_scale\n80 = scale\n\
                         90 = dsqrt_q2fact1\n100 = dsqrt_q2fact2\n";

    fn read(card: &str) -> Result<FixedScales, String> {
        fixed_scales(&RunCard::parse(card).unwrap()).map_err(|e| e.to_string())
    }

    /// Catches `μR` read from a factorisation-scale field or one beam's scale used for
    /// both: every committed card has the three equal.
    #[test]
    fn the_scales_are_read_from_their_own_fields() {
        let scales = read(&format!("{NO_PARTON_CUTS}{FIXED}")).unwrap();
        assert_eq!(
            scales,
            FixedScales {
                mu_r: 80.0,
                mu_f: [90.0, 100.0]
            }
        );
    }

    /// The default card is refused with both scales and its three cuts on the separation
    /// of partons in one message, each with the value to set, and not for its cuts on
    /// jets. Catches a refusal that stops at the first setting, or a default quietly
    /// replaced.
    #[test]
    fn the_default_card_is_refused_with_every_setting_named() {
        let text = read("").unwrap_err();
        for expected in [
            "fixed_ren_scale = True and scale",
            "fixed_fac_scale = True and dsqrt_q2fact1 and dsqrt_q2fact2",
            "drjj = 0.4 (set 0)",
            "draj = 0.4 (set 0)",
            "drjl = 0.4 (set 0)",
        ] {
            assert!(text.contains(expected), "no {expected:?} in:\n{text}");
        }
        assert!(
            !text.contains("ptj =") && !text.contains("etaj ="),
            "{text}"
        );
    }

    /// A jet definition that is none is refused beside the other settings, and only where
    /// a cut reads it. Catches a value of `jetalgo` quietly taken for a default, and a
    /// rapidity cut on arbitrarily soft jets let through.
    #[test]
    fn jet_definitions_are_checked_where_a_cut_reads_them() {
        let base = "0 = drjj\n0 = draj\n0 = drjl\n";
        let card = |lines: &str| read(&format!("{base}{FIXED}{lines}"));
        assert!(
            card("").is_ok(),
            "the default ptj and etaj are cuts on jets"
        );
        for algorithm in ["1", "0", "-1", "1.0"] {
            assert!(card(&format!("{algorithm} = jetalgo\n")).is_ok());
        }
        let refused = |lines: &str, reason: &str| {
            let text = card(lines).unwrap_err();
            assert!(text.contains(reason), "{lines:?}: {text}");
            assert_eq!(text.matches("\n  - ").count(), 1, "{text}");
        };
        refused("2 = jetalgo\n", "jetalgo = 2 is no jet algorithm");
        refused(
            "0 = jetradius\n",
            "a jet radius is a positive number, not 0",
        );
        refused("0 = ptj\n", "etaj = 5 acts on jets");
        assert!(card("0 = ptj\n-1 = etaj\n2 = jetalgo\n").is_ok());
    }

    /// A factorisation scale is needed by the beams that have densities, and by one of
    /// them alone where the other's is fixed. Catches a per-beam flag that goes unread.
    #[test]
    fn a_factorisation_scale_is_asked_for_where_there_are_densities() {
        let mu_r = "True = fixed_ren_scale\n";
        assert!(read(&format!("{NO_PARTON_CUTS}{mu_r}0 = lpp1\n0 = lpp2\n")).is_ok());
        let one = format!("{NO_PARTON_CUTS}{mu_r}True = fixed_fac_scale1\n");
        let text = read(&one).unwrap_err();
        assert!(text.contains("fixed_fac_scale2 = True and dsqrt_q2fact2"));
        assert!(!text.contains("fact1"), "{text}");
        assert!(read(&format!("{one}True = fixed_fac_scale2\n")).is_ok());
    }

    /// Matching and a scale of zero are refused by name.
    #[test]
    fn matching_and_a_vanishing_scale_are_refused() {
        let text = read(&format!("{NO_PARTON_CUTS}{FIXED}1 = ickkw\n0 = scale\n")).unwrap_err();
        assert!(text.contains("set ickkw = 0"), "{text}");
        assert!(text.contains("scale = 0 GeV"), "{text}");
        let text = read(&format!("{NO_PARTON_CUTS}{FIXED}3 = ickkw\n")).unwrap_err();
        assert!(text.contains("match the run to a shower"), "{text}");
    }

    /// A merged card is read field by field, and refused with every setting the merging
    /// has its own value for. Catches a scale or a jet definition of the card that the run
    /// would silently not have, and the cut of the merging applied as a cut on jets.
    #[test]
    fn a_merged_card_is_read_or_refused_with_every_setting_named() {
        let merged = "3 = ickkw\n12 = ptj\n-1 = etaj\n0 = drjj\n0 = draj\n0 = drjl\n";
        let card = |lines: &str| RunCard::parse(&format!("{merged}{lines}")).unwrap();
        let good = card("1 = jetradius\n7 = bwcutoff\n");
        assert_eq!(
            merging_settings(&good).unwrap(),
            MergingSettings {
                ptj: 12.0,
                maxjetflavor: 4,
                bwcutoff: 7.0,
                sudakov: true
            }
        );
        assert!(JetCuts::from_card(&good).unwrap().is_none());
        let lines = "True = fixed_ren_scale\nTrue = fixed_fac_scale\n3 = dynamical_scale_choice\n\
                     2 = scalefact\n-1 = jetalgo\n0 = ptj\n4 = etaj\n0.4 = drjj\n";
        let text = merging_settings(&card(lines)).unwrap_err().to_string();
        for expected in [
            "fixed_ren_scale = False",
            "fixed_fac_scale = False",
            "dynamical_scale_choice = -1",
            "scalefact = 1",
            "jetalgo = 1",
            "jetradius = 1",
            "etaj = -1",
            "set a positive one",
            "drjj = 0.4 (set 0)",
        ] {
            assert!(text.contains(expected), "no {expected:?} in:\n{text}");
        }
    }
}

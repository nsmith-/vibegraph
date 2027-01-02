//! aMC@NLO's run card, read into a [`RunCard`].
//!
//! MadGraph writes two cards under the one name `run_card.dat`. A process with `[QCD]`
//! gets `RunCardNLO`'s (`banner.py`), which spells the scales, the lepton cuts and the
//! photon isolation its own way, has its own defaults for what a card leaves out, and has
//! none of the leading-order card's cuts on partons. [`NloRunCard::parse`] reads either:
//! the leading-order one exactly as [`RunCard::parse`] does, and aMC@NLO's through the
//! table below.
//!
//! # Telling the two apart
//!
//! A card is aMC@NLO's if it writes at least one name that only aMC@NLO's card has, such
//! as `req_acc_FO` or `muR_ref_fixed`, whatever its value. MadGraph looks for the text
//! `req_acc_FO` alone; every card it writes passes both tests. Names that are in both cards
//! say nothing, so a card with no other name is a leading-order one, and has that card's
//! defaults. A card with names of both is refused: one half of it would be read with the
//! other's meaning.
//!
//! # What becomes of a field
//!
//! Every name of `RunCardNLO` has a [`Use`]: it sets a field of the [`RunCard`], it cannot
//! move the cross section and says why, or it is refused off the value that switches it
//! off. Some can act on a final state with photons only, or on events for a shower only.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::process_defaults::ProcessFacts;
use super::scan::scan_names;
use super::{card_text, Def, ParamValue, RunCard, RunCardError, PARAM_DEFAULTS};
use Use::{Irrelevant, MatchedOnly, Output, Photons, Refused, Same, Translated};

/// What this crate does with a field of aMC@NLO's run card.
#[derive(Clone, Copy)]
enum Use {
    /// Sets the [`RunCard`] field of the same name, which has the same meaning.
    Same,
    /// Sets [`RunCard`] fields of another name or form. The string names them.
    Translated(&'static str),
    /// Cannot move the cross section or an event. The string argues that.
    Irrelevant(&'static str),
    /// Asks for an output beside the cross section that this crate does not write, which a
    /// warning says when a card asks for it.
    Output(&'static str),
    /// Not implemented, and able to change the cross section.
    Refused(&'static str),
    /// Not implemented, and read for events that are matched to a shower only.
    MatchedOnly(&'static str),
    /// Acts on photons of the final state. Refused beside one, unless at the value that
    /// switches it off or, without such a value (`None`), always irrelevant as what it
    /// belongs to is off.
    Photons { off: Option<Def>, why: &'static str },
}

const BUDGET: &str = "how long aMC@NLO integrates, which moves the error of a cross section and \
                      not its value; here --target-rel, --neval and --niter say that";
const LEPTON_DENSITIES: &str = "read for dressed lepton beams only (lpp of 3 or 4), which are \
                                refused";
const ELLIS_SEXTON: &str = "the Ellis-Sexton scale, which the one-loop part and the subtraction \
                            terms both have and their sum does not depend on";
const RUNNING_COUPLINGS: &str = "the scale of model couplings that run by a running.py of the \
                                 model, which no model is loaded with here";
const VARIATIONS: &str = "how far the scales are varied by reweighting; the central weight is at \
                          the card's own scales";
const DERIVED: &str = "a system parameter, which MadGraph sets from the pt_min_pdg family of \
                       fields whatever a card writes";
const FO_LHE: &str = "how the fixed-order analysis FO_analysis_format = LHE writes its events; \
                      no such analysis is run here";
const ISOLATION: &str = "of the photon isolation, which ptgmin = 0 switches off";

/// Every name of `RunCardNLO.default_setup` at MadGraph 3.7.1, with its default and its use.
/// The last entries are not in it: a legacy spelling and this crate's own keys.
#[rustfmt::skip]
static FIELDS: &[(&str, Def, Use)] = &[
    // ── the run and its budget ───────────────────────────────────────────
    ("run_tag", Def::S("tag_1"), Same),
    ("nevents", Def::I(10000), Same),
    ("req_acc", Def::F(-1.0), Irrelevant(BUDGET)),
    ("nevt_job", Def::I(-1), Irrelevant("how events are split between batch jobs")),
    ("time_of_flight", Def::F(-1.0), Same),
    ("event_norm", Def::S("average"), Translated("event_norm, which has no bias")),
    ("req_acc_fo", Def::F(0.01), Irrelevant(BUDGET)),
    ("npoints_fo_grid", Def::I(5000), Irrelevant(BUDGET)),
    ("niters_fo_grid", Def::I(4), Irrelevant(BUDGET)),
    ("npoints_fo", Def::I(10000), Irrelevant(BUDGET)),
    ("niters_fo", Def::I(6), Irrelevant(BUDGET)),
    ("iseed", Def::I(0), Same),
    // ── beams and densities ──────────────────────────────────────────────
    ("lpp1", Def::I(1), Same),
    ("lpp2", Def::I(1), Same),
    ("ebeam1", Def::F(6500.0), Same),
    ("ebeam2", Def::F(6500.0), Same),
    ("nb_proton1", Def::I(1), Same),
    ("nb_proton2", Def::I(1), Same),
    ("nb_neutron1", Def::I(0), Same),
    ("nb_neutron2", Def::I(0), Same),
    ("mass_ion1", Def::F(-1.0), Same),
    ("mass_ion2", Def::F(-1.0), Same),
    ("pdlabel", Def::S("nn23nlo"), Same),
    ("lhaid", Def::O("244600"), Translated("lhaid, from the first of the list; the others are for reweighting")),
    ("pdfscheme", Def::I(0), Refused("only densities in the MSbar scheme (0) are implemented")),
    ("lhapdfsetname", Def::O("['internal_use_only']"), Irrelevant("a system parameter: the name that MadGraph finds for lhaid")),
    ("photons_from_lepton", Def::B(true), Irrelevant(LEPTON_DENSITIES)),
    ("has_bstrahl", Def::B(false), Irrelevant(LEPTON_DENSITIES)),
    ("alphascheme", Def::I(0), Irrelevant(LEPTON_DENSITIES)),
    ("nlep_run", Def::I(-1), Irrelevant(LEPTON_DENSITIES)),
    ("nupq_run", Def::I(-1), Irrelevant(LEPTON_DENSITIES)),
    ("ndnq_run", Def::I(-1), Irrelevant(LEPTON_DENSITIES)),
    ("w_run", Def::I(1), Irrelevant(LEPTON_DENSITIES)),
    // ── the shower ───────────────────────────────────────────────────────
    ("parton_shower", Def::S("HERWIG6"), Translated("the choice between a fixed-order and a matched run (NloRunCard::parton_shower)")),
    ("shower_scale_factor", Def::F(1.0), MatchedOnly("the starting scale of the shower is not multiplied by a factor here")),
    ("mcatnlo_delta", Def::B(false), MatchedOnly("MC@NLO-Delta matching is not implemented")),
    ("folding", Def::O("1, 1, 1"), Same),
    ("flavour_bias", Def::O("5, 1"), MatchedOnly("events are not biased by flavour")),
    // ── scales ───────────────────────────────────────────────────────────
    ("fixed_ren_scale", Def::B(false), Same),
    ("fixed_fac_scale", Def::B(false), Same),
    ("fixed_extra_scale", Def::B(true), Irrelevant(RUNNING_COUPLINGS)),
    ("mur_ref_fixed", Def::F(91.118), Translated("scale, times mur_over_ref")),
    ("muf_ref_fixed", Def::F(91.118), Translated("dsqrt_q2fact1 and dsqrt_q2fact2, times muf_over_ref")),
    ("muf1_ref_fixed", Def::F(-1.0), Translated("dsqrt_q2fact1; -1 is muf_ref_fixed")),
    ("muf2_ref_fixed", Def::F(-1.0), Translated("dsqrt_q2fact2; -1 is muf_ref_fixed")),
    ("mue_ref_fixed", Def::F(91.118), Irrelevant(RUNNING_COUPLINGS)),
    ("dynamical_scale_choice", Def::O("-1"), Translated("dynamical_scale_choice, from the first of the list; the others are for reweighting")),
    ("fixed_qes_scale", Def::B(false), Irrelevant(ELLIS_SEXTON)),
    ("qes_ref_fixed", Def::F(-1.0), Irrelevant(ELLIS_SEXTON)),
    ("mur_over_ref", Def::F(1.0), Translated("scale, times mur_ref_fixed")),
    ("muf_over_ref", Def::F(1.0), Translated("dsqrt_q2fact1 and dsqrt_q2fact2, times muf_ref_fixed")),
    ("muf1_over_ref", Def::F(-1.0), Translated("dsqrt_q2fact1; -1 is muf_over_ref")),
    ("muf2_over_ref", Def::F(-1.0), Translated("dsqrt_q2fact2; -1 is muf_over_ref")),
    ("mue_over_ref", Def::F(1.0), Irrelevant(RUNNING_COUPLINGS)),
    ("qes_over_ref", Def::F(-1.0), Irrelevant(ELLIS_SEXTON)),
    // ── reweighting ──────────────────────────────────────────────────────
    ("reweight_scale", Def::O("True"), Output("the weights of other scales")),
    ("rw_rscale_down", Def::F(-1.0), Irrelevant(VARIATIONS)),
    ("rw_rscale_up", Def::F(-1.0), Irrelevant(VARIATIONS)),
    ("rw_fscale_down", Def::F(-1.0), Irrelevant(VARIATIONS)),
    ("rw_fscale_up", Def::F(-1.0), Irrelevant(VARIATIONS)),
    ("rw_rscale", Def::O("1.0, 2.0, 0.5"), Irrelevant(VARIATIONS)),
    ("rw_fscale", Def::O("1.0, 2.0, 0.5"), Irrelevant(VARIATIONS)),
    ("reweight_pdf", Def::O("False"), Output("the weights of other parton densities")),
    ("pdf_set_min", Def::I(244601), Irrelevant("a legacy range of error members for reweight_pdf")),
    ("pdf_set_max", Def::I(244700), Irrelevant("a legacy range of error members for reweight_pdf")),
    ("store_rwgt_info", Def::B(false), Output("the record for reweighting an event file later")),
    ("systematics_program", Def::S("none"), Output("the weights of a systematics program")),
    ("systematics_arguments", Def::O("['']"), Irrelevant("what systematics_program is given")),
    ("pineappl", Def::B(false), Output("a PineAPPL grid")),
    // ── merging ──────────────────────────────────────────────────────────
    ("ickkw", Def::I(0), Translated("ickkw, which is 0 or 3")),
    ("bwcutoff", Def::F(15.0), Same),
    // ── cuts ─────────────────────────────────────────────────────────────
    ("jetalgo", Def::F(1.0), Same),
    ("jetradius", Def::F(0.7), Same),
    ("ptj", Def::F(10.0), Same),
    ("etaj", Def::F(-1.0), Same),
    ("maxjetflavor", Def::I(4), Same),
    ("ptl", Def::F(0.0), Same),
    ("etal", Def::F(-1.0), Translated("etal, off at 0 as well")),
    ("drll", Def::F(0.0), Translated("drll, where the two act on the same pairs")),
    ("drll_sf", Def::F(0.0), Translated("drll, where the two act on the same pairs")),
    ("mll", Def::F(0.0), Translated("mmll, with mll_sf")),
    ("mll_sf", Def::F(30.0), Translated("mmll, with mll")),
    ("gamma_is_j", Def::B(true), Photons {
        off: Some(Def::B(false)),
        why: "photons are not clustered into jets; set gamma_is_j = False",
    }),
    ("rphreco", Def::F(0.1), Photons {
        off: Some(Def::F(0.0)),
        why: "photons are not recombined with fermions; set Rphreco = 0",
    }),
    ("etaphreco", Def::F(-1.0), Photons { off: None, why: "of the recombination, which Rphreco = 0 switches off" }),
    ("lepphreco", Def::B(true), Photons { off: None, why: "of the recombination, which Rphreco = 0 switches off" }),
    ("quarkphreco", Def::B(true), Photons { off: None, why: "of the recombination, which Rphreco = 0 switches off" }),
    ("ptgmin", Def::F(20.0), Photons {
        off: Some(Def::F(0.0)),
        why: "photon isolation is not implemented; set ptgmin = 0",
    }),
    ("etagamma", Def::F(-1.0), Photons { off: None, why: ISOLATION }),
    ("r0gamma", Def::F(0.4), Photons { off: None, why: ISOLATION }),
    ("xn", Def::F(1.0), Photons { off: None, why: ISOLATION }),
    ("epsgamma", Def::F(1.0), Photons { off: None, why: ISOLATION }),
    ("isoem", Def::B(true), Photons { off: None, why: ISOLATION }),
    ("pt_min_pdg", Def::O(""), Same),
    ("pt_max_pdg", Def::O(""), Same),
    ("mxx_min_pdg", Def::O(""), Same),
    ("mxx_only_part_antipart", Def::O("{'default': False}"), Same),
    ("pdg_cut", Def::O("0"), Irrelevant(DERIVED)),
    ("ptmin4pdg", Def::O("0.0"), Irrelevant(DERIVED)),
    ("ptmax4pdg", Def::O("-1.0"), Irrelevant(DERIVED)),
    ("mxxmin4pdg", Def::O("0.0"), Irrelevant(DERIVED)),
    ("mxxpart_antipart", Def::O("False"), Irrelevant(DERIVED)),
    ("custom_fcts", Def::O(""), Refused(
        "user code that replaces MadGraph's own, its cuts among it, is not read",
    )),
    // ── output ───────────────────────────────────────────────────────────
    ("lhe_version", Def::I(3), Translated("lhe_version")),
    ("fo_lhe_weight_ratio", Def::F(1e-3), Irrelevant(FO_LHE)),
    ("fo_lhe_postprocessing", Def::O("['grouping', 'random']"), Irrelevant(FO_LHE)),
    // ── not in RunCardNLO ────────────────────────────────────────────────
    ("iappl", Def::I(0), Output("an APPLgrid grid, the predecessor of pineappl")),
    ("folding_over_legs", Def::B(false), Same),
    ("s_event_start", Def::S("radiation"), Same),
];

/// What becomes of every name that aMC@NLO's card may carry: the name, one of `same`,
/// `translated`, `irrelevant`, `output`, `refused`, `refused_for_events` and
/// `acts_on_photons`, and the field it sets or the reason (empty for `same`).
pub fn fields() -> impl Iterator<Item = (&'static str, &'static str, &'static str)> {
    FIELDS.iter().map(|&(name, _, r#use)| {
        let (what, why) = match r#use {
            Same => ("same", ""),
            Translated(to) => ("translated", to),
            Irrelevant(why) => ("irrelevant", why),
            Output(what) => ("output", what),
            Refused(why) => ("refused", why),
            MatchedOnly(why) => ("refused_for_events", why),
            Photons { why, .. } => ("acts_on_photons", why),
        };
        (name, what, why)
    })
}

/// The cuts that are on by default in MadGraph's leading-order card and that aMC@NLO's has
/// no name for, switched off.
const NO_COUNTERPART: &[(&str, Def)] = &[
    ("drjj", Def::F(0.0)),
    ("drjl", Def::F(0.0)),
    ("draj", Def::F(0.0)),
    ("draa", Def::F(0.0)),
    ("dral", Def::F(0.0)),
    ("pta", Def::F(0.0)),
    ("etaa", Def::F(-1.0)),
];

/// What aMC@NLO's card has in place of a leading-order name.
const INSTEAD: &[(&str, &str)] = &[
    ("scale", "muR_ref_fixed"),
    ("dsqrt_q2fact1", "muF_ref_fixed"),
    ("dsqrt_q2fact2", "muF_ref_fixed"),
    ("fixed_fac_scale1", "fixed_fac_scale"),
    ("fixed_fac_scale2", "fixed_fac_scale"),
    ("scalefact", "muR_over_ref and muF_over_ref"),
    ("mmll", "mll_sf"),
    ("pta", "ptgmin"),
    ("etaa", "etagamma"),
    ("use_syst", "reweight_scale and reweight_PDF"),
];

/// A field of aMC@NLO's card that a run cannot honour.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
#[error("{name} = {value}: {why}")]
pub struct NloFieldRefusal {
    pub name: &'static str,
    /// As a card spells it.
    pub value: String,
    pub why: String,
}

/// Which of MadGraph's two run cards a card is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardFormat {
    /// The one of a leading-order process, `RunCardLO`.
    LeadingOrder,
    /// The one of a process with `[QCD]`, `RunCardNLO`.
    AmcAtNlo,
}

/// The run card of a next-to-leading-order process, in either format.
#[derive(Clone, Debug)]
pub struct NloRunCard {
    /// The settings, whichever card they were read from.
    pub card: RunCard,
    pub format: CardFormat,
    /// `parton_shower` as the card writes it, `None` for a card without the line: what
    /// aMC@NLO's default is says nothing of what the card asks for.
    pub parton_shower: Option<String>,
    /// What was changed or left undone, one sentence each, for the reader of the card.
    pub warnings: Vec<String>,
    for_events: Vec<NloFieldRefusal>,
}

impl NloRunCard {
    /// A leading-order card, which asks for no shower.
    pub fn of_leading_order(card: RunCard) -> Self {
        NloRunCard {
            card,
            format: CardFormat::LeadingOrder,
            parton_shower: None,
            warnings: Vec::new(),
            for_events: Vec::new(),
        }
    }

    /// Read a card of either format. `facts` are asked for only of aMC@NLO's: what several
    /// of its fields do depends on which leptons, photons and coloured particles are in the
    /// final state.
    ///
    /// # Errors
    ///
    /// What [`RunCard::parse`] refuses; of aMC@NLO's card, a name it does not have, and
    /// every setting that is not implemented and could move the cross section.
    pub fn parse<E: From<RunCardError>>(
        text: &str,
        facts: impl FnOnce() -> Result<ProcessFacts, E>,
    ) -> Result<Self, E> {
        if !is_amcatnlo(text) {
            return Ok(Self::of_leading_order(RunCard::parse(text)?));
        }
        let fields = Fields::read(text)?;
        Ok(fields.resolve(&facts()?)?)
    }

    /// [`parse`](Self::parse) the file `path`.
    pub fn parse_file<E: From<RunCardError>>(
        path: &Path,
        facts: impl FnOnce() -> Result<ProcessFacts, E>,
    ) -> Result<Self, E> {
        let text = std::fs::read_to_string(path).map_err(|source| RunCardError::Io {
            path: path.display().to_string(),
            source,
        })?;
        Self::parse(&text, facts)
    }

    /// Refuse what only the events of a matched run would need: a fixed-order cross section
    /// is the same whatever these fields say, as aMC@NLO's is.
    pub fn refuse_for_events(&self) -> Result<(), RunCardError> {
        if self.for_events.is_empty() {
            return Ok(());
        }
        Err(RunCardError::NloFields(self.for_events.clone()))
    }

    /// How the names of a message about [`card`](Self::card) read in this format, where
    /// they differ.
    pub fn spelling(&self) -> Option<&'static str> {
        (self.format == CardFormat::AmcAtNlo).then_some(
            "the card is aMC@NLO's, which spells scale muR_ref_fixed, dsqrt_q2fact1 and \
             dsqrt_q2fact2 muF_ref_fixed, mmll mll_sf, and scalefact muR_over_ref and \
             muF_over_ref",
        )
    }
}

fn leading_order_name(name: &str) -> Option<&'static str> {
    super::canonical_name(name)
}

/// Whether `text` writes a name that only aMC@NLO's card has.
fn is_amcatnlo(text: &str) -> bool {
    text.lines()
        .filter_map(super::split_line)
        .any(|(_, name)| field(name).is_some() && leading_order_name(name).is_none())
}

fn field(name: &str) -> Option<&'static (&'static str, Def, Use)> {
    FIELDS.iter().find(|(n, ..)| n.eq_ignore_ascii_case(name))
}

/// The entries of a list as MadGraph writes one: separated by commas or blanks, in brackets
/// or without.
fn entries(list: &str) -> impl Iterator<Item = &str> {
    list.trim_matches(['[', ']', ' '])
        .split([',', ' ', '\t'])
        .filter(|word| !word.is_empty())
}

/// The fields of an aMC@NLO card by name, every one of [`FIELDS`].
struct Fields {
    values: BTreeMap<String, ParamValue>,
    written: BTreeSet<String>,
}

impl Fields {
    fn read(text: &str) -> Result<Self, RunCardError> {
        let defaults: Vec<(&'static str, Def)> = FIELDS.iter().map(|&(n, d, _)| (n, d)).collect();
        let mut scanned = scan_names(text, &defaults);
        // `auto` in place of a list is MadGraph's spelling of its default.
        for (name, default) in &defaults {
            let value = scanned.values.get_mut(*name).expect("scanned over them");
            if matches!(value, ParamValue::Opaque(v) if v.eq_ignore_ascii_case("auto")) {
                *value = default.to_value();
            }
        }
        let foreign: Vec<String> = (scanned.unknown.iter())
            .filter_map(|key| {
                let name = leading_order_name(&key.name).filter(|_| field(&key.name).is_none())?;
                let instead = INSTEAD.iter().find(|(n, _)| *n == name);
                Some(match instead {
                    Some((_, own)) => format!("{name} (line {}), which is {own} there", key.line),
                    None => format!("{name} (line {}), which has no counterpart there", key.line),
                })
            })
            .collect();
        if !foreign.is_empty() {
            return Err(RunCardError::LeadingOrderNames(foreign));
        }
        if let Some(error) = scanned.first_error {
            return Err(error);
        }
        Ok(Fields {
            values: scanned.values,
            written: scanned.written,
        })
    }

    fn value(&self, name: &str) -> &ParamValue {
        &self.values[name]
    }

    fn float(&self, name: &str) -> f64 {
        self.value(name).as_f64()
    }

    fn flag(&self, name: &str) -> bool {
        self.value(name).as_bool()
    }

    /// The first entry of a list of numbers.
    fn first(&self, name: &str) -> Result<i64, NloFieldRefusal> {
        let first = entries(self.value(name).as_str()).next();
        (first.and_then(super::parse_i64))
            .ok_or_else(|| self.refusal(name, "not a list of whole numbers"))
    }

    fn refusal(&self, name: &str, why: impl Into<String>) -> NloFieldRefusal {
        let (name, ..) = field(name).expect("a field of the card");
        NloFieldRefusal {
            name,
            value: card_text(self.value(name)),
            why: why.into(),
        }
    }

    /// Whether the card asks for the output `name`, on a line of its own.
    fn asks_for(&self, name: &str) -> bool {
        self.written.contains(name)
            && match self.value(name) {
                ParamValue::Bool(on) => *on,
                ParamValue::Int(n) => *n != 0,
                ParamValue::Str(program) => !program.eq_ignore_ascii_case("none"),
                ParamValue::Opaque(list) => {
                    entries(list).any(|e| super::parse_fortran_bool(e) == Some(true))
                }
                ParamValue::Float(_) => unreachable!("no output is asked for by a real number"),
            }
    }

    /// The edits of `RunCardNLO.check_validity` for `ickkw = 3`, each with the sentence that
    /// MadGraph logs.
    fn merge_consistently(&mut self, warnings: &mut Vec<String>) {
        let wanted = [
            ("fixed_ren_scale", ParamValue::Bool(false)),
            ("fixed_fac_scale", ParamValue::Bool(false)),
            ("dynamical_scale_choice", ParamValue::Opaque("-1".into())),
            ("jetradius", ParamValue::Float(1.0)),
            ("jetalgo", ParamValue::Float(1.0)),
        ];
        for (name, value) in wanted {
            let same = match (&value, self.value(name)) {
                (ParamValue::Opaque(_), ParamValue::Opaque(list)) => entries(list).eq(["-1"]),
                (value, own) => value == own,
            };
            if same {
                continue;
            }
            warnings.push(format!(
                "ickkw = 3: {name} = {} set to {}, as MadGraph does",
                card_text(self.value(name)),
                card_text(&value)
            ));
            self.values.insert(name.to_string(), value);
        }
    }

    fn resolve(mut self, facts: &ProcessFacts) -> Result<NloRunCard, RunCardError> {
        let mut warnings = Vec::new();
        let mut refused = Vec::new();
        let merges = self.value("ickkw").as_i64() == 3;
        if merges {
            self.merge_consistently(&mut warnings);
        }
        let outgoing = Outgoing::of(facts);

        let mut out: BTreeMap<String, ParamValue> = (PARAM_DEFAULTS.iter())
            .chain(NO_COUNTERPART)
            .map(|(name, default)| (name.to_string(), default.to_value()))
            .collect();
        let mut for_events = Vec::new();
        for &(name, default, r#use) in FIELDS {
            let value = self.value(name);
            let moved = *value != default.to_value();
            match r#use {
                Same => {
                    out.insert(name.to_string(), value.clone());
                }
                Translated(_) | Irrelevant(_) => {}
                Output(what) if self.asks_for(name) => warnings.push(format!(
                    "{name} = {}: {what} will not be written",
                    card_text(value)
                )),
                Output(_) => {}
                Refused(why) if moved => refused.push(self.refusal(name, why)),
                MatchedOnly(why) if moved => for_events.push(self.refusal(name, why)),
                Refused(_) | MatchedOnly(_) => {}
                Photons { off, why } => {
                    let acts = off.is_some_and(|off| *value != off.to_value());
                    if acts && outgoing.photons {
                        refused.push(self.refusal(name, why));
                    }
                }
            }
        }
        for name in ["pt_min_pdg", "pt_max_pdg", "mxx_min_pdg"] {
            if let Some(code) = outgoing.coloured_code_in(self.value(name).as_str()) {
                let why = format!("the cut would act on the parton {code}, and none does here");
                refused.push(self.refusal(name, why));
            }
        }

        let mut set = |name: &str, value: ParamValue| {
            out.insert(name.to_string(), value);
        };
        if self
            .value("event_norm")
            .as_str()
            .eq_ignore_ascii_case("bias")
        {
            refused.push(self.refusal("event_norm", "events are not biased"));
        } else {
            set("event_norm", self.value("event_norm").clone());
        }
        match self.value("ickkw").as_i64() {
            ickkw @ (0 | 3) => set("ickkw", ParamValue::Int(ickkw)),
            -1 => refused.push(self.refusal("ickkw", "the jet veto at NNLL is not implemented")),
            4 => refused.push(self.refusal("ickkw", "UNLOPS merging is not implemented")),
            _ => refused.push(self.refusal("ickkw", "not one of 0 and 3 (FxFx merging)")),
        }
        for name in ["lhaid", "dynamical_scale_choice"] {
            match self.first(name) {
                Ok(first) => set(name, ParamValue::Int(first)),
                Err(e) => refused.push(e),
            }
        }
        for (name, value) in self.scales(&mut refused) {
            set(name, ParamValue::Float(value));
        }
        let etal = self.float("etal");
        set(
            "etal",
            ParamValue::Float(if etal > 0.0 { etal } else { -1.0 }),
        );
        match self.pair_cuts(&outgoing) {
            Ok([drll, mmll]) => {
                set("drll", ParamValue::Float(drll));
                set("mmll", ParamValue::Float(mmll));
            }
            Err(more) => refused.extend(more),
        }
        set("lhe_version", ParamValue::Float(self.float("lhe_version")));
        set("use_syst", ParamValue::Bool(false));
        if !refused.is_empty() {
            return Err(RunCardError::NloFields(refused));
        }

        let mut card = RunCard::from_values(out)?;
        card.written = (FIELDS.iter())
            .filter(|(name, _, r#use)| matches!(r#use, Same) && self.written.contains(*name))
            .map(|(name, ..)| name.to_string())
            .collect();
        let shower = self.written.contains("parton_shower");
        Ok(NloRunCard {
            card,
            format: CardFormat::AmcAtNlo,
            parton_shower: shower.then(|| self.value("parton_shower").as_str().to_string()),
            warnings,
            for_events,
        })
    }

    /// The fixed scales (`setscales.f`: each is its reference times its ratio), and a refusal
    /// of a ratio that would multiply a scale chosen per event.
    fn scales(&self, refused: &mut Vec<NloFieldRefusal>) -> [(&'static str, f64); 3] {
        let of_beam = |own: &'static str, both: &'static str| {
            let name = if self.float(own) == -1.0 { both } else { own };
            (name, self.float(name))
        };
        let ratios = [
            (
                "fixed_ren_scale",
                ("mur_over_ref", self.float("mur_over_ref")),
            ),
            ("fixed_fac_scale", of_beam("muf1_over_ref", "muf_over_ref")),
            ("fixed_fac_scale", of_beam("muf2_over_ref", "muf_over_ref")),
        ];
        for (n, &(fixed, (name, ratio))) in ratios.iter().enumerate() {
            let seen = ratios[..n].iter().any(|(_, (other, _))| *other == name);
            if ratio != 1.0 && !self.flag(fixed) && !seen {
                let why = format!(
                    "a scale that is chosen per event is not multiplied by a factor; set {name} \
                     = 1, or {fixed} = True"
                );
                refused.push(self.refusal(name, why));
            }
        }
        let [mur, muf1, muf2] = ratios.map(|(_, (_, ratio))| ratio);
        [
            ("scale", mur * self.float("mur_ref_fixed")),
            (
                "dsqrt_q2fact1",
                muf1 * of_beam("muf1_ref_fixed", "muf_ref_fixed").1,
            ),
            (
                "dsqrt_q2fact2",
                muf2 * of_beam("muf2_ref_fixed", "muf_ref_fixed").1,
            ),
        ]
    }

    /// `drll` and `mmll` of a [`RunCard`] for the four cuts on lepton pairs here.
    ///
    /// The cuts act on other pairs (`passcuts_leptons` of aMC@NLO's `cuts.f` against
    /// MadEvent's): here `drll` and `mll` on every pair of opposite charge, `drll_sf` and
    /// `mll_sf` on those of one flavour; there `mmll` on those of one flavour, and `drll` on
    /// every pair. They say the same thing for the pairs the final states have, or are
    /// refused.
    fn pair_cuts(&self, outgoing: &Outgoing) -> Result<[f64; 2], Vec<NloFieldRefusal>> {
        let positive = |name: &str| self.float(name).max(0.0);
        let (drll, mll) = (positive("drll"), positive("mll"));
        let mut refused = Vec::new();

        let same_flavour = drll.max(positive("drll_sf"));
        let wanted: Vec<f64> = [
            (outgoing.same_flavour, same_flavour),
            (outgoing.other_flavour, drll),
            (outgoing.same_charge, 0.0),
        ]
        .into_iter()
        .filter_map(|(has, wanted)| has.then_some(wanted))
        .collect();
        let distance = wanted.first().copied().unwrap_or(0.0);
        if wanted.iter().any(|&w| w != distance) {
            let name = if positive("drll_sf") > drll {
                "drll_sf"
            } else {
                "drll"
            };
            refused.push(self.refusal(
                name,
                "a final state has lepton pairs that the cut acts on and others that it does \
                 not, and the distance cut here acts on every pair",
            ));
        }
        if outgoing.other_flavour && mll > 0.0 {
            refused.push(self.refusal(
                "mll",
                "a final state has a lepton pair of opposite charge and two flavours, and the \
                 mass cut here acts on pairs of one flavour; mll_sf does that",
            ));
        }
        let mass = if outgoing.same_flavour {
            mll.max(positive("mll_sf"))
        } else {
            0.0
        };
        if refused.is_empty() {
            Ok([distance, mass])
        } else {
            Err(refused)
        }
    }
}

/// What of the final states of a process a cut can act on.
#[derive(Debug, Default)]
struct Outgoing {
    photons: bool,
    /// Some final state has a pair of charged leptons of opposite charge and one flavour;
    /// of opposite charge and two flavours; of the same charge.
    same_flavour: bool,
    other_flavour: bool,
    same_charge: bool,
    coloured: BTreeSet<i64>,
}

impl Outgoing {
    fn of(facts: &ProcessFacts) -> Self {
        let mut found = Self::default();
        for legs in &facts.core_legs {
            let legs = legs.get(2..).unwrap_or_default();
            found.photons |= legs.contains(&22);
            let coloured = |pdg: &&i64| facts.coloured_pdgs.contains(&pdg.abs());
            found
                .coloured
                .extend(legs.iter().filter(coloured).map(|pdg| pdg.abs()));
            let leptons: Vec<i64> = (legs.iter().copied())
                .filter(|pdg| matches!(pdg.abs(), 11 | 13 | 15))
                .collect();
            for (n, a) in leptons.iter().enumerate() {
                for b in &leptons[n + 1..] {
                    found.same_charge |= a.signum() == b.signum();
                    found.same_flavour |= *a == -b;
                    found.other_flavour |= a.signum() != b.signum() && *a != -b;
                }
            }
        }
        found
    }

    /// A PDG code of the cut `dict`, `{6: 100}`, that is a coloured particle here.
    fn coloured_code_in(&self, dict: &str) -> Option<i64> {
        dict.trim_matches(['{', '}', ' '])
            .split(',')
            .filter_map(|entry| entry.split_once(':')?.0.trim().parse().ok())
            .find(|code: &i64| self.coloured.contains(&code.abs()))
    }
}

#[cfg(test)]
#[path = "amcatnlo_tests.rs"]
mod tests;

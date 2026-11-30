//! The per-event rules of the banked MLM replay (`validate_mlm_records`), kept
//! here so they are pinned on hand-built records in the hermetic layer:
//!
//! * comparing a rebuilt `<mgrwt>` record with MadEvent's at the digits
//!   `E15.8` prints ([`record_fields`]);
//! * choosing among an event's candidate configurations ([`best_candidate`]);
//! * replaying the run card's cuts on the written events, and tightening one
//!   cut at a time so each cut is seen rejecting events ([`tightened_cuts`],
//!   [`CutReplay`]).

use std::collections::HashMap;

use crate::cuts::{CutError, Cuts, ExternalLeg};
use crate::helas::repr::lorentz::LorentzVector;
use crate::lhef::record::{LheEvent, STATUS_INCOMING, STATUS_OUTGOING};
use crate::runcard::{RunCard, RunCardError};
use crate::systematics::record::LoRecord;

/// The difference of two values printed at `E15.8`, in units of the last
/// printed digit of the larger: zero when they are equal, one when they are
/// adjacent printed values.
pub fn printed_units(a: f64, b: f64) -> f64 {
    if a == b {
        return 0.0;
    }
    let scale = a.abs().max(b.abs());
    let unit = 10f64.powi(scale.log10().floor() as i32 - 7);
    (a - b).abs() / unit
}

/// Whether two values printed at `E15.8` are equal or one unit of the last
/// digit apart.
pub fn within_one_unit(a: f64, b: f64) -> bool {
    printed_units(a, b) <= 1.0 + 1e-6
}

/// `|a − b| / max(|a|, |b|)`, zero when the two are equal.
pub fn relative(a: f64, b: f64) -> f64 {
    if a == b {
        0.0
    } else {
        (a - b).abs() / a.abs().max(b.abs())
    }
}

/// How far one field of a rebuilt record is from MadEvent's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Deviation {
    /// The worst difference over the field's values in units of the last
    /// printed digit ([`printed_units`]); infinite where a count, a code or
    /// the beam order differs.
    pub units: f64,
    /// The worst relative difference over the field's values; infinite
    /// where `units` is.
    pub relative: f64,
}

impl Deviation {
    const EXACT: Deviation = Deviation {
        units: 0.0,
        relative: 0.0,
    };
    const STRUCTURAL: Deviation = Deviation {
        units: f64::INFINITY,
        relative: f64::INFINITY,
    };

    fn of(pairs: impl IntoIterator<Item = (f64, f64)>) -> Self {
        pairs
            .into_iter()
            .fold(Deviation::EXACT, |worst, (a, b)| Deviation {
                units: worst.units.max(printed_units(a, b)),
                relative: worst.relative.max(relative(a, b)),
            })
    }

    fn same(equal: bool) -> Self {
        if equal {
            Deviation::EXACT
        } else {
            Deviation::STRUCTURAL
        }
    }

    /// Whether the field agrees to within `units` of the last printed digit.
    pub fn within(&self, units: f64) -> bool {
        self.units <= units * (1.0 + 1e-6)
    }
}

/// Each compared field of a rebuilt record (`ours`, as written) against
/// MadEvent's (`theirs`), in a fixed order, with how far it is off.
/// `<totfact>` is not among them; it is compared relatively.
pub fn record_deviations(ours: &LoRecord, theirs: &LoRecord) -> Vec<(&'static str, Deviation)> {
    let power = |r: &LoRecord| i64::from(r.n_qcd) - r.emission_scales.len() as i64;
    let chain = |beam: usize, field: usize| {
        let (a, b) = (&ours.beams[beam].entries, &theirs.beams[beam].entries);
        if a.len() != b.len() {
            return Deviation::STRUCTURAL;
        }
        match field {
            0 => Deviation::same(a.iter().zip(b).all(|(p, q)| p.0 == q.0)),
            1 => Deviation::of(a.iter().zip(b).map(|(p, q)| (p.1, q.1))),
            _ => Deviation::of(a.iter().zip(b).map(|(p, q)| (p.2, q.2))),
        }
    };
    let emissions = if ours.emission_scales.len() == theirs.emission_scales.len() {
        Deviation::of(
            ours.emission_scales
                .iter()
                .copied()
                .zip(theirs.emission_scales.iter().copied()),
        )
    } else {
        Deviation::STRUCTURAL
    };
    vec![
        (
            "<rscale> power",
            Deviation::same(power(ours) == power(theirs)),
        ),
        ("<rscale> scale", Deviation::of([(ours.mu_r, theirs.mu_r)])),
        ("<asrwt> count and scales", emissions),
        (
            "<pdfrwt> beam labels in order",
            Deviation::same(ours.beam_order == theirs.beam_order),
        ),
        ("<pdfrwt beam=1> count and codes", chain(0, 0)),
        ("<pdfrwt beam=1> x", chain(0, 1)),
        ("<pdfrwt beam=1> q", chain(0, 2)),
        ("<pdfrwt beam=2> count and codes", chain(1, 0)),
        ("<pdfrwt beam=2> x", chain(1, 1)),
        ("<pdfrwt beam=2> q", chain(1, 2)),
    ]
}

/// [`record_deviations`] read at one unit of the last printed digit: whether
/// each field agrees.
pub fn record_fields(ours: &LoRecord, theirs: &LoRecord) -> Vec<(&'static str, bool)> {
    record_deviations(ours, theirs)
        .into_iter()
        .map(|(f, d)| (f, d.within(1.0)))
        .collect()
}

/// One candidate configuration's rebuilt record against MadEvent's.
#[derive(Clone, Debug, PartialEq)]
pub struct Candidate {
    /// [`record_deviations`] of the candidate's record, as written.
    pub deviations: Vec<(&'static str, Deviation)>,
    /// Per field, whether it agrees within the tolerance it was compared at.
    pub fields: Vec<(&'static str, bool)>,
    /// `<totfact>`'s relative deviation from MadEvent's.
    pub totfact: f64,
}

impl Candidate {
    /// Compare `ours`, the candidate's full-precision record, with `theirs`,
    /// a printed field agreeing within `units` of its last digit.
    pub fn compare(ours: &LoRecord, theirs: &LoRecord, units: f64) -> Self {
        let deviations = record_deviations(&ours.as_written(), theirs);
        Candidate {
            fields: deviations
                .iter()
                .map(|(f, d)| (*f, d.within(units)))
                .collect(),
            deviations,
            totfact: relative(ours.tot_fact, theirs.tot_fact),
        }
    }

    /// How many fields agree.
    pub fn agreeing(&self) -> usize {
        self.fields.iter().filter(|(_, ok)| *ok).count()
    }
}

/// The candidate an event is judged on: the one with the most agreeing
/// fields, then the smallest `<totfact>` deviation, then the first. MadEvent
/// clustered the event in one configuration; the header leaves several able
/// to reproduce it, and a field is right when the configuration MadEvent used
/// reproduces it, not when every configuration that could have does.
pub fn best_candidate(candidates: &[Candidate]) -> Option<usize> {
    let mut best: Option<usize> = None;
    for (k, c) in candidates.iter().enumerate() {
        let better = match best {
            None => true,
            Some(b) => {
                let held = &candidates[b];
                c.agreeing() > held.agreeing()
                    || (c.agreeing() == held.agreeing() && c.totfact < held.totfact)
            }
        };
        if better {
            best = Some(k);
        }
    }
    best
}

/// Which side of a cut's value rejects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bound {
    /// A minimum: active above zero, tightened by raising it.
    Min,
    /// A maximum: active above zero (`-1` is off), tightened by lowering it.
    Max,
}

/// The run-card cuts the replay tightens, by name.
pub const CUT_KEYS: &[(&str, Bound)] = &[
    ("ptj", Bound::Min),
    ("ptb", Bound::Min),
    ("pta", Bound::Min),
    ("ptl", Bound::Min),
    ("ptjmax", Bound::Max),
    ("ptbmax", Bound::Max),
    ("ptamax", Bound::Max),
    ("ptlmax", Bound::Max),
    ("etaj", Bound::Max),
    ("etab", Bound::Max),
    ("etaa", Bound::Max),
    ("etal", Bound::Max),
    ("drjj", Bound::Min),
    ("drbb", Bound::Min),
    ("drll", Bound::Min),
    ("draa", Bound::Min),
    ("drbj", Bound::Min),
    ("draj", Bound::Min),
    ("drjl", Bound::Min),
    ("drab", Bound::Min),
    ("drbl", Bound::Min),
    ("dral", Bound::Min),
    ("mmjj", Bound::Min),
    ("mmbb", Bound::Min),
    ("mmaa", Bound::Min),
    ("mmll", Bound::Min),
    ("mmllmax", Bound::Max),
    ("ptllmin", Bound::Min),
    ("ptllmax", Bound::Max),
    ("xqcut", Bound::Min),
    ("htjmin", Bound::Min),
    ("htjmax", Bound::Max),
    ("ihtmin", Bound::Min),
    ("ihtmax", Bound::Max),
];

/// A minimum is raised by this factor.
pub const RAISE: f64 = 1.5;
/// A maximum is lowered by this factor.
pub const LOWER: f64 = 0.8;

/// The class of an outgoing leg as the run card's cut names spell it: `j`
/// for a jet (a gluon or a quark up to `maxjetflavor`), `b` for a heavier
/// quark, `a` for a photon, `l` for a charged lepton; `None` for anything
/// else (neutrinos, heavy states), which no tightened cut reads.
pub fn leg_class(pdg: i32, maxjetflavor: i64) -> Option<char> {
    match pdg.unsigned_abs() {
        21 => Some('j'),
        q @ 1..=5 if i64::from(q) <= maxjetflavor => Some('j'),
        5 => Some('b'),
        22 => Some('a'),
        11 | 13 | 15 => Some('l'),
        _ => None,
    }
}

/// The leg classes a cut of [`CUT_KEYS`] reads, one entry per leg: it can
/// reject an event only when the event has that many legs of each (`drjj`
/// needs two jets).
pub fn cut_classes(key: &str) -> Vec<char> {
    match key {
        "xqcut" | "htjmin" | "htjmax" | "ihtmin" | "ihtmax" => vec!['j'],
        "ptllmin" | "ptllmax" => vec!['l'],
        _ => {
            let stem = key.trim_end_matches("max");
            let tags = ["pt", "eta", "dr", "mm"]
                .iter()
                .find_map(|p| stem.strip_prefix(p))
                .unwrap_or("");
            tags.chars().collect()
        }
    }
}

/// Each active cut of `card` whose legs `present` holds (one class per leg,
/// see [`leg_class`] and [`cut_classes`]), with its tightened value: a minimum raised by [`RAISE`], a
/// maximum lowered by [`LOWER`]. Under `auto_ptj_mjj` with `xqcut > 0`,
/// `ptj` and `mmjj` are MadGraph's rewrite of `xqcut` and are tightened
/// through it, not on their own.
pub fn tightened_cuts(card: &RunCard, present: &[char]) -> Vec<(&'static str, f64)> {
    let follows_xqcut =
        card.float("xqcut") > 0.0 && card.get("auto_ptj_mjj").is_some_and(|v| v.as_bool());
    CUT_KEYS
        .iter()
        .filter(|(key, _)| !(follows_xqcut && matches!(*key, "ptj" | "mmjj")))
        .filter(|(key, _)| {
            let needed = cut_classes(key);
            let count = |list: &[char], c: char| list.iter().filter(|&&x| x == c).count();
            needed
                .iter()
                .all(|&c| count(&needed, c) <= count(present, c))
        })
        .filter_map(|&(key, bound)| {
            card.get(key)?;
            let value = card.float(key);
            (value > 0.0).then_some((
                key,
                match bound {
                    Bound::Min => value * RAISE,
                    Bound::Max => value * LOWER,
                },
            ))
        })
        .collect()
}

/// `text`, a run card, with the line setting `key` set to `value` instead,
/// or with a line setting it appended where none does (a cut the card leaves
/// at its default).
pub fn with_card_value(text: &str, key: &str, value: f64) -> String {
    let mut found = false;
    let lines: Vec<String> = text
        .lines()
        .map(|line| {
            let Some((_, rest)) = line.split_once('=') else {
                return line.to_string();
            };
            let name = rest.split('!').next().unwrap_or("").trim();
            if found || name != key || line.trim_start().starts_with('#') {
                return line.to_string();
            }
            found = true;
            format!("  {value} = {}", rest.trim_start())
        })
        .collect();
    let mut out = lines.join("\n") + "\n";
    if !found {
        out.push_str(&format!("  {value} = {key}\n"));
    }
    out
}

/// The run card's cuts replayed on written events: every leg of the event in
/// its written order, incoming legs at their written momenta in the lab frame,
/// which is where generation applies them.
pub struct CutReplay<M> {
    card: RunCard,
    mass: M,
    compiled: HashMap<Vec<i32>, Cuts>,
}

impl<M: Fn(i32) -> f64> CutReplay<M> {
    /// Replay `card`, each leg at the pole mass `mass(pdg)`.
    pub fn new(card: RunCard, mass: M) -> Self {
        CutReplay {
            card,
            mass,
            compiled: HashMap::new(),
        }
    }

    /// The replay of `text`'s run card.
    pub fn parse(text: &str, mass: M) -> Result<Self, RunCardError> {
        Ok(Self::new(RunCard::parse(text)?, mass))
    }

    /// Whether the compiled cuts accept `event`.
    pub fn accepts(&mut self, event: &LheEvent) -> Result<bool, CutError> {
        let kept: Vec<_> = event
            .particles
            .iter()
            .filter(|p| p.status == STATUS_INCOMING || p.status == STATUS_OUTGOING)
            .collect();
        let pdgs: Vec<i32> = kept.iter().map(|p| p.pdg).collect();
        if !self.compiled.contains_key(&pdgs) {
            let legs: Vec<ExternalLeg> = kept
                .iter()
                .map(|p| {
                    let m = (self.mass)(p.pdg);
                    if p.status == STATUS_INCOMING {
                        ExternalLeg::incoming(p.pdg, m)
                    } else {
                        ExternalLeg::outgoing(p.pdg, m)
                    }
                })
                .collect();
            let cuts = Cuts::compile(&self.card, &legs)?;
            self.compiled.insert(pdgs.clone(), cuts);
        }
        let momenta: Vec<LorentzVector<f64>> = kept
            .iter()
            .map(|p| {
                let [e, x, y, z] = p.momentum;
                LorentzVector::new(e, x, y, z)
            })
            .collect();
        Ok(self.compiled[&pdgs].pass(&momenta))
    }

    /// The indices of `events` the cuts reject.
    pub fn rejected<'a>(
        &mut self,
        events: impl IntoIterator<Item = &'a LheEvent>,
    ) -> Result<Vec<usize>, CutError> {
        let mut out = Vec::new();
        for (k, event) in events.into_iter().enumerate() {
            if !self.accepts(event)? {
                out.push(k);
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lhef::parse::LheFile;

    fn lines(text: &str) -> Vec<String> {
        text.lines().map(str::to_string).collect()
    }

    /// MadEvent's record of a banked `u u~ > e+ e- g` event, matched, one
    /// emission scale: the printed form every candidate is compared against.
    const THEIRS: &str = "<mgrwt>
<rscale>  0 0.91187600E+02</rscale>
<asrwt>  1 0.24317120E+02</asrwt>
<pdfrwt beam=\"1\">  1        2 0.11023453E+00 0.24317120E+02</pdfrwt>
<pdfrwt beam=\"2\">  1       -2 0.29871002E-01 0.24317120E+02</pdfrwt>
<totfact> 0.81250311E+03</totfact>
</mgrwt>";

    fn theirs() -> LoRecord {
        LoRecord::parse(&lines(THEIRS))
            .expect("parses")
            .expect("a record")
    }

    /// A candidate record: MadEvent's with its emission scale and `<totfact>`
    /// replaced.
    fn candidate(emission: f64, tot_fact: f64) -> LoRecord {
        let mut r = theirs();
        r.emission_scales = vec![emission];
        for chain in &mut r.beams {
            chain.entries[0].2 = emission;
        }
        r.tot_fact = tot_fact;
        r
    }

    #[test]
    fn a_record_rebuilt_at_the_printed_digits_agrees_on_every_field() {
        let theirs = theirs();
        // The rebuilt values carry more digits than the record prints.
        let ours = candidate(24.317_120_3, 812.503_112);
        let c = Candidate::compare(&ours, &theirs, 1.0);
        assert!(c.fields.iter().all(|(_, ok)| *ok), "{:?}", c.fields);
        assert!(c.totfact < 1e-8, "{}", c.totfact);
        assert_eq!(best_candidate(&[c]), Some(0));
    }

    #[test]
    fn one_unit_of_the_eighth_digit_agrees_and_two_do_not() {
        assert!(within_one_unit(0.243_171_20e2, 0.243_171_21e2));
        assert!(!within_one_unit(0.243_171_20e2, 0.243_171_22e2));
        // The unit follows each value's own decade.
        assert!(within_one_unit(0.999_999_99e1, 0.100_000_00e2));
    }

    #[test]
    fn an_emission_scale_off_by_fourteen_percent_fails_its_fields() {
        let theirs = theirs();
        let c = Candidate::compare(&candidate(24.317_12 * 1.14, 812.503_11), &theirs, 1.0);
        let failed: Vec<&str> = c
            .fields
            .iter()
            .filter(|(_, ok)| !ok)
            .map(|(f, _)| *f)
            .collect();
        assert_eq!(
            failed,
            [
                "<asrwt> count and scales",
                "<pdfrwt beam=1> q",
                "<pdfrwt beam=2> q"
            ]
        );
    }

    /// A deviation is measured in units of each value's own last printed
    /// digit; a chain one entry longer than MadEvent's is structural, which
    /// no tolerance accepts.
    #[test]
    fn deviations_count_printed_units_and_a_longer_chain_is_structural() {
        assert_eq!(printed_units(0.243_171_20e2, 0.243_171_25e2).round(), 5.0);
        let theirs = theirs();
        let five = candidate(24.317_125, 812.503_11);
        let c = Candidate::compare(&five, &theirs, 10.0);
        assert!(c.fields.iter().all(|(_, ok)| *ok), "{:?}", c.fields);
        let worst = c
            .deviations
            .iter()
            .map(|(_, d)| d.units)
            .fold(0.0, f64::max);
        assert!((worst - 5.0).abs() < 1e-3, "{worst}");
        assert!(!Candidate::compare(&five, &theirs, 4.0)
            .fields
            .iter()
            .all(|(_, ok)| *ok));

        let mut longer = theirs.clone();
        let head = longer.beams[0].entries[0];
        longer.beams[0].entries.push((21, head.1, head.2));
        let d = record_deviations(&longer, &theirs);
        let of = |f: &str| d.iter().find(|(n, _)| *n == f).unwrap().1;
        assert!(of("<pdfrwt beam=1> count and codes").units.is_infinite());
        assert!(!of("<pdfrwt beam=1> x").within(1e9));
        assert!(of("<pdfrwt beam=2> x").within(0.0));
    }

    /// Card 252's 20 000-event sample held an event with an exact candidate
    /// and one 14% off; the event is judged on the exact one, wherever it
    /// sits among the candidates.
    #[test]
    fn of_two_candidates_the_event_is_judged_on_the_one_that_agrees() {
        let theirs = theirs();
        let exact = Candidate::compare(&candidate(24.317_12, 812.503_11), &theirs, 1.0);
        let off = Candidate::compare(&candidate(24.317_12 * 1.14, 900.0), &theirs, 1.0);
        assert_eq!(best_candidate(&[off.clone(), exact.clone()]), Some(1));
        assert_eq!(best_candidate(&[exact.clone(), off.clone()]), Some(0));
        // A tie on the fields goes to the smaller `<totfact>` deviation.
        let close = Candidate::compare(&candidate(24.317_12, 812.6), &theirs, 1.0);
        assert_eq!(best_candidate(&[close, exact]), Some(1));
        assert_eq!(best_candidate(&[]), None);
    }

    /// A banked-style matched card with a photon, a jet-HT window and a
    /// photon-jet separation.
    const CARD: &str = "  1 = ickkw
  True = auto_ptj_mjj
  10.0 = xqcut ! minimum kt jet measure between partons
  0.0 = ptj ! minimum pt for the jets
  10.0 = pta ! minimum pt for the photons
  -1.0 = etaj ! max rap for the jets
  -1.0 = etaa ! max rap for the photons
  0.2 = draj ! min distance between gamma and jet
  40.0 = htjmin ! minimum jet HT=Sum(jet pt)
  70.0 = htjmax ! maximum jet HT=Sum(jet pt)
  5 = maxjetflavor
  none = systematics_program
";

    /// `u g > a u` with the jet at `ptj`, the photon at `pta`, back to back
    /// in azimuth at rapidity zero, so ΔR = π.
    fn photon_jet_event(ptj: f64, pta: f64) -> LheEvent {
        let pz = (ptj + pta) / 2.0;
        let text = format!(
            "<LesHouchesEvents version=\"3.0\">\n<init>\n2212 2212 6.5E+03 6.5E+03 0 0 247000 247000 3 1\n\
             1.0 0.1 1.0 1\n</init>\n<event>\n4 1 +1.0 50.0 0.0078 0.118\n\
             2 -1 0 0 501 0 0.0 0.0 {pz} {pz} 0.0 0. 1.\n\
             21 -1 0 0 502 501 0.0 0.0 {mz} {pz} 0.0 0. 1.\n\
             22 1 1 2 0 0 0.0 {pta} 0.0 {pta} 0.0 0. 1.\n\
             2 1 1 2 502 0 0.0 {mj} 0.0 {ptj} 0.0 0. 1.\n</event>\n</LesHouchesEvents>\n",
            mz = -pz,
            mj = -ptj
        );
        LheFile::parse(&text)
            .expect("the event parses")
            .events
            .remove(0)
    }

    fn massless(_: i32) -> f64 {
        0.0
    }

    #[test]
    fn the_active_cuts_are_tightened_and_ptj_follows_xqcut() {
        let card = RunCard::parse(CARD).expect("card");
        let tightened = tightened_cuts(&card, &['j', 'j', 'a']);
        let names: Vec<&str> = tightened.iter().map(|(k, _)| *k).collect();
        assert_eq!(names, ["pta", "draj", "xqcut", "htjmin", "htjmax"]);
        // The card's default lepton cuts join once a lepton is present.
        let names: Vec<&str> = tightened_cuts(&card, &['j', 'j', 'a', 'l', 'l'])
            .into_iter()
            .map(|(k, _)| k)
            .collect();
        assert_eq!(
            names,
            ["pta", "ptl", "etal", "drll", "draj", "dral", "xqcut", "htjmin", "htjmax"]
        );
        let value = |k: &str| tightened.iter().find(|(n, _)| *n == k).unwrap().1;
        assert_eq!(value("pta"), 15.0);
        assert_eq!(value("htjmax"), 56.0);
    }

    #[test]
    fn a_card_value_is_replaced_on_its_own_line_only() {
        let card = RunCard::parse(&with_card_value(CARD, "htjmin", 60.0)).expect("card");
        assert_eq!(card.float("htjmin"), 60.0);
        assert_eq!(card.float("htjmax"), 70.0);
        let card = RunCard::parse(&with_card_value(CARD, "ptl", 15.0)).expect("card");
        assert_eq!(card.float("ptl"), 15.0);
        assert_eq!(card.float("pta"), 10.0);
    }

    /// An event inside every cut is accepted; one outside the HT window is
    /// rejected; and each tightened cut that the event sits between its two
    /// values of rejects it, named by the cut it tightened.
    #[test]
    fn each_tightened_cut_rejects_the_event_it_moves_past() {
        let inside = photon_jet_event(50.0, 12.0);
        let mut replay = CutReplay::parse(CARD, massless).expect("card");
        assert!(replay.accepts(&inside).expect("compiles"));
        assert!(!replay
            .accepts(&photon_jet_event(80.0, 12.0))
            .expect("compiles"));
        let card = RunCard::parse(CARD).expect("card");
        let mut rejectors = Vec::new();
        for (key, value) in tightened_cuts(&card, &['j', 'a']) {
            let text = with_card_value(CARD, key, value);
            let mut mutated = CutReplay::parse(&text, massless).expect("mutated card");
            if !mutated.accepts(&inside).expect("compiles") {
                rejectors.push(key);
            }
        }
        // pta 15 > 12 and htjmin 60 > 50 reject it; ΔR = π, xqcut 15 < 50
        // and htjmax 56 > 50 do not.
        assert_eq!(rejectors, ["pta", "htjmin"]);
        let rejected = replay
            .rejected([&inside, &photon_jet_event(30.0, 12.0)])
            .expect("compiles");
        assert_eq!(rejected, [1]);
    }
}

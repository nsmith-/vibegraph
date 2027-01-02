//! aMC@NLO's run card against MadGraph's own table of it and against the committed cards
//! that aMC@NLO's reference cross sections were computed with.

use std::path::PathBuf;

use super::*;
use crate::nlo::integrand::observable::parton_cuts;
use crate::runcard::{card_spelling, parse_value};

fn facts(processes: &[&[i64]]) -> ProcessFacts {
    ProcessFacts {
        core_legs: processes.iter().map(|legs| legs.to_vec()).collect(),
        coloured_pdgs: vec![1, 2, 3, 4, 5, 6, 21],
        ..ProcessFacts::default()
    }
}

/// `p p > e+ e-` and `e+ e- > j j`.
const LEPTON_PAIR: &[i64] = &[2, -2, -11, 11];
const TWO_JETS: &[i64] = &[-11, 11, 2, -2];

/// `text` with the line that makes it aMC@NLO's.
fn read(text: &str, processes: &[&[i64]]) -> Result<NloRunCard, RunCardError> {
    NloRunCard::parse(&format!("0.01 = req_acc_FO\n{text}"), || {
        Ok(facts(processes))
    })
}

fn refusal(text: &str, processes: &[&[i64]]) -> String {
    read(text, processes).unwrap_err().to_string()
}

/// Every name of `RunCardNLO` has an entry with its default, and no entry is anything else
/// but the three named: the names, kinds and defaults of MadGraph's own class, as
/// `validation/madgraph/dump_runcard_defaults.py` writes them down.
///
/// Catches a field of a MadGraph upgrade, and a default mistyped or carried over from the
/// leading-order card. Blind to what the entry's [`Use`] says.
#[test]
fn the_defaults_are_those_of_madgraphs_class() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../validation/madgraph/runcard_nlo_defaults.json"
    );
    let dump: BTreeMap<String, serde_json::Value> =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let mut unread: BTreeSet<&str> = FIELDS.iter().map(|(name, ..)| *name).collect();
    assert_eq!(unread.len(), FIELDS.len(), "a name is there twice");
    for (name, default) in &dump {
        let (own, def, _) = field(name).unwrap_or_else(|| panic!("no entry for {name}"));
        unread.remove(own);
        let value = def.to_value();
        let text = match default {
            serde_json::Value::String(s) => s.clone(),
            scalar @ (serde_json::Value::Bool(_) | serde_json::Value::Number(_)) => {
                scalar.to_string()
            }
            list => card_spelling(list),
        };
        let read = parse_value(&text, value.kind());
        assert_eq!(read, Some(value), "{name}");
    }
    let own = BTreeSet::from(["folding_over_legs", "iappl", "s_event_start"]);
    assert_eq!(unread, own);
}

/// A [`Same`] field has the kind, and so the spelling, that the leading-order table gives
/// it. Catches an entry that says so of a name the [`RunCard`] does not have.
#[test]
fn a_field_taken_over_is_one_of_the_run_card() {
    for (name, default, r#use) in FIELDS {
        if matches!(r#use, Same) {
            let theirs = crate::runcard::param_default(name).unwrap_or_else(|| panic!("{name}"));
            assert!(theirs.kind() == default.to_value().kind(), "{name}");
        }
    }
}

/// A reason is an argument, not a marker.
#[test]
fn every_entry_says_why() {
    for (name, what, why) in fields() {
        assert!((what == "same") == why.is_empty(), "{name}");
        assert!(what == "same" || why.len() > 10, "{name}: {why:?}");
    }
}

/// The names that differ between two cards, over every field a [`RunCard`] has.
fn differences(a: &RunCard, b: &RunCard) -> Vec<String> {
    let (a, b): (BTreeMap<_, _>, BTreeMap<_, _>) = (a.iter().collect(), b.iter().collect());
    assert!(a.keys().eq(b.keys()));
    a.iter()
        .filter(|(name, value)| b[*name] != **value)
        .map(|(name, _)| name.to_string())
        .collect()
}

/// Every aMC@NLO card that a reference cross section was computed with, against the
/// vibegraph card of the same row: the same value of every field, except the ones listed,
/// which are all of them that differ.
///
/// What is listed: the seed; the upper edge of the mass window (and for the W the mass
/// itself), which aMC@NLO's card cannot say and its run takes from user code; the cuts on
/// photons, and on leptons where there are none, which the vibegraph card leaves at the
/// leading-order defaults; and the densities at beams without any.
///
/// Catches a scale, a jet or a lepton cut read from the wrong field or at the wrong
/// default. Blind to what no card of a row moves, the ratios of the scales first of all.
#[test]
fn the_reference_cards_say_what_the_cards_of_their_rows_say() {
    let root = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../validation/nlo"));
    let text = |name: &str| std::fs::read_to_string(root.join(name)).unwrap();
    const PHOTONS: [&str; 5] = ["iseed", "draa", "dral", "etaa", "pta"];
    const NO_LEPTONS: [&str; 5] = ["drll", "etal", "ptl", "lhaid", "pdlabel"];
    let window = ["mmllmax"].as_slice();
    let neutrino = ["mmnl", "drll"].as_slice();
    let sorted = |lists: &[&[&str]]| {
        let mut names: Vec<String> = lists.concat().iter().map(|n| n.to_string()).collect();
        names.sort();
        names
    };
    let w = &[2, -1, -11, 12][..];
    let one_jet = &[2, -2, -11, 11, 21][..];
    let rows: [(&str, &str, &[i64], &[&str]); 9] = [
        (
            "amcatnlo/dy13_m60_120_mu_mz",
            "dy13_m60_120_mu_mz",
            LEPTON_PAIR,
            window,
        ),
        (
            "amcatnlo/dy13_m200_400_mu_mz",
            "dy13_m200_400_mu_mz",
            LEPTON_PAIR,
            window,
        ),
        ("amcatnlo/wp13_mlnu50", "wp13_mlnu50", w, neutrino),
        (
            "amcatnlo/dy13_4f_j_ptj30",
            "dy13_4f_jets_ptj30",
            one_jet,
            window,
        ),
        (
            "amcatnlo/dy13_4f_jj_ptj30",
            "dy13_4f_jets_ptj30",
            one_jet,
            window,
        ),
        ("amcatnlo/ee91_jj", "ee91_jj", TWO_JETS, &NO_LEPTONS),
        ("amcatnlo/ee500_jj", "ee500_jj", TWO_JETS, &NO_LEPTONS),
        (
            "amcatnlo/ee500_jj_ptj100_etaj15",
            "ee500_jj_ptj100_etaj15",
            TWO_JETS,
            &NO_LEPTONS,
        ),
        ("fxfx/dy4f_fxfx", "dy13_4f_fxfx", one_jet, window),
    ];
    for (theirs, ours, legs, others) in rows {
        let card = text(&format!("{theirs}_run_card.dat"));
        let user_code = "Cards/custom_cuts.f";
        assert_eq!(card.contains(user_code), others != NO_LEPTONS, "{theirs}");
        let card = card.replace(user_code, "");
        let read = NloRunCard::parse::<RunCardError>(&card, || Ok(facts(&[legs]))).unwrap();
        assert_eq!(read.format, CardFormat::AmcAtNlo, "{theirs}");
        let ours =
            NloRunCard::parse::<RunCardError>(&text(&format!("{ours}_run_card.dat")), || {
                panic!("the facts of a leading-order card")
            })
            .unwrap();
        assert_eq!(ours.format, CardFormat::LeadingOrder);
        let mut expected = sorted(&[&PHOTONS, others]);
        if theirs.contains("fxfx") {
            expected.push("nevents".into());
            expected.sort();
        }
        assert_eq!(differences(&read.card, &ours.card), expected, "{theirs}");
    }
}

/// The card as it is, user code and all, is refused by that name.
#[test]
fn a_reference_card_with_user_code_is_refused_for_it() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../validation/nlo/amcatnlo/dy13_m60_120_mu_mz_run_card.dat"
    );
    let read = NloRunCard::parse_file::<RunCardError>(path.as_ref(), || Ok(facts(&[LEPTON_PAIR])));
    let text = read.unwrap_err().to_string();
    assert!(text.contains("custom_fcts = Cards/custom_cuts.f"), "{text}");
    assert_eq!(text.matches("\n  - ").count(), 1, "{text}");
}

/// One name that only aMC@NLO's card has makes a card aMC@NLO's, in any case and at any
/// value, and with it every default: the mass cut of 30 GeV, no cut on the distance of
/// partons. The names the two cards share, and a comment, do not.
#[test]
fn a_name_of_its_own_makes_a_card_amcatnlos() {
    let parse =
        |text: &str| NloRunCard::parse::<RunCardError>(text, || Ok(facts(&[LEPTON_PAIR]))).unwrap();
    for line in [
        "-1 = req_acc_FO",
        "False = reweight_PDF",
        "0 = IAPPL",
        "1. = mur_over_ref",
    ] {
        let read = parse(line);
        assert_eq!(read.format, CardFormat::AmcAtNlo, "{line}");
        for (name, value) in [
            ("mmll", 30.0),
            ("drjj", 0.0),
            ("draj", 0.0),
            ("drjl", 0.0),
            ("ptj", 10.0),
            ("etaj", -1.0),
            ("ptl", 0.0),
            ("scale", 91.118),
            ("dsqrt_q2fact2", 91.118),
        ] {
            assert_eq!(read.card.float(name), value, "{line}: {name}");
        }
        assert!(parton_cuts(&read.card).is_empty(), "{line}");
        assert_eq!(read.card.pdlabel, "nn23nlo");
        assert_eq!(read.parton_shower, None, "no line asks for one");
    }
    let shared = "1 = jetalgo\n0.7 = jetradius\n1, 1, 1 = folding\n3 = ickkw\n30 = ptj\n\
                  # 0.01 = req_acc_FO\n6500 = ebeam1 ! = req_acc_FO\n";
    let read = parse(shared);
    assert_eq!(read.format, CardFormat::LeadingOrder);
    assert_eq!(read.card, RunCard::parse(shared).unwrap());
    assert_eq!(read.card.float("drjj"), 0.4);
}

/// A name of the other card is refused with the one to write, and a name of neither as a
/// typo. Catches a leading-order cut that a mixed card would silently lose.
#[test]
fn names_of_the_other_card_and_of_none_are_refused() {
    let text = refusal("91 = scale\n0.4 = drjj\n10 = ptj\n", &[LEPTON_PAIR]);
    assert!(
        text.contains("scale (line 2), which is muR_ref_fixed"),
        "{text}"
    );
    assert!(
        text.contains("drjj (line 3), which has no counterpart"),
        "{text}"
    );
    assert!(!text.contains("ptj"), "{text}");
    let text = refusal("91 = muR_ref_fixd\n", &[LEPTON_PAIR]);
    assert!(
        text.contains("unknown run-card parameter 'muR_ref_fixd'"),
        "{text}"
    );
    let text = refusal("much = mll_sf\n", &[LEPTON_PAIR]);
    assert!(text.contains("malformed value 'much'"), "{text}");
}

/// A scale is its reference times its ratio, for each beam its own where the card gives
/// one. Every factor is different, so that none can stand in for another.
#[test]
fn a_fixed_scale_is_its_reference_times_its_ratio() {
    let fixed = "True = fixed_ren_scale\nTrue = fixed_fac_scale\n80 = muR_ref_fixed\n\
                 70 = muF_ref_fixed\n0.5 = muR_over_ref\n2 = muF_over_ref\n";
    let scales = |more: &str| {
        let card = read(&format!("{fixed}{more}"), &[LEPTON_PAIR])
            .unwrap()
            .card;
        [card.scale, card.dsqrt_q2fact1, card.dsqrt_q2fact2]
    };
    assert_eq!(scales(""), [40.0, 140.0, 140.0]);
    assert_eq!(
        scales("3 = muF1_over_ref\n50 = muF2_ref_fixed\n"),
        [40.0, 210.0, 100.0]
    );
    assert_eq!(
        scales("3 = QES_over_ref\n50 = QES_ref_fixed\n"),
        [40.0, 140.0, 140.0]
    );

    let text = refusal("2 = muR_over_ref\n3 = muF_over_ref\n", &[LEPTON_PAIR]);
    assert!(
        text.contains("mur_over_ref = 2.0: a scale that is chosen per event"),
        "{text}"
    );
    assert_eq!(text.matches("muf_over_ref = 3.0").count(), 1, "{text}");
}

/// The four cuts on lepton pairs, over final states with one pair, with two flavours and
/// with pairs of the same charge. Catches `mll` dropped, `mll_sf` applied to a pair of two
/// flavours, and a distance cut that would act on a pair aMC@NLO's leaves alone.
#[test]
fn lepton_pair_cuts_act_on_the_pairs_they_act_on_there() {
    let two_flavours: &[i64] = &[2, -2, -11, 13];
    let four: &[i64] = &[2, -2, -11, 11, -13, 13];
    let cuts = |text: &str, legs: &[i64]| {
        let card = read(text, &[legs]).unwrap().card;
        [card.float("drll"), card.float("mmll")]
    };
    assert_eq!(cuts("", LEPTON_PAIR), [0.0, 30.0]);
    assert_eq!(cuts("50 = mll\n", LEPTON_PAIR), [0.0, 50.0]);
    assert_eq!(cuts("20 = mll\n60 = mll_sf\n", LEPTON_PAIR), [0.0, 60.0]);
    assert_eq!(
        cuts("0.2 = drll\n0.4 = drll_sf\n", LEPTON_PAIR),
        [0.4, 30.0]
    );
    assert_eq!(
        cuts("0.2 = drll\n0.4 = drll_sf\n", two_flavours),
        [0.2, 0.0]
    );
    assert_eq!(cuts("60 = mll_sf\n", four), [0.0, 60.0]);
    assert_eq!(cuts("0.4 = drll\n50 = mll\n", TWO_JETS), [0.0, 0.0]);

    for (text, legs, name) in [
        ("50 = mll\n", two_flavours, "mll = 50.0"),
        ("50 = mll\n", four, "mll = 50.0"),
        ("0.4 = drll\n", four, "drll = 0.4"),
        ("0.4 = drll_sf\n", four, "drll_sf = 0.4"),
    ] {
        let said = refusal(text, &[legs]);
        assert!(said.contains(name), "{text}: {said}");
    }
    // Over several processes the cut has to hold in each.
    assert!(refusal("0.4 = drll_sf\n", &[LEPTON_PAIR, two_flavours]).contains("drll_sf"));
}

/// The photon fields: no word about them without a photon, at aMC@NLO's defaults or any
/// other value, and each of the three that act refused beside one.
#[test]
fn photon_fields_act_on_photons_only() {
    let with_photon: &[i64] = &[2, -2, -11, 11, 22];
    let moved = "40 = ptgmin\n2.5 = etagamma\n0.1 = R0gamma\n2 = xn\n0.5 = epsgamma\n\
                 False = isoEM\nTrue = gamma_is_j\n0.2 = Rphreco\n";
    read(moved, &[LEPTON_PAIR]).unwrap();
    let text = refusal("", &[LEPTON_PAIR, with_photon]);
    for name in ["gamma_is_j = True", "rphreco = 0.1", "ptgmin = 20.0"] {
        assert!(text.contains(name), "{name}: {text}");
    }
    assert_eq!(text.matches("\n  - ").count(), 3, "{text}");
    read(
        "False = gamma_is_j\n0 = Rphreco\n0 = ptgmin\n",
        &[with_photon],
    )
    .unwrap();
}

/// Each setting that is not implemented and moves a cross section is refused by its name.
#[test]
fn what_is_not_implemented_is_refused_by_name() {
    for (line, expected) in [
        ("1 = pdfscheme", "pdfscheme = 1"),
        ("4 = ickkw", "UNLOPS"),
        ("-1 = ickkw", "jet veto"),
        ("1 = ickkw", "ickkw = 1"),
        ("bias = event_norm", "event_norm = bias"),
        ("my_cuts.f = custom_fcts", "custom_fcts = my_cuts.f"),
        ("none = lhaid", "lhaid = none"),
        ("{6: 100} = pt_min_pdg", "the parton 6"),
        ("3 = lpp1", "lpp1=3"),
        ("1 = time_of_flight", "time_of_flight"),
        ("2 = nb_neutron1", "nb_neutron1"),
    ] {
        let text = refusal(&format!("{line}\n"), &[&[2, -2, 6, -6]]);
        assert!(text.contains(expected), "{line}: {text}");
    }
    read("{6: 100} = pt_min_pdg\n", &[LEPTON_PAIR]).unwrap();
}

/// What only the events of a shower would show is let through with the cross section and
/// refused for a matched run.
#[test]
fn settings_of_the_shower_are_refused_for_events_only() {
    for (line, name) in [
        ("2 = shower_scale_factor", "shower_scale_factor = 2.0"),
        ("True = MCatNLO_DELTA", "mcatnlo_delta = True"),
        ("5, 100 = flavour_bias", "flavour_bias = 5, 100"),
    ] {
        let card = read(&format!("{line}\n"), &[LEPTON_PAIR]).unwrap();
        let text = card.refuse_for_events().unwrap_err().to_string();
        assert!(text.contains(name), "{text}");
    }
    let card = read("PYTHIA8 = parton_shower\n", &[LEPTON_PAIR]).unwrap();
    card.refuse_for_events().unwrap();
    assert_eq!(card.parton_shower.as_deref(), Some("PYTHIA8"));
}

/// Reweighting is not done, said where a card asks for it, and changes no setting. Lists
/// take their first entry, `auto` its default.
#[test]
fn reweighting_changes_nothing_but_a_warning() {
    let plain = read("False = reweight_scale\n260400 = lhaid\n", &[LEPTON_PAIR]).unwrap();
    assert!(plain.warnings.is_empty(), "{:?}", plain.warnings);
    let asked = read(
        "True, False = reweight_scale\nTrue False = reweight_PDF\nT = store_rwgt_info\n\
         260400 244600 = lhaid\n-1 3 = dynamical_scale_choice\n1 = iappl\n\
         2.0 = rw_Rscale_up\nauto = rw_Fscale\n",
        &[LEPTON_PAIR],
    )
    .unwrap();
    assert_eq!(asked.warnings.len(), 4, "{:?}", asked.warnings);
    assert!(differences(&plain.card, &asked.card).is_empty());
    assert_eq!(asked.card.lhaid, 260400);
}

/// `ickkw = 3` sets the scales and the jets of the merging as MadGraph does, with a line
/// for each that the card says otherwise, and the result is a card the merging accepts.
#[test]
fn a_merged_card_is_made_consistent_as_madgraph_makes_it() {
    use crate::nlo::integrand::run_card::merging_settings;
    let card = read(
        "3 = ickkw\nTrue = fixed_ren_scale\n3 = dynamical_scale_choice\n0.4 = jetradius\n\
         -1 = jetalgo\n12 = ptj\n",
        &[LEPTON_PAIR],
    )
    .unwrap();
    assert_eq!(card.warnings.len(), 4, "{:?}", card.warnings);
    assert_eq!(merging_settings(&card.card).unwrap().ptj, 12.0);
    let quiet = "3 = ickkw\n1 = jetradius\n[-1] = dynamical_scale_choice\n";
    assert!(read(quiet, &[LEPTON_PAIR]).unwrap().warnings.is_empty());
}

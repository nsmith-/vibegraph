//! What a whole process is made of, as the command builds it from a process line, against
//! the generated code of aMC@NLO: the Borns, the real processes that each one reaches, the
//! sectors, and the flavours that one evaluation stands for.
//!
//! The reference's tables have one entry for each subprocess directory, and the two codes
//! order the legs differently. Everything is therefore compared by particle content: a
//! sector by its Born, its real process, and which particles `i` and `j` are.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use super::copies::FlavourMap;
use super::point::{BornTerm, FksProcess, SectorTerm};
use super::point_tests::Left;
use crate::diagrams::{generate_from_proc_card, parse_proc_card, DiagramSet, ParsingOptions};
use crate::nlo::integrand::process::legs_of;
use crate::ufo::sm::{sm_model, SMRestrict};
use crate::ufo::EvaluatedModel;

const GLUON: i64 = 21;

/// A subprocess up to the order of its outgoing legs.
type Content = ([i64; 2], Vec<i64>);

/// A leg by what it is: the beam it is of, or none, and its PDG code.
type Leg = (Option<usize>, i64);

/// A sector for one choice of all flavours.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Entry {
    born: Content,
    real: Content,
    i: i64,
    j: Leg,
}

/// What belongs to a sector.
#[derive(Clone, Debug, PartialEq)]
struct Properties {
    /// The pairs in the denominator of `S_ij`, sorted.
    pairs: Vec<[Leg; 2]>,
    symmetry: f64,
    soft: bool,
}

/// Borns that are evaluated once, and the sectors of all of them.
#[derive(Debug, Default)]
struct Directory {
    borns: BTreeSet<Content>,
    sectors: Sectors,
}

fn content(pdg: &[i64]) -> Content {
    let mut outgoing = pdg[2..].to_vec();
    outgoing.sort_unstable();
    ([pdg[0], pdg[1]], outgoing)
}

fn leg(pdg: &[i64], n: usize) -> Leg {
    ((n < 2).then_some(n), pdg[n])
}

fn sorted_pairs(pdg: &[i64], pairs: impl Iterator<Item = (usize, usize)>) -> Vec<[Leg; 2]> {
    let pairs: BTreeSet<_> = pairs.map(|(a, b)| (a.min(b), a.max(b))).collect();
    let mut found: Vec<_> = (pairs.into_iter())
        .map(|(a, b)| {
            let mut pair = [leg(pdg, a), leg(pdg, b)];
            pair.sort_unstable();
            pair
        })
        .collect();
    found.sort_unstable();
    found
}

/// The particle that splits into `i` and `j`: the Born's leg in the place of `j`.
fn mother(i: i64, j: Leg) -> i64 {
    match (i, j) {
        (GLUON, (_, j)) => j,
        (i, (Some(_), GLUON)) => -i,
        (i, (Some(_), j)) => {
            assert_eq!(i, j, "a quark that leaves a gluon behind");
            GLUON
        }
        (i, (None, GLUON)) => i,
        (i, (None, j)) => {
            assert_eq!(i, -j, "a gluon that splits");
            GLUON
        }
    }
}

/// The Born under the pair `(i, j)` of a real process.
fn born_of(real: &[i64], i: usize, j: usize) -> Content {
    let mut born = real.to_vec();
    born[j] = mother(real[i], leg(real, j));
    born.remove(i);
    content(&born)
}

/// The Born that a pair of the denominator of `S_ij` leads to.
fn born_of_pair(([a, b], outgoing): &Content, pair: &[Leg; 2]) -> Content {
    let (i, j) = match pair {
        [i @ (None, _), j @ (Some(_), _)] | [j @ (Some(_), _), i @ (None, _)] => (i, j),
        [(None, GLUON), j] => (&pair[0], j),
        [j, i] => (i, j),
    };
    let mut incoming = [*a, *b];
    let mut outgoing = outgoing.clone();
    let mut take = |pdg: i64| {
        let n = outgoing.iter().position(|&p| p == pdg).unwrap();
        outgoing.remove(n);
    };
    take(i.1);
    let mother = mother(i.1, *j);
    match j.0 {
        Some(beam) => incoming[beam] = mother,
        None => {
            take(j.1);
            outgoing.push(mother);
        }
    }
    outgoing.sort_unstable();
    (incoming, outgoing)
}

fn integers(value: &Value) -> Vec<i64> {
    let all = value.as_array().unwrap().iter();
    all.map(|v| v.as_i64().unwrap()).collect()
}

/// The sectors of each directory of a table of the reference.
fn of_the_reference(table: &Value) -> BTreeMap<String, Directory> {
    let of = |rows: &Value| {
        let mut directory = Directory::default();
        for row in rows.as_array().unwrap() {
            // From 1 there.
            let [i, j] = [0, 1].map(|n| integers(&row["ij"])[n] as usize - 1);
            let copies = match row.get("flavours") {
                Some(copies) => copies.as_array().unwrap().iter().map(integers).collect(),
                None => vec![integers(&row["real"])],
            };
            for real in copies {
                let born = born_of(&real, i, j);
                directory.borns.insert(born.clone());
                let entry = Entry {
                    born,
                    i: real[i],
                    j: leg(&real, j),
                    real: content(&real),
                };
                let pairs = row["pairs"].as_array().unwrap().iter().map(|pair| {
                    let pair = integers(pair);
                    (pair[0] as usize - 1, pair[1] as usize - 1)
                });
                let properties = Properties {
                    pairs: sorted_pairs(&real, pairs),
                    symmetry: row["symmetry"].as_f64().unwrap(),
                    soft: row["color_links"].as_bool().unwrap(),
                };
                let before = directory.sectors.insert(entry.clone(), properties);
                assert!(before.is_none(), "{entry:?} twice in the reference");
            }
        }
        directory
    };
    let directories = table.as_object().unwrap().iter();
    directories
        .map(|(name, rows)| (name.clone(), of(rows)))
        .collect()
}

/// The sectors of each Born that is evaluated, with its copies.
fn of_a_process(process: &FksProcess) -> Vec<Directory> {
    let of = |term: &BornTerm| {
        let mut directory = Directory::default();
        for copy in term.copies() {
            let renamed = |pdg: &[i64], map: &FlavourMap| -> Vec<i64> {
                pdg.iter().map(|&pdg| map.apply(pdg)).collect()
            };
            let born = content(&renamed(term.legs().pdg(), copy));
            assert!(directory.borns.insert(born.clone()), "{born:?} twice");
            for sector in term.sectors() {
                let sector = sector.sector();
                let real = renamed(sector.real.pdg(), copy);
                let entry = Entry {
                    born: born.clone(),
                    i: real[sector.i()],
                    j: leg(&real, sector.j),
                    real: content(&real),
                };
                let properties = Properties {
                    pairs: sorted_pairs(&real, sector.singular_pairs.iter().copied()),
                    symmetry: sector.multiplicity,
                    soft: sector.is_soft_singular(),
                };
                let before = directory.sectors.insert(entry.clone(), properties);
                assert!(before.is_none(), "{entry:?} twice");
            }
        }
        directory
    };
    process.borns().iter().map(of).collect()
}

/// The counts of a census, to be read.
fn counts<'a>(directories: impl Iterator<Item = &'a Directory>) -> [usize; 4] {
    let (mut evaluated, mut borns, mut sectors) = (0, 0, 0);
    let mut reals = BTreeSet::new();
    for directory in directories {
        evaluated += 1;
        borns += directory.borns.len();
        sectors += directory.sectors.len();
        reals.extend(directory.sectors.keys().map(|entry| &entry.real));
    }
    [evaluated, borns, reals.len(), sectors]
}

/// Every difference between the two, in words.
fn differences(ours: &[Directory], theirs: &BTreeMap<String, Directory>) -> Vec<String> {
    let mut found = Vec::new();
    let mut met = BTreeSet::new();
    for (name, their) in theirs {
        let first = their.borns.first().unwrap();
        let Some(n) = ours.iter().position(|our| our.borns.contains(first)) else {
            found.push(format!("{name}: no Born {first:?} here"));
            continue;
        };
        let our = &ours[n];
        met.insert(n);
        if our.borns != their.borns {
            let (a, b) = (&our.borns, &their.borns);
            found.push(format!("{name}: stands for {a:?} here and {b:?} there"));
        }
        for (entry, properties) in &their.sectors {
            match our.sectors.get(entry) {
                None => found.push(format!("{name}: no sector {entry:?} here")),
                Some(here) if here != properties => {
                    found.push(format!(
                        "{name}: {entry:?}: {here:?} here, {properties:?} there"
                    ));
                }
                Some(_) => {}
            }
        }
        let only_here = our
            .sectors
            .keys()
            .filter(|e| !their.sectors.contains_key(e));
        found.extend(only_here.map(|entry| format!("{name}: no sector {entry:?} there")));
    }
    let rest = (0..ours.len()).filter(|n| !met.contains(n));
    found.extend(rest.map(|n| format!("no directory for {:?}", ours[n].borns)));
    found
}

fn sets(line: &str) -> (Vec<DiagramSet>, EvaluatedModel) {
    let model = sm_model(SMRestrict::Default);
    let card = parse_proc_card(&format!("generate {line}"), &ParsingOptions::default()).unwrap();
    let sets = generate_from_proc_card(&card, &model).unwrap();
    (sets, EvaluatedModel::from_model(model))
}

fn folded(line: &str) -> FksProcess {
    let (sets, evaluated) = sets(line);
    FksProcess::folded(&sets, &evaluated, &Left).unwrap()
}

fn reference() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../validation/nlo")
}

fn read(name: &str) -> Value {
    let text = std::fs::read_to_string(reference().join(name)).unwrap();
    serde_json::from_str(&text).unwrap()
}

/// Ours and the reference's census of a process, which have to be the same.
fn compare(line: &str, table: &Value) -> [usize; 4] {
    let ours = of_a_process(&folded(line));
    let theirs = of_the_reference(table);
    let [here, there] = [counts(ours.iter()), counts(theirs.values())];
    println!("{line}: [evaluated, Borns, reals, sectors] {here:?} here, {there:?} there");
    let found = differences(&ours, &theirs);
    assert!(
        found.is_empty(),
        "{line}: {} differences\n{}",
        found.len(),
        found.join("\n")
    );
    here
}

/// Every process of the tables `validation/nlo/fks/sectors*.json`.
///
/// Catches a Born, real process or sector too many or too few, a pair missing in the
/// denominator of `S_ij`, a wrong symmetry factor, and flavours summed in one code that
/// are apart in the other. Cannot see a matrix element, nor which of several identical
/// legs is meant.
#[test]
fn processes_are_made_of_what_the_generated_code_has() {
    let mut compared = BTreeSet::new();
    for file in std::fs::read_dir(reference().join("fks")).unwrap() {
        let name = file.unwrap().file_name().into_string().unwrap();
        if !(name.starts_with("sectors") && name.ends_with(".json")) {
            continue;
        }
        for (process, table) in read(&format!("fks/{name}"))["processes"]
            .as_object()
            .unwrap()
        {
            let (line, census) = match process.trim_end_matches("_nobt") {
                "ll" => ("p p > e+ e-", [4, 8, 24, 32]),
                "llj" => ("p p > e+ e- j", [12, 24, 116, 264]),
                "lljj" => (TWO_JETS, [46, 116, 180, 944]),
                other => panic!("no process line for {other}"),
            };
            assert_eq!(compare(line, table), census);
            compared.insert(process.clone());
        }
    }
    println!("{compared:?}");
    assert!(compared.len() >= 4);
}

const TWO_JETS: &str = "p p > e+ e- j j";

/// What the squared amplitudes of two jets are multiplied by, and the densities that a
/// Born, and each of its sectors, is summed over.
///
/// Catches a wrong average over spins and colours, a wrong factor for identical particles
/// of a Born or a real process, and a product of densities that is missing, twice, or of
/// other partons. Cannot see at which fractions and scales the densities are taken.
#[test]
fn factors_and_luminosities_of_two_jets_are_those_of_the_generated_code() {
    let reference = read("fks/sectors_two_jets.json");
    let number = |value: &Value| value.as_f64().unwrap();
    let copies = |value: &Value| -> Vec<Vec<i64>> {
        value.as_array().unwrap().iter().map(integers).collect()
    };
    // The incoming partons of each copy.
    let incoming = |mut all: Vec<[i64; 2]>| {
        all.sort_unstable();
        all
    };
    let close = |a: f64, b: f64| (a / b - 1.0).abs() < 1e-12;
    let process = folded(TWO_JETS);
    let (mut products_of_borns, mut products, mut lumped) = (0, 0, 0);
    for (directory, born) in reference["borns"]["lljj"].as_object().unwrap() {
        let flavours = copies(&born["flavours"]);
        let first = content(&flavours[0]);
        let term = (process.borns().iter())
            .find(|term| {
                let of = |map: &FlavourMap| -> Vec<i64> {
                    term.legs().pdg().iter().map(|&p| map.apply(p)).collect()
                };
                term.copies().iter().any(|map| content(&of(map)) == first)
            })
            .unwrap_or_else(|| panic!("no Born {first:?}"));
        let of_copies = |pdg: &[i64]| {
            let maps = term.copies().iter();
            incoming(maps.map(|map| map.incoming([pdg[0], pdg[1]])).collect())
        };
        let theirs = |flavours: &[Vec<i64>]| {
            incoming(flavours.iter().map(|legs| [legs[0], legs[1]]).collect())
        };
        assert_eq!(
            of_copies(term.legs().pdg()),
            theirs(&flavours),
            "{directory}"
        );
        products_of_borns += flavours.len();
        let over_beams = number(&born["spins"]) * number(&born["colours"]);
        let average = over_beams * number(&born["identical"]);
        assert!(close(term.average * average, 1.0), "{directory}");

        let rows = reference["processes"]["lljj"][directory]
            .as_array()
            .unwrap();
        let mut used = 0;
        for row in rows {
            let real = integers(&row["real"]);
            let [i, j] = [0, 1].map(|n| integers(&row["ij"])[n] as usize - 1);
            let flavours = row.get("flavours").map_or(vec![real.clone()], copies);
            // One row can hold what are several sectors here: those of an emitted quark
            // whose flavour the amplitude does not see.
            let renamed = |ours: &SectorTerm, map: &FlavourMap| -> Vec<i64> {
                let pdg = ours.sector().real.pdg().iter();
                pdg.map(|&p| map.apply(p)).collect()
            };
            let found: Vec<_> = (term.sectors().iter())
                .filter(|ours| {
                    let sector = ours.sector();
                    term.copies().iter().any(|map| {
                        let pdg = renamed(ours, map);
                        flavours.iter().any(|real| {
                            content(&pdg) == content(real)
                                && pdg[sector.i()] == real[i]
                                && leg(&pdg, sector.j) == leg(real, j)
                        })
                    })
                })
                .collect();
            let what = format!("{directory}: ({i}, {j}) of {real:?}");
            used += found.len();
            let here = found.iter().flat_map(|ours| {
                let real = ours.sector().real.pdg();
                of_copies(real)
            });
            assert_eq!(incoming(here.collect()), theirs(&flavours), "{what}");
            products += flavours.len();
            lumped += 1;
            let symmetry = number(&row["symmetry"]);
            let average = number(&row["average"]);
            // The counterterms have the average of the Born's beams and the real
            // process's identical particles.
            let colours: f64 = (row["types"].as_array().unwrap()[..2].iter())
                .map(|colour| number(colour).abs())
                .product();
            let identical = average / (4.0 * colours);
            let counter = symmetry / (over_beams * identical);
            for ours in found {
                assert!(close(ours.event_factor, symmetry / average), "{what}");
                assert!(close(ours.counter_factor(), counter), "{what}");
            }
        }
        // No sector here is without a row, or in two.
        assert_eq!(used, term.sectors().len(), "{directory}");
    }
    println!(
        "{products_of_borns} products of densities with {} Borns, {products} with {lumped} \
         sectors",
        process.borns().len()
    );
    assert_eq!([products_of_borns, lumped, products], [116, 364, 944]);
}

/// Subprocesses with two partons that the reference generated alone, and their lines.
const ALONE: [(&str, &str); 7] = [
    ("P0_gu_uemepg_no_bt", "g u > e+ e- u g"),
    ("P0_uu_uuemep_no_bt", "u u > e+ e- u u"),
    ("P0_uux_emepgg_no_bt", "u u~ > e+ e- g g"),
    ("P0_gg_emuuxep_no_bt", "g g > e+ e- u u~"),
    ("P0_uux_emddxep_no_bt", "u u~ > e+ e- d d~"),
    ("P0_ud_udemep_no_bt", "u d > e+ e- u d"),
    ("P0_uux_uuxemep_no_bt", "u u~ > e+ e- u u~"),
];

type Sectors = BTreeMap<Entry, Properties>;

/// A renaming of the partons, with the beams exchanged after it or not.
struct Symmetry {
    /// What the quarks 1 to 4 become; a negative entry is an antiquark.
    quarks: [i64; 4],
    exchange: bool,
}

impl Symmetry {
    /// All that take a process of four massless flavours into itself, if charges do not
    /// matter: the permutations of the flavours, charge conjugation, the beams.
    fn all() -> Vec<Self> {
        let mut all = Vec::new();
        for n in 0..256 {
            let quarks = [0, 2, 4, 6].map(|bit| 1 + ((n >> bit) & 3));
            if BTreeSet::from(quarks).len() == 4 {
                for sign in [1, -1] {
                    all.extend([false, true].map(|exchange| Self {
                        quarks: quarks.map(|q| sign * q),
                        exchange,
                    }));
                }
            }
        }
        all
    }

    fn pdg(&self, pdg: i64) -> i64 {
        match pdg.abs() {
            quark @ 1..=4 => pdg.signum() * self.quarks[quark as usize - 1],
            _ => pdg,
        }
    }

    fn leg(&self, (beam, pdg): Leg) -> Leg {
        let beam = beam.map(|n| if self.exchange { 1 - n } else { n });
        (beam, self.pdg(pdg))
    }

    fn content(&self, ([a, b], outgoing): &Content) -> Content {
        let [a, b] = [*a, *b].map(|pdg| self.pdg(pdg));
        let incoming = if self.exchange { [b, a] } else { [a, b] };
        let mut outgoing: Vec<_> = outgoing.iter().map(|&pdg| self.pdg(pdg)).collect();
        outgoing.sort_unstable();
        (incoming, outgoing)
    }

    fn sectors(&self, sectors: &Sectors) -> Sectors {
        let of = |(entry, properties): (&Entry, &Properties)| {
            let mut pairs: Vec<_> = (properties.pairs.iter())
                .map(|pair| {
                    let mut pair = pair.map(|leg| self.leg(leg));
                    pair.sort_unstable();
                    pair
                })
                .collect();
            pairs.sort_unstable();
            let (mut i, mut j) = (self.pdg(entry.i), self.leg(entry.j));
            // Of a quark pair from an outgoing gluon the antiquark is `i`.
            if j.0.is_none() && i == -j.1 && i > 0 {
                (i, j.1) = (j.1, i);
            }
            let entry = Entry {
                born: self.content(&entry.born),
                real: self.content(&entry.real),
                i,
                j,
            };
            (
                entry,
                Properties {
                    pairs,
                    ..properties.clone()
                },
            )
        };
        sectors.iter().map(of).collect()
    }
}

/// Subprocesses with two partons, each generated alone by both codes, and then the
/// process of all of them here: what it has of each Born is what the reference has of the
/// one alone, with the flavours renamed, the charges conjugated or the beams exchanged.
/// The denominators of `S_ij` have more pairs then, those that lead to another Born of
/// the process; only the ones that lead to the same Born can be compared.
///
/// Catches a wrong number of sectors or a wrong symmetry factor in the whole process, and
/// a pair of the sector's own Born missing. Cannot see what the presence of the other
/// Borns changes in the reference: its further pairs, and the flavours that one evaluation
/// stands for. Has nothing to say about the Borns that no table is of, which it counts.
#[test]
fn two_partons_are_made_of_the_subprocesses_alone() {
    let tables = read("fxfx/sectors.json");
    let tables = &tables["processes"]["two_partons_virtual"];
    assert_eq!(tables.as_object().unwrap().len(), ALONE.len());
    let mut expected: BTreeMap<Content, Sectors> = BTreeMap::new();
    for (directory, line) in ALONE {
        let table = serde_json::json!({ directory: tables[directory] });
        compare(line, &table);
        let alone = of_the_reference(&table).remove(directory).unwrap();
        for symmetry in Symmetry::all() {
            let born = symmetry.content(alone.borns.first().unwrap());
            let sectors = symmetry.sectors(&alone.sectors);
            if let Some(before) = expected.insert(born.clone(), sectors.clone()) {
                assert_eq!(before, sectors, "{born:?}: two ways from {directory}");
            }
        }
    }
    let mut without = BTreeSet::new();
    let (mut borns, mut sectors, mut with_more_pairs) = (0, 0, 0);
    for directory in of_a_process(&folded(TWO_JETS)) {
        for born in &directory.borns {
            let mut ours: Sectors = (directory.sectors.iter())
                .filter(|(entry, _)| entry.born == *born)
                .map(|(entry, properties)| (entry.clone(), properties.clone()))
                .collect();
            for (entry, properties) in &mut ours {
                let all = properties.pairs.len();
                (properties.pairs).retain(|pair| born_of_pair(&entry.real, pair) == *born);
                with_more_pairs += usize::from(properties.pairs.len() < all);
            }
            match expected.remove(born) {
                Some(theirs) => {
                    assert_eq!(ours, theirs, "{born:?}");
                    borns += 1;
                    sectors += ours.len();
                }
                None => {
                    without.insert(born.clone());
                }
            }
        }
    }
    println!(
        "{borns} Borns with {sectors} sectors; {} without a table; {with_more_pairs} of all \
         sectors have pairs of another Born",
        without.len()
    );
    assert!(expected.is_empty(), "not reached: {:?}", expected.keys());
    // A quark and the antiquark of another flavour.
    for ([a, b], _) in &without {
        assert!(a * b < 0 && a != &-b, "no table for {a} {b}");
    }
    assert_eq!([borns, without.len()], [92, 24]);
}

/// The real processes that the sectors of the Borns reach are all the processes with one
/// more jet that have a diagram, both orders of the beams, from the ordinary enumeration.
///
/// Catches a real process without a sector, which no check of the sectors by themselves
/// shows. Cannot see one that lacks some of its sectors.
#[test]
fn every_process_with_one_more_jet_is_reached() {
    for (line, more) in [
        ("p p > e+ e-", "p p > e+ e- j"),
        ("p p > e+ e- j", "p p > e+ e- j j"),
        (TWO_JETS, "p p > e+ e- j j j"),
    ] {
        let directories = of_a_process(&folded(line));
        let reached: BTreeSet<Content> = (directories.iter())
            .flat_map(|d| d.sectors.keys().map(|entry| entry.real.clone()))
            .collect();
        let (sets, evaluated) = sets(more);
        let mut all = BTreeSet::new();
        for set in &sets {
            let legs = legs_of(set, evaluated.model());
            let mut pdg = legs.pdg().to_vec();
            all.insert(content(&pdg));
            if set.mirrored {
                pdg.swap(0, 1);
                all.insert(content(&pdg));
            }
        }
        let here = counts(directories.iter());
        println!("{line}: {here:?}, {} processes of {more}", all.len());
        let missing: Vec<_> = all.difference(&reached).collect();
        let extra: Vec<_> = reached.difference(&all).collect();
        assert!(
            missing.is_empty() && extra.is_empty(),
            "{missing:?} {extra:?}"
        );
    }
}

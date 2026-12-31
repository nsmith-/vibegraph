use super::*;

/// One row of a sector list as aMC@NLO writes it (`fks_info.inc`): legs count
/// from 1, incoming first, in its own order.
struct Row {
    i: usize,
    j: usize,
    real: Vec<i64>,
    /// `fks_j_from_i`: for each `i`, the legs it can be singular with.
    denominators: Vec<(usize, Vec<usize>)>,
    multiplicity: f64,
    identical_ratio: f64,
}

/// A leg pair in aMC@NLO's numbering, with aMC@NLO's `i` at `i_theirs`.
fn their_leg(leg: usize, i_theirs: usize, n_real: usize) -> usize {
    match leg + 1 {
        last if last == n_real => i_theirs,
        before if before < i_theirs => before,
        after => after + 1,
    }
}

/// Assert that the sectors of `born` are exactly `rows`: same pair, same real
/// legs, same singular pairs, same factors.
fn assert_rows(found: &BornSectors, rows: &[Row]) {
    assert_eq!(found.sectors.len(), rows.len(), "{}", found.born);
    for row in rows {
        let n = row.real.len();
        let matching: Vec<_> = found
            .sectors
            .iter()
            .filter(|sector| {
                let mut theirs = sector.real.pdg().to_vec();
                let i_pdg = theirs.pop().expect("a real subprocess has legs");
                theirs.insert(row.i - 1, i_pdg);
                theirs == row.real && their_leg(sector.j, row.i, n) == row.j
            })
            .collect();
        let what = format!("{}: ({}, {}) of {:?}", found.born, row.i, row.j, row.real);
        assert_eq!(matching.len(), 1, "{what}");
        let sector = matching[0];
        let pairs: BTreeSet<_> = sector
            .singular_pairs
            .iter()
            .map(|&(k, l)| {
                let (k, l) = (their_leg(k, row.i, n), their_leg(l, row.i, n));
                (k.min(l), k.max(l))
            })
            .collect();
        assert_eq!(pairs.len(), sector.singular_pairs.len(), "{what}: repeated");
        let expected: BTreeSet<_> = row
            .denominators
            .iter()
            .flat_map(|(i, partners)| partners.iter().map(|&l| (l.min(*i), l.max(*i))))
            .collect();
        assert_eq!(pairs, expected, "{what}");
        assert_eq!(sector.multiplicity, row.multiplicity, "{what}");
        assert_eq!(sector.identical_ratio, row.identical_ratio, "{what}");
    }
}

fn row(
    (i, j): (usize, usize),
    real: &[i64],
    denominators: &[(usize, &[usize])],
    multiplicity: f64,
    identical_ratio: f64,
) -> Row {
    Row {
        i,
        j,
        real: real.to_vec(),
        denominators: denominators
            .iter()
            .map(|&(i, partners)| (i, partners.to_vec()))
            .collect(),
        multiplicity,
        identical_ratio,
    }
}

const FOUR: [i64; 4] = [1, 2, 3, 4];
const FIVE: [i64; 5] = [1, 2, 3, 4, 5];

/// The Borns of `p p > e- e+`.
fn lepton_pair(flavours: &[i64]) -> Vec<Legs> {
    flavours
        .iter()
        .flat_map(|&q| [(q, -q), (-q, q)])
        .map(|(a, b)| Legs::new(&[a, b], &[11, -11]))
        .collect()
}

/// The Borns of `p p > e- e+ j`, with aMC@NLO's orders of the outgoing legs.
fn lepton_pair_jet(flavours: &[i64]) -> Vec<Legs> {
    flavours
        .iter()
        .flat_map(|&q| [q, -q])
        .flat_map(|q| {
            [
                Legs::new(&[q, -q], &[11, -11, 21]),
                Legs::new(&[q, 21], &[q, 11, -11]),
                Legs::new(&[21, q], &[q, 11, -11]),
            ]
        })
        .collect()
}

fn sectors_of(borns: &[Legs], born: &Legs, flavours: &[i64]) -> BornSectors {
    sectors(borns, flavours)
        .expect("massless Borns")
        .into_iter()
        .find(|found| found.born == *born)
        .expect("the Born is in the list")
}

/// The generated sector list of `p p > e+ e- [QCD]` with four flavours: catches
/// a missing or doubled splitting, a wrong flavour of the incoming parton and a
/// wrong denominator. The factors are all 1 here and test nothing.
#[test]
fn sectors_of_a_lepton_pair() {
    let born = Legs::new(&[2, -2], &[11, -11]);
    let found = sectors_of(&lepton_pair(&FOUR), &born, &FOUR);
    let emission = [2, -2, 11, -11, 21];
    assert_rows(
        &found,
        &[
            row((5, 1), &emission, &[(5, &[1, 2])], 1.0, 1.0),
            row((5, 2), &emission, &[(5, &[1, 2])], 1.0, 1.0),
            row((5, 1), &[21, -2, 11, -11, -2], &[(5, &[1])], 1.0, 1.0),
            row((5, 2), &[2, 21, 11, -11, 2], &[(5, &[2])], 1.0, 1.0),
        ],
    );
}

/// The generated sector list of `u u~ > e- e+ g` within `p p > e+ e- j [QCD]`:
/// catches a denominator that misses the pairs of another Born (the `(5,1)` and
/// `(6,2)` of the four-quark subprocess), a gluon pair counted once, and an
/// identical-particle factor left out.
#[test]
fn sectors_of_a_lepton_pair_and_a_gluon() {
    let born = Legs::new(&[2, -2], &[11, -11, 21]);
    let found = sectors_of(&lepton_pair_jet(&FOUR), &born, &FOUR);
    let gluons = [2, -2, 11, -11, 21, 21];
    let all: [(usize, &[usize]); 2] = [(5, &[1, 2, 6]), (6, &[1, 2, 5])];
    let mut rows = vec![
        row((6, 1), &gluons, &all, 2.0, 0.5),
        row((6, 2), &gluons, &all, 2.0, 0.5),
        row((6, 5), &gluons, &all, 2.0, 0.5),
        row(
            (5, 1),
            &[21, -2, 11, -11, -2, 21],
            &[(5, &[1]), (6, &[1, 2, 5])],
            1.0,
            1.0,
        ),
        row(
            (5, 2),
            &[2, 21, 11, -11, 2, 21],
            &[(5, &[2]), (6, &[1, 2, 5])],
            1.0,
            1.0,
        ),
        row(
            (6, 5),
            &[2, -2, 11, -11, 2, -2],
            &[(5, &[1]), (6, &[2, 5])],
            1.0,
            1.0,
        ),
    ];
    for q in [1, 3, 4] {
        rows.push(row(
            (6, 5),
            &[2, -2, 11, -11, q, -q],
            &[(6, &[5])],
            1.0,
            1.0,
        ));
    }
    assert_rows(&found, &rows);
}

/// The generated sector list of `u g > u e- e+` within `p p > e+ e- j [QCD]`:
/// catches an incoming gluon that does not come from both quarks and
/// antiquarks, and two identical outgoing quarks not counted twice.
#[test]
fn sectors_of_a_lepton_pair_and_a_quark() {
    let born = Legs::new(&[2, 21], &[2, 11, -11]);
    let found = sectors_of(&lepton_pair_jet(&FOUR), &born, &FOUR);
    let emission = [2, 21, 2, 11, -11, 21];
    let all: [(usize, &[usize]); 2] = [(3, &[2]), (6, &[1, 2, 3])];
    let mut rows = vec![
        row((6, 1), &emission, &all, 1.0, 1.0),
        row((6, 2), &emission, &all, 1.0, 1.0),
        row((6, 3), &emission, &all, 1.0, 1.0),
        row(
            (6, 1),
            &[21, 21, 2, 11, -11, -2],
            &[(3, &[1, 2]), (6, &[1, 2])],
            1.0,
            1.0,
        ),
        row(
            (6, 2),
            &[2, -2, 2, 11, -11, -2],
            &[(3, &[1]), (6, &[2, 3])],
            1.0,
            1.0,
        ),
        row(
            (6, 2),
            &[2, 2, 2, 11, -11, 2],
            &[(3, &[1, 2]), (6, &[1, 2])],
            2.0,
            0.5,
        ),
    ];
    for q in [1, 3, 4] {
        for q in [q, -q] {
            rows.push(row(
                (6, 2),
                &[2, q, 2, 11, -11, q],
                &[(3, &[1]), (6, &[2])],
                1.0,
                1.0,
            ));
        }
    }
    assert_rows(&found, &rows);
}

/// Borns with two partons, each generated alone: catches sectors of identical
/// legs that are not merged or merged onto the wrong representative (the last
/// gluon for a gluon `i`, the first for a quark pair), and a pair kept in a
/// denominator though its Born was not asked for.
#[test]
fn sectors_of_two_partons_generated_alone() {
    let gluons = Legs::new(&[2, -2], &[11, -11, 21, 21]);
    let found = sectors_of(std::slice::from_ref(&gluons), &gluons, &FIVE);
    let real = [2, -2, 11, -11, 21, 21, 21];
    let all: [(usize, &[usize]); 3] = [(5, &[1, 2, 6, 7]), (6, &[1, 2, 5, 7]), (7, &[1, 2, 5, 6])];
    let mut rows = vec![
        row((7, 1), &real, &all, 3.0, 1.0 / 3.0),
        row((7, 2), &real, &all, 3.0, 1.0 / 3.0),
        row((7, 6), &real, &all, 6.0, 1.0 / 3.0),
        row(
            (5, 1),
            &[21, -2, 11, -11, -2, 21, 21],
            &[(5, &[1])],
            1.0,
            1.0,
        ),
        row((5, 2), &[2, 21, 11, -11, 2, 21, 21], &[(5, &[2])], 1.0, 1.0),
    ];
    for q in FIVE {
        rows.push(row(
            (6, 5),
            &[2, -2, 11, -11, q, -q, 21],
            &[(6, &[5])],
            1.0,
            2.0,
        ));
    }
    assert_rows(&found, &rows);

    let quarks = Legs::new(&[2, -2], &[11, 1, -1, -11]);
    let found = sectors_of(std::slice::from_ref(&quarks), &quarks, &FIVE);
    let real = [2, -2, 11, 1, -1, -11, 21];
    let all: [(usize, &[usize]); 1] = [(7, &[1, 2, 4, 5])];
    assert_rows(
        &found,
        &[
            row((7, 1), &real, &all, 1.0, 1.0),
            row((7, 2), &real, &all, 1.0, 1.0),
            row((7, 4), &real, &all, 1.0, 1.0),
            row((7, 5), &real, &all, 1.0, 1.0),
            row(
                (7, 1),
                &[21, -2, 11, 1, -1, -11, -2],
                &[(7, &[1])],
                1.0,
                1.0,
            ),
            row((7, 2), &[2, 21, 11, 1, -1, -11, 2], &[(7, &[2])], 1.0, 1.0),
        ],
    );
}

/// The two directions of a splitting are written separately; each sector's pair
/// must merge back into the Born leg it came from. Catches a flavour or
/// antiparticle error in either.
#[test]
fn every_pair_merges_into_its_mother() {
    for BornSectors { born, sectors } in
        sectors(&lepton_pair_jet(&FIVE), &FIVE).expect("massless Borns")
    {
        for sector in sectors {
            let merge = if sector.is_initial() {
                merge_initial
            } else {
                merge_final
            };
            assert_eq!(
                merge(sector.j_pdg(), sector.i_pdg()),
                Some(born.pdg()[sector.j])
            );
            assert!(sector.singular_pairs.contains(&(sector.j, sector.i())));
        }
    }
}

/// What the conventions do not cover is refused.
#[test]
fn unsupported_borns_are_refused() {
    let decay = Legs::new(&[23], &[1, -1]);
    assert_eq!(
        sectors(std::slice::from_ref(&decay), &FIVE),
        Err(SectorError::NotTwoIncoming(decay))
    );
    let legs = Legs::new(&[2, -2], &[6, -6]);
    assert_eq!(
        sectors(std::slice::from_ref(&legs), &FIVE),
        Err(SectorError::MassiveQuark { legs, pdg: 6 })
    );
}

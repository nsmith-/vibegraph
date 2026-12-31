//! The counterterm's pieces against aMC@NLO, record by record.
//!
//! `validation/nlo/mcatnlo/` holds what its integrator, in event mode for Pythia 8,
//! computed at single points of `p p > e+ e-` and `p p > e+ e- j` at next-to-leading
//! order; the `README.md` there describes the fields. Each comparison takes its inputs
//! from the reference, so that one piece is tested without the others. Inputs are
//! printed in full there and everything else to 13 digits.
//!
//! No point has a Born with more than one leading flow, a pair of gluons joined by both
//! their lines, a Born that fails the cuts, or a momentum of the real event that does
//! not exist. Nothing here says anything about those.
//!
//! Every test prints its largest deviations under `--nocapture`, and pins how many
//! comparisons had a nonzero reference, so that none passes on zeros.

use std::collections::BTreeMap;
use std::f64::consts::PI;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::Deserialize;

use super::colour::{
    azimuthal_born, colour_partners, final_emission_direction, initial_emission_direction,
    BornColour,
};
use super::kernel::{final_state, initial_state, ShowerKernel};
use super::modulation::{no_emission, starting_scale_damping, CornerFactors, CornerParameters};
use super::scale::{reference_scale, EventKind, ScaleRange, ShowerScales};
use super::shower::{is_reachable, EmissionBounds, Emitter, Radiation, ShowerVariables};
use crate::helas::eval::{BoundAmplitude, ScratchSpace};
use crate::helas::repr::lorentz::LorentzVector;
use crate::jets::{Algorithm, JetDefinition};
use crate::nlo::dipole::kernels::{FinalSplitting, InitialSplitting};
use crate::nlo::dipole::kinematics::massless_dot;
use crate::nlo::subtraction::{Legs, Subprocesses};
use crate::ufo::slha::ParamCard;
use crate::ufo::sm::{sm_model, SMRestrict};
use crate::ufo::EvaluatedModel;

type Momentum = LorentzVector<f64>;

const COLLIDER_ENERGY: f64 = 13000.0;
/// MadGraph's kernels are zero for a smaller `ξ`; those here are not.
const NO_KERNEL: f64 = 1e-6;
/// Below this in `ξ` or `1 − y` MadGraph describes an outgoing emitter by leading forms.
const LEADING_FORMS: f64 = 1e-5;

#[derive(Deserialize)]
struct File {
    scales: Couplings,
    runs: Vec<Run>,
}

#[derive(Deserialize)]
struct Couplings {
    g: f64,
}

#[derive(Deserialize)]
struct Run {
    subprocess: String,
    born_flavours: Vec<Vec<i64>>,
    flows: Vec<Vec<[u32; 2]>>,
    points: Vec<Point>,
}

#[derive(Deserialize)]
struct Point {
    index: u32,
    born_momenta: Vec<[f64; 4]>,
    sectors: Vec<Sector>,
}

#[derive(Deserialize)]
struct Sector {
    sector: u32,
    i: usize,
    j: usize,
    pdg: Vec<i64>,
    xi: f64,
    y: f64,
    momenta: Vec<[f64; 4]>,
    kinematics: Energies,
    born: BornRecord,
    draws: Vec<Draw>,
    pt_hard: Option<serde::de::IgnoredAny>,
    shower: Option<Shower>,
    partners: Vec<Partner>,
    limits: Vec<Limit>,
    scales: Vec<Written>,
}

#[derive(Deserialize)]
struct Energies {
    s_born: f64,
    s_real: f64,
}

#[derive(Deserialize)]
struct BornRecord {
    born: f64,
    born_tilde: f64,
    iden_comp: f64,
    jamp2: Vec<f64>,
    leading: Vec<u8>,
}

#[derive(Deserialize)]
struct Draw {
    r: f64,
    q_mc: f64,
    ref_scale: f64,
    scale_min: f64,
    scale_max: f64,
    emsca: f64,
}

#[derive(Deserialize)]
struct Shower {
    father: usize,
    m2_recoil: f64,
    q_mc: f64,
    z: f64,
    xi_shower: f64,
    jacobian: f64,
    g_soft: f64,
    g_coll: f64,
    g_azi: f64,
    no_emission: f64,
}

#[derive(Deserialize)]
struct Partner {
    partner: usize,
    live: u8,
    kernel: f64,
    kernel_azimuthal: f64,
    damping: f64,
    flows: Vec<PartnerFlow>,
    mc: f64,
}

#[derive(Deserialize)]
struct PartnerFlow {
    flow: usize,
    n_p: usize,
    born_bar: f64,
    born_bar_tilde: f64,
}

#[derive(Deserialize)]
struct Limit {
    limit: u8,
    replace: f64,
}

#[derive(Deserialize)]
struct Written {
    h_event: u8,
    scalup: f64,
    shower_s: f64,
    shower_h: f64,
    ref_h: f64,
}

fn validation() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../validation/nlo")
}

fn read<T: DeserializeOwned>(name: &str) -> T {
    let text = std::fs::read_to_string(validation().join("mcatnlo").join(name))
        .expect("the reference is committed");
    serde_json::from_str(&text).expect("the reference has these fields")
}

/// One sector of one point, with what it belongs to.
struct Record<'a> {
    g: f64,
    run: &'a Run,
    point: &'a Point,
    sector: &'a Sector,
}

fn for_each_record(mut visit: impl FnMut(&Record, &str)) {
    for name in ["pp_to_ll.json", "pp_to_llj.json"] {
        let file: File = read(name);
        for run in &file.runs {
            for point in &run.points {
                for sector in &point.sectors {
                    let what = format!(
                        "{} point {} sector {}",
                        run.subprocess, point.index, sector.sector
                    );
                    let g = file.scales.g;
                    let record = Record {
                        g,
                        run,
                        point,
                        sector,
                    };
                    visit(&record, &what);
                }
            }
        }
    }
}

/// The sectors for which a counterterm was computed: not those whose emission is harder
/// than the Born's softest jet.
fn for_each_shower(mut visit: impl FnMut(&Record, &Shower, &str)) {
    for_each_record(|record, what| {
        if let Some(shower) = &record.sector.shower {
            visit(record, shower, what);
        }
    });
}

fn vectors(momenta: &[[f64; 4]]) -> Vec<Momentum> {
    momenta
        .iter()
        .map(|&[e, x, y, z]| Momentum::new(e, x, y, z))
        .collect()
}

#[derive(Clone, Copy, Debug)]
enum Kind {
    Initial(InitialSplitting),
    Final(FinalSplitting),
}

impl Record<'_> {
    fn born(&self) -> Vec<Momentum> {
        vectors(&self.point.born_momenta)
    }

    fn real(&self) -> Vec<Momentum> {
        vectors(&self.sector.momenta)
    }

    fn radiation(&self) -> Radiation {
        let p = self.real();
        Radiation {
            s: 2.0 * massless_dot(&p[0], &p[1]),
            xi: self.sector.xi,
            one_minus_y: 1.0 - self.sector.y,
        }
    }

    fn emitter(&self, shower: &Shower) -> Emitter {
        if self.sector.j <= 2 {
            Emitter::Initial
        } else {
            Emitter::Final {
                recoil_m2: shower.m2_recoil,
            }
        }
    }

    fn radiates_gluon(&self) -> bool {
        self.sector.pdg[self.sector.i - 1] == 21
    }

    fn corners(&self) -> CornerFactors {
        CornerParameters::default().at(1.0 - self.sector.xi, self.sector.y, self.radiates_gluon())
    }

    fn splitting(&self) -> Kind {
        let gluon = |leg: usize| self.sector.pdg[leg - 1] == 21;
        let (i, j) = (gluon(self.sector.i), gluon(self.sector.j));
        if self.sector.j <= 2 {
            Kind::Initial(match (j, i) {
                (false, true) => InitialSplitting::QuarkToQuark,
                (false, false) => InitialSplitting::QuarkToGluon,
                (true, false) => InitialSplitting::GluonToQuark,
                (true, true) => InitialSplitting::GluonToGluon,
            })
        } else {
            Kind::Final(match (i, j) {
                (true, true) => FinalSplitting::GluonGluon,
                (true, false) => FinalSplitting::QuarkGluon,
                (false, false) => FinalSplitting::QuarkAntiquark,
                (false, true) => panic!("no sector radiates a quark off a gluon"),
            })
        }
    }

    fn kernel(&self, shower: &Shower) -> ShowerKernel {
        let alpha_s = self.g * self.g / (4.0 * PI);
        match self.splitting() {
            Kind::Initial(splitting) => initial_state(splitting, &self.radiation(), alpha_s),
            Kind::Final(splitting) => {
                final_state(splitting, shower.m2_recoil, &self.radiation(), alpha_s)
            }
        }
    }

    fn range(&self) -> ScaleRange {
        ScaleRange::new(reference_scale(&self.born()[2..]), 1.0, COLLIDER_ENERGY)
    }

    /// The scales that need no draw, from the momenta.
    fn scales(&self) -> ShowerScales {
        let jets: Vec<usize> = (2..self.sector.pdg.len())
            .filter(|&leg| matches!(self.sector.pdg[leg].abs(), 1..=6 | 21))
            .collect();
        let real = self.real();
        let radiated = real[self.sector.i - 1];
        if jets.len() == 1 {
            let kinematics = &self.sector.kinematics;
            return ShowerScales::without_jets(
                kinematics.s_born.sqrt(),
                kinematics.s_real.sqrt(),
                radiated.px().hypot(radiated.py()),
            );
        }
        let resolutions = |partons: Vec<Momentum>| -> Vec<f64> {
            let sequence = JetDefinition::new(Algorithm::Kt, 1.0)
                .unwrap()
                .cluster(&partons);
            (0..partons.len())
                .map(|n| sequence.max_distance_to(n).sqrt())
                .collect()
        };
        // The radiated leg is the last of the real event, so the rest are the Born's.
        let born = self.born();
        let born_jets = jets.iter().filter(|&&leg| leg < born.len());
        ShowerScales::with_jets(
            &resolutions(born_jets.map(|&leg| born[leg]).collect()),
            &resolutions(jets.iter().map(|&leg| real[leg]).collect()),
        )
    }
}

/// The largest deviation of one quantity over all points.
pub(super) struct Worst {
    name: String,
    deviation: f64,
    at: String,
    compared: usize,
    nonzero: usize,
}

impl Worst {
    pub(super) fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            deviation: 0.0,
            at: String::new(),
            compared: 0,
            nonzero: 0,
        }
    }

    /// Adds `|got − want|/scale`.
    pub(super) fn add_scaled(&mut self, got: f64, want: f64, scale: f64, what: &str) {
        let deviation = if got == want {
            0.0
        } else {
            (got - want).abs() / scale
        };
        self.compared += 1;
        self.nonzero += usize::from(want != 0.0);
        // Not `>`, which a NaN would pass.
        if !(deviation <= self.deviation) {
            self.deviation = deviation;
            self.at = format!("{got:e} against {want:e} at {what}");
        }
    }

    /// Adds the deviation relative to the reference.
    pub(super) fn add(&mut self, got: f64, want: f64, what: &str) {
        self.add_scaled(got, want, want.abs(), what);
    }

    /// Asserts the largest deviation, and how many comparisons had a nonzero reference.
    #[track_caller]
    fn within(&self, tolerance: f64, nonzero: usize) {
        assert_eq!(
            self.assert_below(tolerance),
            nonzero,
            "{}: nonzero references",
            self.name
        );
    }

    /// Asserts the largest deviation; how many comparisons had a nonzero reference.
    #[track_caller]
    pub(super) fn assert_below(&self, tolerance: f64) -> usize {
        println!(
            "{:44} {:4} compared, {:4} nonzero, off by {:.1e} (limit {tolerance:.0e}): {}",
            self.name, self.compared, self.nonzero, self.deviation, self.at
        );
        assert!(
            self.deviation <= tolerance,
            "{}: off by {:e}, {}",
            self.name,
            self.deviation,
            self.at
        );
        self.nonzero
    }
}

/// `z`, `ξ_sh`, `J` and the hardness of the emission.
///
/// Where MadGraph uses leading forms, the deviation is measured in units of the `ξ` or
/// `1 − y` they are leading in: they are off by that much, not the functions here, and
/// the unit shows that nothing else is.
///
/// Catches any error in the variables of either emitter. Blind to their use.
#[test]
fn shower_variables() {
    let mut bulk = ["z", "xi_shower", "Jacobian", "hardness"].map(Worst::new);
    let mut corner = ["z", "xi_shower", "Jacobian", "hardness"]
        .map(|name| Worst::new(format!("{name}, corner")));
    for_each_shower(|record, shower, what| {
        let r = record.radiation();
        let emitter = record.emitter(shower);
        let got = emitter.variables(&r);
        let pairs = [
            (got.z, shower.z),
            (got.evolution, shower.xi_shower),
            (got.jacobian, shower.jacobian),
            (got.hardness(), shower.q_mc),
        ];
        let small = r.xi.min(r.one_minus_y);
        let leading = emitter != Emitter::Initial && small < LEADING_FORMS;
        for (n, (got, want)) in pairs.into_iter().enumerate() {
            if leading {
                corner[n].add_scaled(got, want, want * small, what);
            } else {
                bulk[n].add(got, want, what);
            }
        }
    });
    // MadGraph takes `ξ` as `1 − x` for an incoming emitter, which costs it `1e-16/ξ`.
    bulk.iter().for_each(|w| w.within(1e-9, 179));
    corner.iter().for_each(|w| w.within(10.0, 8));
}

/// The dead zone, from the shower's own bounds at the Born.
///
/// Catches a bound missing or too large by the amount that some point lies in between.
/// The bounds that decide here are the S event's scale and half the Born dipole's mass;
/// blind to the global dipole's, the cutoff's and to the `z` range, which exclude no
/// point.
#[test]
fn dead_zones() {
    let (mut live, mut dead) = (0, 0);
    let mut dipole_decides = 0;
    for_each_shower(|record, shower, what| {
        let born = record.born();
        let r = record.radiation();
        let emitter = record.emitter(shower);
        let variables = emitter.variables(&r);
        for partner in &record.sector.partners {
            let bounds = EmissionBounds {
                scale_max: record.range().max,
                s_event: record.scales().s_event,
                born_dipole_m2: 2.0
                    * massless_dot(&born[shower.father - 1], &born[partner.partner - 1]),
            };
            let reachable = is_reachable(emitter, r.s, &variables, &bounds);
            assert_eq!(reachable, partner.live == 1, "{what}, {}", partner.partner);
            *if reachable { &mut live } else { &mut dead } += 1;
            let unbound = EmissionBounds {
                born_dipole_m2: f64::INFINITY,
                ..bounds
            };
            dipole_decides +=
                usize::from(!reachable && is_reachable(emitter, r.s, &variables, &unbound));
        }
    });
    println!("{live} live, {dead} dead, {dipole_decides} by the Born dipole");
    assert_eq!((live, dead), (228, 60));
    assert_eq!(dipole_decides, 6);
}

/// `G_s K` and `G_s G_a K̃` for each splitting, at the live partners.
///
/// MadGraph's zeros at `ξ < 1e-6` are left out. Between there and `1e-5`, and for
/// `1 − y < 1e-5`, an outgoing emitter's kernel is a leading form; its deviation is
/// measured in units of the small variable.
///
/// Catches any error in a kernel, its share of the colour lines included, and in `G_s`
/// and `G_a` where they are not 0 or 1.
#[test]
fn kernels() {
    let mut worst: BTreeMap<String, (Worst, Worst)> = BTreeMap::new();
    let mut corner = Worst::new("kernels in MadGraph's leading forms");
    let mut switched_off = 0;
    for_each_shower(|record, shower, what| {
        let kernel = record.kernel(shower);
        let corners = record.corners();
        let r = record.radiation();
        let name = format!("{:?}", record.splitting());
        let (average, azimuthal) = worst.entry(name.clone()).or_insert_with(|| {
            (
                Worst::new(format!("K, {name}")),
                Worst::new(format!("K~, {name}")),
            )
        });
        for partner in record.sector.partners.iter().filter(|p| p.live == 1) {
            if r.xi < NO_KERNEL {
                assert_eq!((partner.kernel, partner.kernel_azimuthal), (0.0, 0.0));
                switched_off += 1;
                continue;
            }
            let got = [
                corners.soft * kernel.average,
                corners.soft * corners.azimuthal * kernel.azimuthal,
            ];
            let small = r.xi.min(r.one_minus_y);
            if record.sector.j > 2 && small < LEADING_FORMS {
                corner.add_scaled(got[0], partner.kernel, partner.kernel * small, what);
                continue;
            }
            average.add(got[0], partner.kernel, what);
            azimuthal.add(got[1], partner.kernel_azimuthal, what);
        }
    });
    println!("{switched_off} live partners below MadGraph's smallest xi");
    // In the order of the names: final `g→gg`, `g→qq̄`, `q→qg`; initial `g→g`, `g→q`,
    // `q→g`, `q→q`.
    let nonzero = [(7, 3), (21, 9), (3, 0), (14, 4), (24, 0), (96, 36), (18, 0)];
    assert_eq!(worst.len(), nonzero.len(), "splittings reached");
    for ((average, azimuthal), counts) in worst.values().zip(nonzero) {
        average.within(1e-11, counts.0);
        azimuthal.within(1e-11, counts.1);
    }
    corner.within(1e-2, 6);
}

/// `D`, `Π`, and the `G` functions; `G_c` and the products also through the weights
/// with which the FKS limits enter an H event.
///
/// Compared in absolute terms, on functions between 0 and 1. Catches a wrong shape,
/// edge or argument.
#[test]
fn modulations() {
    let [mut soft, mut collinear, mut azimuthal, mut survival, mut damping, mut replaced] =
        ["G_s", "G_c", "G_a", "no emission", "D", "FKS limits in H"].map(Worst::new);
    // Values of `Π` and `D` that are neither 0 nor 1.
    let mut between = [0; 2];
    for_each_record(|record, what| {
        let sector = record.sector;
        let corners = record.corners();
        let range = record.range();
        let hardness = sector.draws[0].q_mc;
        let pi = no_emission(hardness);
        if let Some(shower) = &sector.shower {
            soft.add_scaled(corners.soft, shower.g_soft, 1.0, what);
            collinear.add_scaled(corners.collinear, shower.g_coll, 1.0, what);
            azimuthal.add_scaled(corners.azimuthal, shower.g_azi, 1.0, what);
            survival.add_scaled(pi, shower.no_emission, 1.0, what);
            between[0] += usize::from(pi > 0.0 && pi < 1.0);
        }
        for partner in &sector.partners {
            let d = starting_scale_damping(hardness, &range);
            damping.add_scaled(d, partner.damping, 1.0, what);
            between[1] += usize::from(d > 0.0 && d < 1.0);
        }
        for limit in &sector.limits {
            let soft = (1.0 - corners.soft) * pi;
            let want = match limit.limit {
                0 => soft,
                _ => soft * (1.0 - corners.collinear),
            };
            replaced.add_scaled(want, limit.replace, 1.0, what);
        }
    });
    println!("strictly between 0 and 1: {between:?}");
    assert_eq!(between, [44, 156]);
    soft.within(1e-11, 168);
    collinear.within(1e-11, 181);
    azimuthal.within(1e-11, 55);
    survival.within(1e-11, 149);
    damping.within(1e-11, 278);
    replaced.within(1e-11, 43);
}

/// The range of the starting scale, the scale drawn from it at MadGraph's own uniforms,
/// and what an emission above the range or a vanished counterterm makes of it.
///
/// Catches any error in the reference scale, the range or the draw. The lower end of 10
/// GeV and the width of 20 GeV both occur; the collider energy as an upper end does not.
#[test]
fn drawn_scales() {
    let [mut reference, mut low, mut high, mut drawn] =
        ["reference scale", "lower end", "upper end", "drawn scale"].map(Worst::new);
    let mut above = 0;
    for_each_record(|record, what| {
        let range = record.range();
        for draw in &record.sector.draws {
            reference.add(reference_scale(&record.born()[2..]), draw.ref_scale, what);
            low.add(range.min, draw.scale_min, what);
            high.add(range.max, draw.scale_max, what);
            // No draw is made for an emission above the range.
            let scale = if draw.r < 0.0 {
                range.max
            } else {
                range.draw(draw.r)
            };
            above += usize::from(draw.q_mc >= range.max);
            drawn.add(range.emission_scale(scale, draw.q_mc), draw.emsca, what);
        }
    });
    println!("{above} emissions above the range");
    assert_eq!(above, 31);
    for w in [reference, low, high, drawn] {
        w.within(1e-11, 215);
    }
}

/// The scales that need no draw, from the momenta through this library's `k_T`
/// clustering; the veto on hard emissions; and the scales written to the S and to the H
/// event, with MadGraph's uniforms.
///
/// Catches a wrong resolution, a wrong combination and a wrong bound. The scales are
/// compared before the S event takes that of a drawn sector, which is not a function of
/// one point's scales.
#[test]
fn written_scales() {
    let [mut s_event, mut h_event, mut h_reference, mut s_written, mut h_written] = [
        "shower_S",
        "shower_H",
        "ref_H",
        "scale of the S event",
        "scale of the H event",
    ]
    .map(Worst::new);
    let (mut hard, mut vanished) = (0, 0);
    for_each_record(|record, what| {
        let sector = record.sector;
        let scales = record.scales();
        let range = record.range();
        assert_eq!(
            scales.radiation_is_hardest(),
            sector.pt_hard.is_some(),
            "{what}: veto"
        );
        hard += usize::from(sector.pt_hard.is_some());
        let draw = &sector.draws[0];
        let mut emission_scale = range.emission_scale(draw.emsca, draw.q_mc);
        if sector.shower.is_some() && counterterm(record).iter().sum::<f64>() < 1e-30 {
            emission_scale = range.max;
            vanished += 1;
        }
        for written in &sector.scales {
            let (kind, worst) = match written.h_event {
                0 => (EventKind::S, &mut s_written),
                _ => (EventKind::H, &mut h_written),
            };
            let got = if scales.radiation_is_hardest() {
                scales.written_without_draw(kind)
            } else {
                scales.written(kind, &range, emission_scale)
            };
            worst.add(got, written.scalup, what);
            s_event.add(scales.s_event, written.shower_s, what);
            if kind == EventKind::H {
                h_event.add(scales.h_event, written.shower_h, what);
                h_reference.add(scales.h_reference, written.ref_h, what);
            }
        }
    });
    println!("{hard} hard emissions, {vanished} vanished counterterms");
    assert_eq!((hard, vanished), (28, 68));
    s_event.within(1e-11, 430);
    h_event.within(1e-11, 215);
    h_reference.within(1e-11, 175);
    s_written.within(1e-11, 215);
    h_written.within(1e-11, 215);
}

/// `Θ_c D w_c (G_s K B + G_s G_a K̃ B̃)` of each partner in the reference's order, put
/// together from the functions here; `B` and `B̃` are the reference's.
///
/// Below MadGraph's smallest `ξ` it is zero, as there.
fn counterterm(record: &Record) -> Vec<f64> {
    let sector = record.sector;
    let shower = sector.shower.as_ref().expect("a counterterm");
    let born = record.born();
    let r = record.radiation();
    let emitter = record.emitter(shower);
    let variables: ShowerVariables = emitter.variables(&r);
    let kernel = record.kernel(shower);
    let corners = record.corners();
    let range = record.range();
    let flows = record.run.flows.iter().map(Vec::as_slice).enumerate();
    let partners = colour_partners(flows, 2, shower.father - 1);
    let total: f64 = sector.born.jamp2.iter().sum();
    let shares: Vec<f64> = sector.born.jamp2.iter().map(|j| j / total).collect();
    sector
        .partners
        .iter()
        .map(|listed| {
            let partner = partners
                .iter()
                .find(|p| p.leg == listed.partner - 1)
                .expect("a partner");
            let bounds = EmissionBounds {
                scale_max: range.max,
                s_event: record.scales().s_event,
                born_dipole_m2: 2.0 * massless_dot(&born[shower.father - 1], &born[partner.leg]),
            };
            if r.xi < NO_KERNEL || !is_reachable(emitter, r.s, &variables, &bounds) {
                return 0.0;
            }
            let damping = starting_scale_damping(variables.hardness(), &range);
            let average = kernel.average * sector.born.born;
            let azimuthal = corners.azimuthal * kernel.azimuthal * sector.born.born_tilde;
            damping
                * partner.weight(&shares)
                * sector.born.iden_comp
                * corners.soft
                * (average + azimuthal)
        })
        .collect()
}

/// The whole counterterm of each partner.
///
/// It is zero wherever MadGraph describes an outgoing emitter by leading forms, because
/// `Π` is.
///
/// Catches a factor used twice, left out, or given the wrong argument, which the tests
/// of the single pieces cannot see.
#[test]
fn whole_counterterm() {
    let mut worst = Worst::new("counterterm of a partner");
    for_each_shower(|record, _, what| {
        let pi = no_emission(record.sector.draws[0].q_mc);
        for (got, partner) in counterterm(record).iter().zip(&record.sector.partners) {
            worst.add(pi * got, partner.mc, what);
        }
    });
    worst.within(1e-10, 168);
}

/// Partners and flows, both from the reference's colour labels and from the Born this
/// library compiles for the same legs.
///
/// Catches a wrong joining of labels, and compiled flows that differ from MadGraph's.
/// Blind to the shares of several flows: every Born here has one.
#[test]
fn partners_and_flows() {
    let model = EvaluatedModel::from_model(sm_model(SMRestrict::Default));
    let mut worst = Worst::new("Born of a flow");
    let mut worst_azimuthal = Worst::new("azimuthal Born of a flow");
    let mut compiled = BTreeMap::new();
    for_each_shower(|record, shower, what| {
        let colour = compiled
            .entry(record.run.subprocess.clone())
            .or_insert_with(|| BornColour::new(born_of(record.run, &model).evaluator()));
        let flows = record.run.flows.iter().map(Vec::as_slice).enumerate();
        let labelled = colour_partners(flows, 2, shower.father - 1);
        let mut shares = vec![0.0; colour.leading().len()];
        colour.flow_shares(&record.sector.born.jamp2, &mut shares);
        let leading: Vec<bool> = record.sector.born.leading.iter().map(|&l| l == 1).collect();
        assert_eq!(colour.leading(), leading, "{what}");
        for partners in [&labelled[..], colour.partners(shower.father - 1)] {
            let mut got: Vec<_> = partners
                .iter()
                .map(|p| {
                    (
                        p.leg + 1,
                        p.flows.iter().map(|&(f, n)| (f + 1, n)).collect(),
                    )
                })
                .collect();
            got.sort();
            let mut want: Vec<(usize, Vec<_>)> = record
                .sector
                .partners
                .iter()
                .map(|p| (p.partner, p.flows.iter().map(|f| (f.flow, f.n_p)).collect()))
                .collect();
            want.sort();
            assert_eq!(got, want, "{what}");
        }
        let born = &record.sector.born;
        for flow in record.sector.partners.iter().flat_map(|p| &p.flows) {
            let share = born.iden_comp * shares[flow.flow - 1];
            worst.add(share * born.born, flow.born_bar, what);
            worst_azimuthal.add(share * born.born_tilde, flow.born_bar_tilde, what);
        }
    });
    worst.within(1e-11, 288);
    worst_azimuthal.within(1e-11, 202);
}

fn born_of(
    run: &Run,
    model: &EvaluatedModel,
) -> std::sync::Arc<crate::nlo::subtraction::CorrelatedBorn> {
    let legs = &run.born_flavours[0];
    let jets = legs[2..].iter().filter(|pdg| pdg.abs() < 11 || **pdg == 21);
    let orders = BTreeMap::from([("QCD".into(), jets.count() as u32), ("QED".into(), 2)]);
    Subprocesses::new(model, &orders)
        .born(&Legs::new(&legs[..2], &legs[2..]))
        .unwrap()
        .expect("the Born has a diagram")
}

/// `B̃/B` of a gluon father from this library's amplitudes, contracted with the
/// directions of [`super::colour`], against MadGraph's from its helicity amplitudes and
/// the phase of its spinors.
///
/// Catches the wrong sign, normalisation or direction of the spin-correlated Born, at
/// every angle: the direction off the collinear limit is a convention that no matrix
/// element fixes. Blind to the Born itself, which divides out.
#[test]
fn azimuthal_borns() {
    let card: ParamCard = std::fs::read_to_string(validation().join("amcatnlo/param_card.dat"))
        .expect("the parameters are committed")
        .parse()
        .unwrap();
    let model =
        EvaluatedModel::from_model_card(sm_model(SMRestrict::Default).clone(), &card).unwrap();
    let mut worst = [false, true].map(|incoming| {
        Worst::new(format!(
            "B~/B, {}",
            if incoming { "incoming" } else { "outgoing" }
        ))
    });
    let mut compiled = BTreeMap::new();
    for_each_shower(|record, shower, what| {
        let father = shower.father - 1;
        if record.run.born_flavours[0][father] != 21 {
            assert_eq!(record.sector.born.born_tilde, 0.0, "{what}: a quark father");
            return;
        }
        let born = compiled
            .entry(record.run.subprocess.clone())
            .or_insert_with(|| born_of(record.run, &model));
        let point = record.born();
        let real = record.real();
        let radiated = &real[record.sector.i - 1];
        let incoming = record.sector.j <= 2;
        let direction = if incoming {
            initial_emission_direction(radiated)
        } else {
            final_emission_direction(radiated, &real[record.sector.j - 1], &point[father])
        };
        let bound = BoundAmplitude::bind(born.evaluator(), &model);
        let gluon = born.evaluator().spin_correlated_leg(father).unwrap();
        let mut scratch = ScratchSpace::default();
        let mut pairs = vec![0.0; born.correlations().pairs().len()];
        let along = bound.eval_spin_correlated_m2(
            born.correlations(),
            &gluon,
            &direction,
            &point,
            &mut scratch,
            &mut pairs,
        );
        let m2 = bound.eval_m2(&point, &mut scratch);
        let want = record.sector.born.born_tilde / record.sector.born.born;
        worst[usize::from(incoming)].add_scaled(azimuthal_born(m2, along) / m2, want, 1.0, what);
    });
    worst[0].within(1e-10, 24);
    worst[1].within(1e-10, 77);
}

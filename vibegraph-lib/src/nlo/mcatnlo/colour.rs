//! Who a radiating parton is colour connected to, and what share of the Born each
//! connection gets.
//!
//! The shower radiates from colour lines, so the counterterm is a sum over the leading
//! colour flows of the Born and, in each, over the father's partners. The flows are
//! weighted by Odagiri's prescription (hep-ph/9806531): flow `f` gets
//! `JAMP2_f / Σ_leading JAMP2` of the **full-colour** Born.

use crate::helas::eval::AmplitudeEvaluator;
use crate::helas::repr::lorentz::LorentzVector;

type Momentum = LorentzVector<f64>;

/// The number of colour lines that join legs `a` and `b` in one flow: 0, 1, or 2 for a
/// pair of gluons joined by both their lines.
///
/// `flow` holds each leg's `(colour, anticolour)` labels in the Les Houches convention,
/// the `n_in` incoming legs first. Between legs on one side of the process a line joins
/// a colour to an anticolour; across it, like to like.
pub fn connecting_lines(flow: &[[u32; 2]], n_in: usize, a: usize, b: usize) -> usize {
    if a == b {
        return 0;
    }
    let crossed = (a < n_in) != (b < n_in);
    (0..2)
        .filter(|&slot| {
            let line = flow[a][slot];
            line != 0 && line == flow[b][if crossed { slot } else { 1 - slot }]
        })
        .count()
}

/// A leg that shares colour lines with the father in some leading flow.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ColourPartner {
    /// Position in the Born, incoming legs first, from 0.
    pub leg: usize,
    /// The leading flows in which the two are connected, and by how many lines.
    pub flows: Vec<(usize, usize)>,
}

impl ColourPartner {
    /// `w_c`: the Born's shares of the flows that connect this partner, each times the
    /// number of lines. This is `Σ_f N_p B̄_f / B`, and by construction also
    /// `Σ_f N_p B̃_f / B̃`.
    ///
    /// Summed over the partners of a father it gives the father's number of colour
    /// lines, by which its [kernels](super::kernel) are divided.
    pub fn weight(&self, shares: &[f64]) -> f64 {
        self.flows
            .iter()
            .map(|&(flow, lines)| lines as f64 * shares[flow])
            .sum()
    }
}

/// The colour partners of `father` over `flows`, given with their numbers, in the order
/// they are met (`set_mc_matrices`).
///
/// `compute_xmcsubt_complete` looks the flag of a doubly connected pair up by the flow's
/// position in the partner's list instead of its number. The two agree where the pair's
/// flows are numbered from the first one, as they are for a Born with two gluons and no
/// other coloured leg.
pub fn colour_partners<'a>(
    flows: impl IntoIterator<Item = (usize, &'a [[u32; 2]])>,
    n_in: usize,
    father: usize,
) -> Vec<ColourPartner> {
    let mut partners: Vec<ColourPartner> = Vec::new();
    for (index, flow) in flows {
        for leg in 0..flow.len() {
            let lines = connecting_lines(flow, n_in, father, leg);
            if lines == 0 {
                continue;
            }
            match partners.iter_mut().find(|p| p.leg == leg) {
                Some(partner) => partner.flows.push((index, lines)),
                None => partners.push(ColourPartner {
                    leg,
                    flows: vec![(index, lines)],
                }),
            }
        }
    }
    partners
}

/// The leading colour flows of a Born and every leg's partners in them.
#[derive(Clone, Debug)]
pub struct BornColour {
    leading: Vec<bool>,
    partners: Vec<Vec<ColourPartner>>,
}

impl BornColour {
    /// Read off a compiled Born. A flow is leading if one of the integration
    /// configurations reaches it at the highest power of `N_c` (`icolamp`).
    pub fn new(born: &AmplitudeEvaluator) -> Self {
        let tags = born.color_flow_tags();
        let leading: Vec<bool> = (0..born.n_flows())
            .map(|f| (0..born.n_configs()).any(|c| born.config_flows(c)[f]))
            .collect();
        let partners = (0..born.n_ext())
            .map(|father| {
                let flows = (0..leading.len())
                    .filter(|&f| leading[f])
                    .map(|f| (f, tags.flow(f)));
                colour_partners(flows, born.n_in(), father)
            })
            .collect();
        Self { leading, partners }
    }

    /// Per flow of the evaluator, whether it is a leading one.
    pub fn leading(&self) -> &[bool] {
        &self.leading
    }

    /// The partners of the Born leg `father`; none for a colourless one.
    pub fn partners(&self, father: usize) -> &[ColourPartner] {
        &self.partners[father]
    }

    /// The share of the Born that each flow gets (`get_mbar`), written to `shares`; the
    /// leading-colour Born of a flow is its share times the full-colour Born, and
    /// likewise for the spin-correlated one.
    ///
    /// `jamp2` is what
    /// [`eval_jamp2`](crate::helas::eval::BoundAmplitude::eval_jamp2) gives at the Born
    /// point. The shares of the leading flows sum to 1, those of the others are zero;
    /// all are zero where no leading flow has an amplitude.
    pub fn flow_shares(&self, jamp2: &[f64], shares: &mut [f64]) {
        assert_eq!(
            (jamp2.len(), shares.len()),
            (self.leading.len(), self.leading.len()),
            "one entry per colour flow"
        );
        for ((share, &weight), &leading) in shares.iter_mut().zip(jamp2).zip(&self.leading) {
            *share = if leading { weight } else { 0.0 };
        }
        let total: f64 = shares.iter().sum();
        if total > 0.0 {
            shares.iter_mut().for_each(|share| *share /= total);
        }
    }
}

/// The colour flow of a real event that comes from the flow of its Born by the splitting
/// of one leg (`fill_icolor_H` of `add_write_info.f`).
///
/// The `n_in` incoming legs are first in `flow`. In the result the sister `j`, of flavour
/// `sister`, has the place of `father`, and `i`, of flavour `radiated`, is the last leg. A
/// splitting has one flow at leading colour, but for a gluon into two gluons, which has
/// two: `i` takes over the anticolour line of the father, or if `along_colour` his colour
/// line.
pub fn emission_flow(
    flow: &[[u32; 2]],
    n_in: usize,
    father: usize,
    radiated: i64,
    sister: i64,
    along_colour: bool,
) -> Vec<[u32; 2]> {
    const GLUON: i64 = 21;
    let new = flow.iter().flatten().max().map_or(1, |line| line + 1);
    // An incoming father is an outgoing antiparticle that splits into the antiparticle of
    // the incoming sister.
    let cross = |[colour, anticolour]: [u32; 2]| {
        if father < n_in {
            [anticolour, colour]
        } else {
            [colour, anticolour]
        }
    };
    let is_quark = |pdg: i64, crossed: bool| (pdg > 0) != crossed;
    let [colour, anticolour] = cross(flow[father]);
    // Of a gluon and a quark, or antiquark, that a quark turned into.
    let with_gluon = |quark: bool| {
        if quark {
            ([colour, new], [new, 0])
        } else {
            ([new, anticolour], [0, new])
        }
    };
    let (of_radiated, of_sister) = match (radiated == GLUON, sister == GLUON) {
        (true, true) if along_colour => ([colour, new], [new, anticolour]),
        (true, true) => ([new, anticolour], [colour, new]),
        (true, false) => with_gluon(is_quark(sister, father < n_in)),
        (false, true) => {
            let (gluon, quark) = with_gluon(is_quark(radiated, false));
            (quark, gluon)
        }
        (false, false) if is_quark(radiated, false) => ([colour, 0], [0, anticolour]),
        (false, false) => ([0, anticolour], [colour, 0]),
    };
    let mut real = flow.to_vec();
    real[father] = cross(of_sister);
    real.push(of_radiated);
    real
}

/// The spin-correlated Born `B̃ = B/2 − B(q)` that `K̃` multiplies, from the Born and
/// its value `along_direction = B(q)` with the father gluon's spin contracted with the
/// unit vector `q` of the emission
/// ([`eval_spin_correlated_m2`](crate::helas::eval::BoundAmplitude::eval_spin_correlated_m2)).
///
/// It is minus the part of the Born that turns with twice the emission's azimuth, and
/// vanishes on average over it. aMC@NLO forms it from the product of the father's two
/// helicity amplitudes times the phase `⟨ij⟩/[ij]` (`get_mbar`); the vectors `q` below
/// carry that phase.
pub fn azimuthal_born(born: f64, along_direction: f64) -> f64 {
    0.5 * born - along_direction
}

/// The unit vector along the transverse momentum of an emission from an incoming gluon,
/// to contract the Born gluon's spin with.
///
/// `radiated` is the radiated parton of the real event in a frame with the beams along
/// `z`; `q` is orthogonal to both.
pub fn initial_emission_direction(radiated: &Momentum) -> Momentum {
    let [x, y] = unit(radiated.px(), radiated.py());
    Momentum::new(0.0, x, y, 0.0)
}

/// The unit vector along the relative transverse momentum of an outgoing pair, to
/// contract the spin of the Born gluon `father` with.
///
/// All momenta in the partonic centre-of-mass frame, the beams along `z`. Away from the
/// collinear limit the direction is a convention, and this is aMC@NLO's, whose phase
/// `⟨ij⟩/[ij]` between HELAS spinors is that of the relative transverse momentum
/// `p_i⊥ p_j⁺ − p_j⊥ p_i⁺` on the light cone, `p⁺ = E + p_z`. `q` is the vector of that
/// transverse part with `q⁺ = 0` and `q·father = 0`.
pub fn final_emission_direction(
    radiated: &Momentum,
    sister: &Momentum,
    father: &Momentum,
) -> Momentum {
    let plus = |p: &Momentum| p.e() + p.pz();
    let relative = *radiated * plus(sister) + *sister * -plus(radiated);
    let [x, y] = unit(relative.px(), relative.py());
    // A father exactly along −z has no such gauge, nor does it need one.
    let along = x * father.px() + y * father.py();
    let time = if along == 0.0 {
        0.0
    } else {
        along / plus(father)
    };
    Momentum::new(time, x, y, -time)
}

/// The unit vector along `(x, y)`; the first axis where there is no direction.
fn unit(x: f64, y: f64) -> [f64; 2] {
    let norm = x.hypot(y);
    if norm > 0.0 {
        [x / norm, y / norm]
    } else {
        [1.0, 0.0]
    }
}

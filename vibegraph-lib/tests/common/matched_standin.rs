//! An [`EventIntegrand`] whose cross sections are known in closed form, for the
//! event chain of a matched cross section. It is written against the public
//! interface only, so it is also the smallest complete example of an
//! implementation.
//!
//! Each part is a sum of contributions `i`, one per combination of flavours,
//!
//! ```text
//! w_i(x, y) = amplitude_i · (x − cut_i) · (½ + y),
//! ```
//!
//! in pb over the unit square, constant in every other coordinate. Contributions
//! of one part differ in sign over part of the range of `x`, as those of a matched
//! cross section do. `∫(½ + y) dy = 1`, so
//!
//! ```text
//! σ_i = amplitude_i (½ − cut_i),   σ_abs,i = |amplitude_i| (cut_i² + (1 − cut_i)²)/2,
//! ```
//!
//! and a part's `σ` and `σ_abs` are the sums of these.
//!
//! The events are `p p → e+ e−` with zero to two partons: massless, on shell, with
//! the pair's mass a function of `x` and its rapidity one of `y`, so that a
//! distribution of the events tests the weight's shape.

use vibegraph::artifact::{EmbeddedModel, PdfInput, RunInputs};
use vibegraph::nlo::events::artifact::{MatchedSetup, Merging, Virtuals};
use vibegraph::nlo::events::{
    signed_pick, CandidateError, CandidateLeg, CandidateResonance, EventCandidate, EventIntegrand,
    EventPart, LABEL_DRAWS,
};
use vibegraph::nlo::fxfx::scales::Matching;
use vibegraph::nlo::mcatnlo::scale::EventKind;
use vibegraph::phasespace::GEV2_TO_PB;
use vibegraph::runcard::RunCard;
use vibegraph::ufo::loaded::LoadedModel;
use vibegraph::ufo::sm::SMRestrict;
use vibegraph::unweight::ChannelIntegrand;

/// One combination of flavours: the incoming partons and the outgoing quark.
#[derive(Clone, Copy, Debug)]
pub struct Contribution {
    pub incoming: [i32; 2],
    pub quark: Option<i32>,
    pub amplitude: f64,
    pub cut: f64,
}

impl Contribution {
    fn weight(&self, x: f64, y: f64) -> f64 {
        self.amplitude * (x - self.cut) * (0.5 + y)
    }
    pub fn sigma(&self) -> f64 {
        self.amplitude * (0.5 - self.cut)
    }
    pub fn sigma_abs(&self) -> f64 {
        self.amplitude.abs() * (self.cut * self.cut + (1.0 - self.cut).powi(2)) / 2.0
    }
    /// `σ` below `x = to`.
    pub fn sigma_below(&self, to: f64) -> f64 {
        self.amplitude * (to * to / 2.0 - self.cut * to)
    }
}

#[derive(Clone, Debug)]
pub struct StandInPart {
    pub kind: EventKind,
    pub born_multiplicity: u32,
    /// The share of the part each of its channels integrates.
    pub channels: Vec<f64>,
    pub contributions: Vec<Contribution>,
}

impl StandInPart {
    pub fn sigma(&self) -> f64 {
        self.contributions.iter().map(Contribution::sigma).sum()
    }
    pub fn sigma_abs(&self) -> f64 {
        self.contributions.iter().map(Contribution::sigma_abs).sum()
    }
    /// Final-state partons: an H event has one more than the Born process.
    fn partons(&self) -> usize {
        self.born_multiplicity as usize + usize::from(self.kind == EventKind::H)
    }
}

#[derive(Clone, Debug)]
pub struct StandIn {
    pub parts: Vec<StandInPart>,
    /// Makes [`EventIntegrand::candidate`] fail.
    pub no_events: bool,
}

/// The pair's mass at `x`, in GeV.
pub fn pair_mass(x: f64) -> f64 {
    66.0 + 50.0 * x
}

fn contribution(incoming: [i32; 2], quark: Option<i32>, amplitude: f64, cut: f64) -> Contribution {
    Contribution {
        incoming,
        quark,
        amplitude,
        cut,
    }
}

fn born_part(jets: u32, scale: f64) -> [StandInPart; 2] {
    [
        StandInPart {
            kind: EventKind::S,
            born_multiplicity: jets,
            channels: vec![0.7, 0.3],
            contributions: vec![
                contribution([2, -2], None, 3000.0 * scale, 0.1),
                contribution([-1, 1], None, -800.0 * scale, 0.8),
            ],
        },
        StandInPart {
            kind: EventKind::H,
            born_multiplicity: jets,
            channels: vec![1.0],
            contributions: vec![
                contribution([2, -2], None, -600.0 * scale, 0.7),
                contribution([21, 1], Some(1), 500.0 * scale, 0.9),
                contribution([-3, 21], Some(-3), 400.0 * scale, 0.2),
            ],
        },
    ]
}

impl StandIn {
    /// S and H events of one Born multiplicity.
    pub fn unmerged() -> Self {
        StandIn {
            parts: born_part(0, 1.0).to_vec(),
            no_events: false,
        }
    }

    /// Zero and one jet.
    pub fn merged() -> Self {
        let mut parts = born_part(0, 1.0).to_vec();
        parts.extend(born_part(1, 0.4));
        StandIn {
            parts,
            no_events: false,
        }
    }

    /// `σ` about a fiftieth of `σ_abs`.
    pub fn cancelling() -> Self {
        let mut out = Self::unmerged();
        for c in out.parts.iter_mut().flat_map(|p| &mut p.contributions) {
            c.amplitude = c.amplitude.abs();
            c.cut = 0.49;
        }
        out
    }

    pub fn sigma(&self) -> f64 {
        self.parts.iter().map(StandInPart::sigma).sum()
    }
    pub fn sigma_abs(&self) -> f64 {
        self.parts.iter().map(StandInPart::sigma_abs).sum()
    }

    /// The part of `channel`, and the channel's share of it.
    pub fn part(&self, mut channel: usize) -> (&StandInPart, f64) {
        for part in &self.parts {
            match part.channels.get(channel) {
                Some(share) => return (part, *share),
                None => channel -= part.channels.len(),
            }
        }
        panic!("no such channel")
    }

    /// The part's contributions at a point, in pb.
    pub fn weights(part: &StandInPart, u: &[f64]) -> Vec<f64> {
        part.contributions
            .iter()
            .map(|c| c.weight(u[0], u[1]))
            .collect()
    }
}

impl ChannelIntegrand for StandIn {
    fn channel_count(&self) -> usize {
        self.parts.iter().map(|p| p.channels.len()).sum()
    }

    /// Mass, rapidity and decay angles of the pair; transverse momentum, azimuth
    /// and rapidity of each parton.
    fn channel_grid_ndim(&self, channel: usize) -> usize {
        4 + 3 * self.part(channel).0.partons()
    }

    /// The draw that picks the contribution an event shows.
    fn scale_draw_ndim(&self) -> usize {
        1
    }

    fn value_in_channel(&self, channel: usize, u: &[f64]) -> f64 {
        let (part, share) = self.part(channel);
        signed_pick(&Self::weights(part, u), u[u.len() - 1])
            .map_or(0.0, |pick| pick.value * share / GEV2_TO_PB)
    }
}

impl EventIntegrand for StandIn {
    fn parts(&self) -> Vec<EventPart> {
        self.parts
            .iter()
            .map(|p| EventPart {
                kind: p.kind,
                born_multiplicity: p.born_multiplicity,
                channels: p.channels.len(),
            })
            .collect()
    }

    fn channel_weights(&self) -> Vec<f64> {
        vec![1.0 / self.channel_count() as f64; self.channel_count()]
    }

    fn candidate(
        &self,
        channel: usize,
        u: &[f64],
        labels: &[f64; LABEL_DRAWS],
    ) -> Result<EventCandidate, CandidateError> {
        if self.no_events {
            return Err(CandidateError::Integrand("no event was made".to_string()));
        }
        let (part, _) = self.part(channel);
        let pick = signed_pick(&Self::weights(part, u), u[u.len() - 1])
            .ok_or_else(|| CandidateError::Integrand("the point has no weight".to_string()))?;
        let shown = part.contributions[pick.index];

        let jets: Vec<[f64; 4]> = u[4..4 + 3 * part.partons()]
            .as_chunks::<3>()
            .0
            .iter()
            .map(|v| {
                let (pt, phi) = (10.0 + 90.0 * v[0], std::f64::consts::TAU * v[1]);
                massless(
                    pt * phi.cos(),
                    pt * phi.sin(),
                    pt * (4.0 * v[2] - 2.0).sinh(),
                )
            })
            .collect();
        let leptons = pair(u, &jets);
        let total = |c: usize| -> f64 { leptons.iter().chain(&jets).map(|p| p[c]).sum() };
        let (forward, backward) = ((total(0) + total(3)) / 2.0, (total(0) - total(3)) / 2.0);

        let colours = colour_lines(shown.incoming, jets.len(), labels[0] < 0.5);
        let leg = |pdg: i32, momentum: [f64; 4], color: [i32; 2]| CandidateLeg {
            pdg,
            color,
            momentum,
            mass: 0.0,
        };
        let incoming = [
            leg(
                shown.incoming[0],
                [forward, 0.0, 0.0, forward],
                colours.0[0],
            ),
            leg(
                shown.incoming[1],
                [backward, 0.0, 0.0, -backward],
                colours.0[1],
            ),
        ];
        let mut outgoing = vec![leg(11, leptons[0], [0, 0]), leg(-11, leptons[1], [0, 0])];
        let mut matching = vec![Matching::Colourless; 2];
        for (k, (p, color)) in jets.iter().zip(&colours.1).enumerate() {
            let quark = shown.quark.filter(|_| k == 0);
            outgoing.push(leg(quark.unwrap_or(21), *p, *color));
            matching.push(match quark {
                Some(q) if q < 0 => Matching::Unmatched,
                _ => Matching::Matched,
            });
        }
        let scale = match part.kind {
            EventKind::S => pair_mass(u[0]) * (0.1 + 0.9 * labels[1]),
            EventKind::H => jets.iter().map(|p| p[1].hypot(p[2])).fold(0.0, f64::max),
        };
        Ok(EventCandidate {
            value: self.event_value(channel, u),
            incoming,
            outgoing,
            resonances: vec![CandidateResonance {
                pdg: 23,
                daughters: vec![0, 1],
            }],
            scale,
            matching,
            alpha_qed: 0.0075467711,
            alpha_qcd: 0.118,
        })
    }
}

fn massless(x: f64, y: f64, z: f64) -> [f64; 4] {
    [(x * x + y * y + z * z).sqrt(), x, y, z]
}

/// The two leptons, recoiling against `jets`.
fn pair(u: &[f64], jets: &[[f64; 4]]) -> [[f64; 4]; 2] {
    let mass = pair_mass(u[0]);
    let rapidity = 4.0 * u[1] - 2.0;
    let (x, y) = jets
        .iter()
        .fold((0.0, 0.0), |(x, y), p| (x - p[1], y - p[2]));
    let mt = (mass * mass + x * x + y * y).sqrt();
    let v = [mt * rapidity.cosh(), x, y, mt * rapidity.sinh()];
    let (cos, phi) = (2.0 * u[2] - 1.0, std::f64::consts::TAU * u[3]);
    let sin = (1.0 - cos * cos).sqrt();
    let half = [
        mass / 2.0 * sin * phi.cos(),
        mass / 2.0 * sin * phi.sin(),
        mass / 2.0 * cos,
    ];
    let boosted = |sign: f64| {
        let k = half.map(|c| sign * c);
        let along = (k[0] * v[1] + k[1] * v[2] + k[2] * v[3]) / mass;
        let shift = (mass / 2.0 + along * mass / (v[0] + mass)) / mass;
        massless(
            k[0] + v[1] * shift,
            k[1] + v[2] * shift,
            k[2] + v[3] * shift,
        )
    };
    [boosted(1.0), boosted(-1.0)]
}

/// The incoming legs' and the outgoing partons' colour lines. The partons are
/// gluons in either order along the line between the quark ends, an outgoing quark
/// the first of them.
fn colour_lines(
    incoming: [i32; 2],
    partons: usize,
    reversed: bool,
) -> ([[i32; 2]; 2], Vec<[i32; 2]>) {
    let swap = |c: [i32; 2]| [c[1], c[0]];
    // The quark of the line, incoming, against an incoming antiquark or gluon.
    let quark_first = incoming[0] != 21 && (incoming[1] == 21 || incoming[0] > 0);
    let (quark, other) = if quark_first { (0, 1) } else { (1, 0) };
    let gluon = incoming[other] == 21;
    let gluons = partons - usize::from(gluon);
    let mut beams = [[0; 2]; 2];
    beams[quark] = [501, 0];
    let first = if gluon { 502 } else { 501 };
    let mut out: Vec<[i32; 2]> = (0..gluons as i32)
        .map(|k| [first + k, first + k + 1])
        .collect();
    if reversed {
        out.reverse();
    }
    let last = first + gluons as i32;
    if gluon {
        beams[other] = [502, 501];
        out.insert(0, [last, 0]);
    } else {
        beams[other] = [0, last];
    }
    // An incoming antiquark against a gluon is the mirror image.
    if incoming[quark] < 0 {
        beams = beams.map(swap);
        out = out.into_iter().map(swap).collect();
    }
    (beams, out)
}

/// What a run of `integrand` is set up from. No parton densities are read, though
/// the card's beams are protons.
pub fn setup(integrand: &StandIn) -> MatchedSetup {
    let model = LoadedModel::interned_sm(SMRestrict::Default);
    let (run_card, generate) = RunCard::parse("6500.0 = ebeam1\n6500.0 = ebeam2\n10.0 = ptj\n")
        .expect("a run card")
        .split()
        .expect("the card splits");
    let highest = integrand.parts.iter().map(|p| p.born_multiplicity).max();
    MatchedSetup {
        trained: Vec::new(),
        process: "p p > e+ e- [QCD]".to_string(),
        proc_card: "import model sm\ngenerate p p > e+ e- [QCD]\n".to_string(),
        beam_pdg: [2212, 2212],
        model: model.identity.clone(),
        embedded: EmbeddedModel::of(&model),
        virtuals: Virtuals::Analytic,
        param_card: None,
        inputs: RunInputs::with_pdf(PdfInput::None),
        run_card,
        generate,
        merging: highest.filter(|n| *n > 0).map(|n| Merging {
            ptj: 10.0,
            max_multiplicity: n,
        }),
    }
}

//! Which propagators an event record lists as intermediate resonances.
//!
//! MadEvent writes an `ISTUP = 2` record for a propagator of the event's
//! integration configuration (`ICONFIG`) when `cut_bw` (`myamp.f:76`) leaves it
//! flagged `OnBW`, and `addmothers` (`addmothers.f:253`) then gives it its
//! daughters' summed momentum, its virtuality as the mass, the colour its
//! daughters leave open, and the daughters' mother pointers. The flag is:
//!
//! * a timelike line of nonzero width whose invariant mass is inside
//!   `bwcutoff` widths of its pole, `|√p² − M| < bwcutoff·Γ` with `Γ` floored at
//!   `M·small_width_treatment` (`myamp.f:131`), **and** narrow, `Γ/M < 0.1`,
//!   unless a decay chain forces it on shell (`gForceBW = 1`, `myamp.f:136`);
//! * withdrawn from a line with a daughter of its own flavour: always when that
//!   daughter is an external leg, otherwise from whichever of the two a decay
//!   chain does not force, or, when neither is forced, from the one further
//!   from its pole (`myamp.f:146`–`:176`).
//!
//! A decay chain's forced lines always carry the flag inside their windows, and
//! a free line (a `W` inside `t > b e+ ve`) carries it whenever it lands inside
//! its own window, so the records of one subprocess differ from event to event.
//!
//! [`SubprocessResonances`] resolves every configuration's lines once, from the
//! diagram MadGraph writes the configuration from.

use crate::cuts::SMALL_WIDTH_TREATMENT;
use crate::diagrams::diagram::{Diagram, OnShell, PropIdx};
use crate::diagrams::schannel::oriented_s_channel_id;
use crate::helas::eval::AmplitudeEvaluator;
use crate::ufo::{EvaluatedModel, UFOModel};

pub(crate) use super::resonance_color::Unwritten;
use super::resonance_color::{color_pieces, line_colors, ColorLine, ColorPiece};
use super::LhefError;

/// `cut_bw`'s bound on `Γ/M` for a line a decay chain does not force.
const NARROW_WIDTH_RATIO: f64 = 0.1;

/// One timelike propagator of a configuration.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ResonanceLine {
    /// The outgoing legs below the line, bit `k` naming the `k`-th outgoing leg.
    pub slots: u64,
    /// The particle as it flows towards the final state.
    pub pdg: i32,
    /// Its SU(3) representation in the UFO's code (`1`, `3`, `-3`, `8`, …).
    pub color: i32,
    pub(crate) mass: f64,
    /// MadGraph's `prwidth_tmp`: the width floored at `small_width_treatment`
    /// times the mass, `0` for a line without width.
    pub(crate) width: f64,
    /// Whether a decay chain forces the line on shell.
    pub(crate) forced: bool,
}

impl ResonanceLine {
    /// The line's own code and colour.
    pub(crate) fn code(&self) -> LineCode {
        LineCode {
            pdg: self.pdg,
            color: self.color,
        }
    }
}

impl ResonanceLine {
    fn invariant_mass(&self, outgoing: &[[f64; 4]]) -> f64 {
        let p = sum_slots(self.slots, outgoing);
        (p[0] * p[0] - p[1] * p[1] - p[2] * p[2] - p[3] * p[3])
            .max(0.0)
            .sqrt()
    }

    /// Whether the line is inside its window, `|√p² − M| < bwcutoff·Γ`.
    fn in_window(&self, bwcutoff: f64, outgoing: &[[f64; 4]]) -> bool {
        (self.invariant_mass(outgoing) - self.mass).abs() < bwcutoff * self.width
    }
}

/// The sum of the outgoing momenta a slot mask names.
pub(crate) fn sum_slots(slots: u64, outgoing: &[[f64; 4]]) -> [f64; 4] {
    let mut p = [0.0; 4];
    for (k, q) in outgoing.iter().enumerate() {
        if slots & (1u64 << k) != 0 {
            for (sum, component) in p.iter_mut().zip(q) {
                *sum += component;
            }
        }
    }
    p
}

/// Every configuration's timelike lines, for one compiled subprocess.
#[derive(Clone, Debug)]
pub struct SubprocessResonances {
    /// Per configuration, its representative diagram's timelike lines, each
    /// line after every line below it.
    configs: Vec<Vec<ResonanceLine>>,
    /// The colour piece of its diagram each of `configs`' lines is in.
    pieces: Vec<Vec<ColorPiece>>,
    /// The outgoing legs' PDG codes, for the flavour-daughter rule.
    outgoing: Vec<i32>,
    bwcutoff: f64,
    forced: bool,
}

impl SubprocessResonances {
    /// Resolve the lines of every configuration of `eval`, compiled from
    /// `diagrams`.
    pub fn new(
        eval: &AmplitudeEvaluator,
        diagrams: &[Diagram],
        model: &UFOModel,
        evaluated: &EvaluatedModel,
        bwcutoff: f64,
    ) -> Result<Self, LhefError> {
        let n_in = eval.n_in();
        let outgoing = eval.external_particles()[n_in..]
            .iter()
            .enumerate()
            .map(|(k, &id)| {
                let code = model.particle(id).pdg_code;
                i32::try_from(code).map_err(|_| LhefError::PdgOutOfRange {
                    leg: n_in + k,
                    pdg: code,
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        let mut configs = Vec::with_capacity(eval.n_configs());
        let mut pieces = Vec::with_capacity(eval.n_configs());
        for config in 0..eval.n_configs() {
            let (piece, lines) = match eval.config_diagram(config).and_then(|d| diagrams.get(d)) {
                Some(diagram) => {
                    let (props, lines): (Vec<_>, Vec<_>) =
                        timelike_props(diagram, model, evaluated)?
                            .into_iter()
                            .unzip();
                    (color_pieces(diagram, model, &props), lines)
                }
                None => Default::default(),
            };
            configs.push(lines);
            pieces.push(piece);
        }
        let forced = configs.iter().flatten().any(|l| l.forced);
        Ok(SubprocessResonances {
            configs,
            pieces,
            outgoing,
            bwcutoff,
            forced,
        })
    }

    /// Whether any configuration carries a line a decay chain forces.
    #[cfg(test)]
    pub(crate) fn has_forced(&self) -> bool {
        self.forced
    }

    /// Configuration `config`'s timelike lines, children first.
    pub fn lines(&self, config: usize) -> &[ResonanceLine] {
        self.configs.get(config).map(Vec::as_slice).unwrap_or(&[])
    }

    /// The `ICOLUP` pair each of `config`'s [`lines`](Self::lines) carries in an
    /// event whose external legs carry `legs`, in the subprocess's own order with
    /// the incoming legs first. `codes` are the lines' codes in the event's
    /// flavours where they differ from the table's, and `listed` the lines the
    /// event writes.
    ///
    /// An error for a line the event cannot list, saying why. The rules are
    /// [`resonance_color`](super::resonance_color)'s.
    pub(crate) fn line_colors(
        &self,
        config: usize,
        codes: Option<&[LineCode]>,
        listed: &[usize],
        legs: &[[i32; 2]],
    ) -> Vec<Result<[i32; 2], Unwritten>> {
        let pieces = self.pieces.get(config).map_or(&[][..], Vec::as_slice);
        let lines: Vec<ColorLine> = self
            .lines(config)
            .iter()
            .zip(pieces)
            .enumerate()
            .map(|(i, (line, &piece))| ColorLine {
                slots: line.slots,
                rep: codes
                    .and_then(|codes| codes.get(i))
                    .map_or(line.color, |code| code.color),
                piece,
                listed: listed.contains(&i),
            })
            .collect();
        line_colors(&lines, legs, legs.len() - self.outgoing.len())
    }

    /// Whether every forced line of `config` is inside its window at these
    /// outgoing momenta: MadEvent's `cut_bw` on that configuration, which
    /// rejects the point in its channel otherwise.
    pub(crate) fn admits(&self, config: usize, outgoing: &[[f64; 4]]) -> bool {
        self.lines(config)
            .iter()
            .filter(|l| l.forced)
            .all(|l| l.in_window(self.bwcutoff, outgoing))
    }

    /// Zero the `AMP2` share of every configuration that does not
    /// [`admit`](Self::admits) the point, unless that would zero them all.
    ///
    /// MadEvent writes an event from a channel whose forced lines are all inside
    /// their windows, so the configuration an event record is drawn in must be
    /// one of those. Every configuration of a decay chain without identical
    /// particles across its decays forces the same lines and admits the same
    /// points, so this changes nothing there; with them, it keeps the pairing
    /// whose windows the point is inside.
    pub(crate) fn mask_unadmitted(&self, amp2: &mut [f64], outgoing: &[[f64; 4]]) {
        if !self.forced {
            return;
        }
        let admitted: Vec<bool> = (0..amp2.len()).map(|c| self.admits(c, outgoing)).collect();
        let kept: f64 = amp2
            .iter()
            .zip(&admitted)
            .filter(|(_, &ok)| ok)
            .map(|(w, _)| *w)
            .sum();
        if !(kept > 0.0) {
            return;
        }
        for (w, ok) in amp2.iter_mut().zip(admitted) {
            if !ok {
                *w = 0.0;
            }
        }
    }

    /// The lines of `config` a matched (`ickkw > 0`) event record lists, as
    /// indices into [`lines`](Self::lines), children first.
    ///
    /// Under matching `addmothers` (`addmothers.f:257-264`) writes a timelike
    /// propagator of the *clustered* configuration as a status-2 line when
    /// `isbw` holds for its leg set. `isbw` is not a test on that
    /// configuration: `checkbw` (`cluster.f:386-432`) fills it from the
    /// integration channel's own propagators that `cut_bw` puts on their
    /// Breit–Wigner, keyed by the legs below them. `on_shell` is that list of
    /// leg sets, bit `k` naming external leg `k + 1` with the `n_in` incoming
    /// legs first ([`MatchedRecord::on_shell`](crate::coupling::scales::MatchedRecord::on_shell)).
    pub fn clustered_on_shell(&self, config: usize, on_shell: &[u32], n_in: usize) -> Vec<usize> {
        self.lines(config)
            .iter()
            .enumerate()
            .filter(|(_, line)| {
                on_shell
                    .iter()
                    .any(|&mask| u64::from(mask) == line.slots << n_in)
            })
            .map(|(i, _)| i)
            .collect()
    }

    /// These tables with line `i` of `config` listed twice, as a diagram with a
    /// two-point vertex would have it.
    #[cfg(test)]
    pub(crate) fn with_line_twice(mut self, config: usize, i: usize) -> Self {
        let (line, piece) = (self.configs[config][i], self.pieces[config][i]);
        self.configs[config].insert(i, line);
        self.pieces[config].insert(i, piece);
        self
    }

    /// The outgoing legs' PDG codes, in the subprocess's own order.
    pub fn outgoing(&self) -> &[i32] {
        &self.outgoing
    }

    /// The lines of `config` MadEvent's `cut_bw` leaves flagged `OnBW` at these
    /// outgoing momenta, as indices into [`lines`](Self::lines), children first.
    pub fn on_shell(&self, config: usize, outgoing: &[[f64; 4]]) -> Vec<usize> {
        let lines = self.lines(config);
        let masses: Vec<f64> = lines.iter().map(|l| l.invariant_mass(outgoing)).collect();
        let mut flagged = vec![false; lines.len()];
        for (i, line) in lines.iter().enumerate() {
            let inside = (masses[i] - line.mass).abs() < self.bwcutoff * line.width
                && (line.width / line.mass < NARROW_WIDTH_RATIO || line.forced);
            if !inside {
                continue;
            }
            flagged[i] = true;
            // The flavour-daughter rule reads the last daughter carrying the line's
            // own flavour, as `cut_bw`'s loop over the two daughters leaves it.
            let mut same: Option<Daughter> = None;
            for daughter in daughters(lines, i) {
                let flavour = match daughter {
                    Daughter::Leg(k) => self.outgoing[k],
                    Daughter::Line(j) => lines[j].pdg,
                };
                if flavour == line.pdg {
                    same = Some(daughter);
                }
            }
            match same {
                None => {}
                Some(Daughter::Leg(_)) => flagged[i] = false,
                Some(Daughter::Line(j)) => {
                    if lines[j].forced {
                        flagged[i] = false;
                    } else if line.forced {
                        flagged[j] = false;
                    } else if (masses[i] - line.mass).abs() > (masses[j] - line.mass).abs() {
                        flagged[i] = false;
                    } else {
                        flagged[j] = false;
                    }
                }
            }
        }
        (0..lines.len()).filter(|&i| flagged[i]).collect()
    }
}

/// A direct daughter of a line: an outgoing leg, or another line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Daughter {
    Leg(usize),
    Line(usize),
}

/// The direct daughters of `lines[i]`: the largest lines strictly below it, and
/// the outgoing legs no such line covers.
fn daughters(lines: &[ResonanceLine], i: usize) -> Vec<Daughter> {
    let slots = lines[i].slots;
    let below: Vec<usize> = (0..lines.len())
        .filter(|&j| j != i && lines[j].slots & !slots == 0 && lines[j].slots != slots)
        .collect();
    let direct: Vec<usize> = below
        .iter()
        .copied()
        .filter(|&j| {
            !below.iter().any(|&k| {
                k != j && lines[j].slots & !lines[k].slots == 0 && lines[k].slots != lines[j].slots
            })
        })
        .collect();
    let covered = direct.iter().fold(0u64, |m, &j| m | lines[j].slots);
    let mut out: Vec<Daughter> = direct.into_iter().map(Daughter::Line).collect();
    out.extend(
        (0..64)
            .filter(|k| slots & !covered & (1u64 << k) != 0)
            .map(Daughter::Leg),
    );
    out
}

/// One diagram's timelike lines as a record reads them, each after every line
/// below it.
fn timelike_lines(
    diagram: &Diagram,
    model: &UFOModel,
    evaluated: &EvaluatedModel,
) -> Result<Vec<ResonanceLine>, LhefError> {
    let lines = timelike_props(diagram, model, evaluated)?;
    Ok(lines.into_iter().map(|(_, line)| line).collect())
}

/// [`timelike_lines`], each with the propagator it is.
fn timelike_props(
    diagram: &Diagram,
    model: &UFOModel,
    evaluated: &EvaluatedModel,
) -> Result<Vec<(PropIdx, ResonanceLine)>, LhefError> {
    let n_in = diagram.n_in;
    let mut lines = Vec::new();
    for (i, prop) in diagram.props.iter().enumerate() {
        let Some(code) = oriented_s_channel_id(prop, diagram, model) else {
            continue;
        };
        let Some(side) = diagram.final_state_side(PropIdx(i)) else {
            continue;
        };
        let slots = side
            .iter()
            .filter(|l| l.0 >= n_in)
            .fold(0u64, |m, l| m | (1u64 << (l.0 - n_in)));
        let pdg = i32::try_from(code).map_err(|_| LhefError::PdgOutOfRange {
            leg: diagram.n_ext(),
            pdg: code,
        })?;
        // The representation of the particle as oriented: the conjugate of the
        // propagator's own slot particle's when the orientation flipped it. A
        // singlet or an octet is its own conjugate.
        let particle = model.particle(prop.particle);
        let color = if matches!(particle.color, 1 | 8) || code == particle.pdg_code {
            particle.color
        } else {
            -particle.color
        };
        let mass = evaluated.mass(prop.particle);
        let width = evaluated.width(prop.particle);
        let line = ResonanceLine {
            slots,
            pdg,
            color,
            mass,
            width: if width > 0.0 {
                width.max(mass * SMALL_WIDTH_TREATMENT)
            } else {
                0.0
            },
            forced: prop.onshell == OnShell::Forced,
        };
        lines.push((PropIdx(i), line));
    }
    lines.sort_by_key(|(_, l)| l.slots.count_ones());
    Ok(lines)
}

/// A line's code and colour representation in one member's record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LineCode {
    pub pdg: i32,
    /// The SU(3) representation of the line as it flows towards the final
    /// state, in the UFO's code: a member carrying the representative's
    /// antiparticle carries the conjugate representation.
    pub color: i32,
}

impl LineCode {
    /// What a member holds for a line it does not carry: MadGraph's `sprop = 0`
    /// for a matrix element without the configuration's `s`-channel line
    /// (`export_v4.py:5530-5535`), which `addmothers.f:195-197` never writes as
    /// one.
    pub(crate) const NONE: LineCode = LineCode { pdg: 0, color: 0 };
}

/// What a member's own diagrams say about one line of the representative's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MemberCode {
    /// The member carries the line with this code.
    Code(LineCode),
    /// No diagram of the member has a line on the line's legs with its mass,
    /// width and colour, so the line's pole is not in the member's matrix
    /// element.
    Absent,
    /// The member's diagrams carry the line under several codes, and the legs
    /// below it name none of them.
    Ambiguous,
}

/// The timelike lines of every diagram of one member of a flavour group, its
/// outgoing legs in the representative's positions: what the member's own
/// event record reads its intermediate codes from.
///
/// MadGraph writes each matrix element's own `s`-channel code for a
/// configuration (`sprop(numproc, …)` in `configs.inc`, from that matrix
/// element's diagram, `export_v4.py:5527-5537`; read by `addmothers.f:196-197`),
/// so a member of a group carries the code its own diagram puts on the line,
/// whatever the representative's is.
#[derive(Clone, Debug)]
pub(crate) struct MemberLines {
    diagrams: Vec<Vec<ResonanceLine>>,
}

impl MemberLines {
    /// The lines of each of the member's `diagrams`.
    pub(crate) fn new(
        diagrams: &[Diagram],
        model: &UFOModel,
        evaluated: &EvaluatedModel,
    ) -> Result<Self, LhefError> {
        let diagrams = diagrams
            .iter()
            .map(|d| timelike_lines(d, model, evaluated))
            .collect::<Result<_, _>>()?;
        Ok(MemberLines { diagrams })
    }

    /// The lines of each diagram, for a test to build a member from.
    #[cfg(test)]
    pub(crate) fn diagram_lines(&self) -> &[Vec<ResonanceLine>] {
        &self.diagrams
    }

    /// A member whose diagrams carry exactly `diagrams`' lines.
    #[cfg(test)]
    pub(crate) fn from_diagram_lines(diagrams: Vec<Vec<ResonanceLine>>) -> Self {
        MemberLines { diagrams }
    }

    /// The member's code on each of `lines`, one configuration's lines of the
    /// representative, whose outgoing legs are `representative` where the
    /// member's are `member`.
    ///
    /// A line takes the code and colour of the member's diagrams with the
    /// configuration's lines (one on each of its leg sets, of the same mass,
    /// width and colour up to conjugation), and failing such a diagram, of any
    /// member line on its legs with its mass, width and colour. Where those name
    /// several codes, the line takes [`member_line_pdg`]'s if it is one of them.
    pub(crate) fn resolve(
        &self,
        lines: &[ResonanceLine],
        representative: &[i32],
        member: &[i32],
        model: &UFOModel,
    ) -> Vec<MemberCode> {
        let own: Vec<Vec<LineCode>> = self
            .diagrams
            .iter()
            .filter_map(|diagram| same_lines(lines, diagram))
            .collect();
        lines
            .iter()
            .enumerate()
            .map(|(i, line)| {
                let mut codes: Vec<LineCode> = if own.is_empty() {
                    self.diagrams
                        .iter()
                        .flatten()
                        .filter(|other| same_line(line, other))
                        .map(ResonanceLine::code)
                        .collect()
                } else {
                    own.iter().map(|codes| codes[i]).collect()
                };
                codes.sort_unstable_by_key(|c| (c.pdg, c.color));
                codes.dedup();
                match codes.as_slice() {
                    [] => MemberCode::Absent,
                    [code] => MemberCode::Code(*code),
                    _ => member_line_pdg(line, representative, member, model)
                        .and_then(|pdg| codes.iter().find(|c| c.pdg == pdg))
                        .map_or(MemberCode::Ambiguous, |c| MemberCode::Code(*c)),
                }
            })
            .collect()
    }
}

/// Whether `other` is a line on `line`'s legs with its mass, width and colour up
/// to conjugation.
fn same_line(line: &ResonanceLine, other: &ResonanceLine) -> bool {
    other.slots == line.slots
        && other.mass == line.mass
        && other.width == line.width
        && other.color.abs() == line.color.abs()
}

/// The codes and colours of `diagram`'s lines in the order of `lines`, where the diagram has
/// exactly those lines: one on each leg set, of the same mass, width and colour
/// up to conjugation.
fn same_lines(lines: &[ResonanceLine], diagram: &[ResonanceLine]) -> Option<Vec<LineCode>> {
    if lines.len() != diagram.len() {
        return None;
    }
    lines
        .iter()
        .map(|line| {
            diagram
                .iter()
                .find(|own| same_line(line, own))
                .map(ResonanceLine::code)
        })
        .collect()
}

/// The PDG code a line of a flavour group's representative carries in one of
/// the group's members, whose outgoing legs are `member` where the
/// representative's are `representative`, read off the legs alone.
///
/// A group joins subprocesses that share a matrix element, and those need not
/// differ only by conjugation: a QCD matrix element is blind to quark flavour, so
/// `g u > t t~ u` and `g d > t t~ d` share one. A line whose flavour is carried
/// by an outgoing leg below it (the `s`-channel `u` above, continuing into the
/// outgoing `u`) is that leg's flavour in the member too, so it takes the
/// member's flavour on those legs ([`carried_flavour`]). Any other line, and one
/// whose legs below name different flavours of it, is the representative's line
/// or its conjugate: the same flavour where the legs below it carry the same
/// charge, the antiparticle where they carry the opposite one.
/// `None` where neither holds, or where a neutral line that is not its own
/// antiparticle leaves the charge unable to tell them apart.
pub(crate) fn member_line_pdg(
    line: &ResonanceLine,
    representative: &[i32],
    member: &[i32],
    model: &UFOModel,
) -> Option<i32> {
    if let Some(pdg) = carried_flavour(line, representative, member, model) {
        return Some(pdg);
    }
    let below = |legs: &[i32]| -> Vec<i32> {
        let mut v: Vec<i32> = (0..legs.len())
            .filter(|k| line.slots & (1u64 << k) != 0)
            .map(|k| legs[k])
            .collect();
        v.sort_unstable();
        v
    };
    let rep = below(representative);
    let mem = below(member);
    if rep == mem {
        return Some(line.pdg);
    }
    let conjugate = conjugate_pdg(line.pdg, model)?;
    let mut negated: Vec<i32> = rep
        .iter()
        .map(|&p| conjugate_pdg(p, model).unwrap_or(p))
        .collect();
    negated.sort_unstable();
    if negated == mem {
        return Some(conjugate);
    }
    let charge = |legs: &[i32]| -> Option<f64> { legs.iter().map(|&p| pdg_charge(p, model)).sum() };
    let (qr, qm) = (charge(&rep)?, charge(&mem)?);
    if (qr - qm).abs() < 1e-9 && (conjugate == line.pdg || qr.abs() > 1e-9) {
        Some(line.pdg)
    } else if (qr + qm).abs() < 1e-9 && qr.abs() > 1e-9 {
        Some(conjugate)
    } else {
        None
    }
}

/// The member's flavour of a line whose own flavour, or its antiparticle's, is
/// carried by outgoing legs below it in the representative: each such leg names
/// the member's line as its own code in the member (conjugated where the leg is
/// the line's antiparticle). `None` where no leg below carries the line's flavour,
/// or where two such legs name different flavours of it, which leaves the line to
/// the charge rule of [`member_line_pdg`].
fn carried_flavour(
    line: &ResonanceLine,
    representative: &[i32],
    member: &[i32],
    model: &UFOModel,
) -> Option<i32> {
    let conjugate = conjugate_pdg(line.pdg, model)?;
    let mut named: Option<i32> = None;
    for k in (0..representative.len()).filter(|k| line.slots & (1u64 << k) != 0) {
        let candidate = if representative[k] == line.pdg {
            member[k]
        } else if representative[k] == conjugate {
            conjugate_pdg(member[k], model)?
        } else {
            continue;
        };
        match named {
            None => named = Some(candidate),
            Some(pdg) if pdg == candidate => {}
            Some(_) => return None,
        }
    }
    named
}

/// The antiparticle's PDG code, or the code itself for a self-conjugate one.
fn conjugate_pdg(pdg: i32, model: &UFOModel) -> Option<i32> {
    let particle = model
        .particles
        .values()
        .find(|p| p.pdg_code == i64::from(pdg.abs()))?;
    Some(if particle.is_self_conjugate {
        pdg
    } else {
        -pdg
    })
}

/// A PDG code's electric charge.
fn pdg_charge(pdg: i32, model: &UFOModel) -> Option<f64> {
    let particle = model
        .particles
        .values()
        .find(|p| p.pdg_code == i64::from(pdg.abs()))?;
    Some(if pdg < 0 {
        -particle.charge
    } else {
        particle.charge
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::diagrams::{generate_from_proc_card, parse_proc_card, DiagramSet};
    use crate::hadronic::compile_class;
    use crate::ufo::sm::{sm_model, SMRestrict};

    /// `p` boosted from its parent's rest frame into the frame where the parent
    /// carries `parent`.
    fn boost(p: [f64; 4], parent: [f64; 4]) -> [f64; 4] {
        let m =
            (parent[0].powi(2) - parent[1].powi(2) - parent[2].powi(2) - parent[3].powi(2)).sqrt();
        let b = [
            parent[1] / parent[0],
            parent[2] / parent[0],
            parent[3] / parent[0],
        ];
        let b2 = b[0] * b[0] + b[1] * b[1] + b[2] * b[2];
        let gamma = parent[0] / m;
        let bp = b[0] * p[1] + b[1] * p[2] + b[2] * p[3];
        let k = if b2 > 0.0 {
            (gamma - 1.0) * bp / b2
        } else {
            0.0
        };
        [
            gamma * (p[0] + bp),
            p[1] + (k + gamma * p[0]) * b[0],
            p[2] + (k + gamma * p[0]) * b[1],
            p[3] + (k + gamma * p[0]) * b[2],
        ]
    }

    /// The two daughters of `parent`, of masses `m1` and `m2`, back to back
    /// along `axis` in its rest frame.
    fn decay(parent: [f64; 4], m1: f64, m2: f64, axis: [f64; 3]) -> ([f64; 4], [f64; 4]) {
        let m =
            (parent[0].powi(2) - parent[1].powi(2) - parent[2].powi(2) - parent[3].powi(2)).sqrt();
        let q = ((m * m - (m1 + m2).powi(2)) * (m * m - (m1 - m2).powi(2))).sqrt() / (2.0 * m);
        let n = (axis[0].powi(2) + axis[1].powi(2) + axis[2].powi(2)).sqrt();
        let d = [axis[0] / n, axis[1] / n, axis[2] / n];
        let a = [(m1 * m1 + q * q).sqrt(), q * d[0], q * d[1], q * d[2]];
        let b = [(m2 * m2 + q * q).sqrt(), -q * d[0], -q * d[1], -q * d[2]];
        (boost(a, parent), boost(b, parent))
    }

    fn subprocess(card: &str) -> (DiagramSet, SubprocessResonances) {
        let model = sm_model(SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model(model.clone());
        let parsed = parse_proc_card(card, &Default::default()).expect("card");
        let set = generate_from_proc_card(&parsed, &model)
            .expect("diagrams")
            .into_iter()
            .find(|s| !s.diagrams.is_empty())
            .expect("a subprocess");
        let eval = compile_class(&set, &model, &evaluated).expect("compiles");
        let table = SubprocessResonances::new(&eval, &set.diagrams, &model, &evaluated, 15.0)
            .expect("lines");
        (set, table)
    }

    /// `e+ e- > b e+ ve b~ mu- vm~` through two tops at 500 GeV, the `W+` at
    /// `mw_plus` and the `W-` at the pole.
    pub(crate) fn top_pair(mw_plus: f64) -> Vec<[f64; 4]> {
        let (mt, mw, mb) = (173.4, 80.419002445756, 4.7);
        let (t, tb) = decay([500.0, 0.0, 0.0, 0.0], mt, mt, [0.3, 0.4, 0.8]);
        let (b, wp) = decay(t, mb, mw_plus, [0.1, -0.7, 0.2]);
        let (ep, ve) = decay(wp, 0.0, 0.0, [-0.5, 0.2, 0.6]);
        let (bb, wm) = decay(tb, mb, mw, [0.9, 0.1, -0.3]);
        let (mu, vm) = decay(wm, 0.0, 0.0, [0.2, 0.9, 0.1]);
        vec![b, ep, ve, bb, mu, vm]
    }

    /// The forced tops are flagged inside their windows and a free `W` only
    /// inside its own: the window rule MadEvent's `cut_bw` applies, which is what
    /// makes a free line's record come and go from event to event.
    #[test]
    fn a_free_line_is_flagged_only_inside_its_own_window() {
        let (_, table) =
            subprocess("import model sm\ngenerate e+ e- > t t~, t > b e+ ve, t~ > b~ mu- vm~\n");
        assert!(table.has_forced());
        let flagged = |momenta: &[[f64; 4]]| -> Vec<Vec<i32>> {
            (0..table.configs.len())
                .map(|c| {
                    let mut pdg: Vec<i32> = table
                        .on_shell(c, momenta)
                        .into_iter()
                        .map(|i| table.lines(c)[i].pdg)
                        .collect();
                    pdg.sort_unstable();
                    pdg
                })
                .collect()
        };
        let inside = top_pair(80.0);
        assert!((0..table.configs.len()).all(|c| table.admits(c, &inside)));
        for lines in flagged(&inside) {
            assert_eq!(lines, [-24, -6, 6, 24]);
        }
        // 45 GeV is outside the W's 15-width window, [49.7, 111.1] GeV.
        for lines in flagged(&top_pair(45.0)) {
            assert_eq!(lines, [-24, -6, 6]);
        }
        // The top lines carry the W below them and the b beside it.
        let top = table
            .lines(0)
            .iter()
            .find(|l| l.pdg == 6)
            .expect("a top line");
        assert_eq!(top.slots, 0b000111);
        assert_eq!(top.color, 3);
        let antitop = table
            .lines(0)
            .iter()
            .find(|l| l.pdg == -6)
            .expect("an antitop line");
        assert_eq!(
            antitop.color, -3,
            "the conjugate of the propagator's own slot particle"
        );
    }

    /// With identical particles across the decays, the configurations force
    /// different pairings; the ones whose windows the point is outside are
    /// withdrawn from the event's configuration draw.
    #[test]
    fn a_pairing_outside_its_windows_is_not_drawn() {
        let (set, table) = subprocess("import model sm\ngenerate e+ e- > z z, z > e+ e-\n");
        let mz = 91.188;
        let (z1, z2) = decay([500.0, 0.0, 0.0, 0.0], mz, mz, [0.2, 0.5, 0.7]);
        let (a1, a2) = decay(z1, 0.0, 0.0, [0.3, -0.2, 0.9]);
        let (b1, b2) = decay(z2, 0.0, 0.0, [-0.6, 0.4, 0.1]);
        // The legs in the subprocess's own order: e+ e- e+ e-, the first pair
        // from the first Z.
        let names = &set.particles_out;
        assert_eq!(names.iter().filter(|n| *n == "e+").count(), 2);
        let momenta = [a1, a2, b1, b2];
        let admitted: Vec<bool> = (0..table.configs.len())
            .map(|c| table.admits(c, &momenta))
            .collect();
        assert!(admitted.iter().any(|&a| a) && admitted.iter().any(|&a| !a));
        let mut amp2 = vec![1.0; table.configs.len()];
        table.mask_unadmitted(&mut amp2, &momenta);
        for (w, ok) in amp2.iter().zip(&admitted) {
            assert_eq!(*w, if *ok { 1.0 } else { 0.0 });
        }
        // Where no configuration admits the point the draw is left whole.
        let far = [a1, b1, a2, b2];
        if (0..table.configs.len()).all(|c| !table.admits(c, &far)) {
            let mut amp2 = vec![1.0; table.configs.len()];
            table.mask_unadmitted(&mut amp2, &far);
            assert!(amp2.iter().all(|&w| w == 1.0));
        }
    }

    fn line(slots: u64, pdg: i32, width: f64, forced: bool) -> ResonanceLine {
        ResonanceLine {
            slots,
            pdg,
            color: 1,
            mass: 91.188,
            width,
            forced,
        }
    }

    /// `cut_bw`'s flavour-daughter rule, on two nested `Z` lines both inside
    /// their windows: the one further from the pole loses unless a decay chain
    /// forces one of them, which then wins; a line decaying into an external leg
    /// of its own flavour is never flagged; and a broad line is flagged only
    /// when forced.
    #[test]
    fn the_flavour_daughter_rule_is_madevents() {
        // Legs: e+ e- (the inner Z at 91.0 GeV, 0.19 from the pole), then a
        // photon, which puts the outer Z at 91.99 GeV, 0.81 from it.
        let outgoing = [
            [45.5, 0.0, 0.0, 45.5],
            [45.5, 0.0, 0.0, -45.5],
            [1.0, 1.0, 0.0, 0.0],
        ];
        let table = |inner_forced: bool, outer_forced: bool| SubprocessResonances {
            configs: vec![vec![
                line(0b011, 23, 2.44, inner_forced),
                line(0b111, 23, 2.44, outer_forced),
            ]],
            pieces: Vec::new(),
            outgoing: vec![-11, 11, 22],
            bwcutoff: 15.0,
            forced: inner_forced || outer_forced,
        };
        let flagged = |t: &SubprocessResonances| t.on_shell(0, &outgoing);
        // Neither forced: the outer one, further from the pole, loses.
        assert_eq!(flagged(&table(false, false)), [0]);
        assert_eq!(flagged(&table(false, true)), [1]);
        assert_eq!(flagged(&table(true, false)), [0]);
        let own_leg = SubprocessResonances {
            configs: vec![vec![line(0b011, 22, 2.44, false)]],
            pieces: Vec::new(),
            outgoing: vec![22, 11, 22],
            bwcutoff: 15.0,
            forced: false,
        };
        assert!(own_leg.on_shell(0, &outgoing).is_empty());
        let broad = |forced| SubprocessResonances {
            configs: vec![vec![line(0b011, 23, 12.0, forced)]],
            pieces: Vec::new(),
            outgoing: vec![-11, 11, 22],
            bwcutoff: 15.0,
            forced,
        };
        assert!(broad(false).on_shell(0, &outgoing).is_empty());
        assert_eq!(broad(true).on_shell(0, &outgoing), [0]);
    }

    /// Under matching a line is listed exactly when its leg set, shifted past
    /// the incoming legs, is one the clustering found on its Breit–Wigner —
    /// whatever its own window says: the flag comes from the integration
    /// channel, not from the configuration the line belongs to.
    #[test]
    fn a_matched_record_lists_the_lines_whose_legs_the_clustering_flagged() {
        let table = SubprocessResonances {
            configs: vec![vec![
                line(0b011, 23, 2.44, false),
                line(0b111, 23, 2.44, false),
            ]],
            pieces: Vec::new(),
            outgoing: vec![-11, 11, 22],
            bwcutoff: 15.0,
            forced: false,
        };
        // Legs 3 and 4 (bits 2 and 3 with two incoming legs first).
        assert_eq!(table.clustered_on_shell(0, &[0b01100], 2), [0]);
        assert_eq!(table.clustered_on_shell(0, &[0b11100, 0b01100], 2), [0, 1]);
        // Unshifted, the same mask names other legs and matches nothing.
        assert!(table.clustered_on_shell(0, &[0b011], 2).is_empty());
        assert!(table.clustered_on_shell(0, &[], 2).is_empty());
    }

    /// A line whose flavour an outgoing leg below it carries takes that leg's
    /// flavour in the member: a QCD group joins `g u > t t~ u` with `g d > t t~ d`
    /// and `g d~ > t t~ d~`, whose charges below the `s`-channel quark neither
    /// match nor oppose the representative's, and `g c > t t~ c`, whose charge
    /// matches but whose quark is not the representative's.
    #[test]
    fn a_line_carried_by_a_leg_takes_the_members_flavour_of_it() {
        let model = sm_model(SMRestrict::Default);
        let up = ResonanceLine {
            slots: 0b111,
            pdg: 2,
            color: 3,
            mass: 0.0,
            width: 0.0,
            forced: false,
        };
        let rep = [6, -6, 2];
        assert_eq!(member_line_pdg(&up, &rep, &rep, &model), Some(2));
        assert_eq!(member_line_pdg(&up, &rep, &[6, -6, 1], &model), Some(1));
        assert_eq!(member_line_pdg(&up, &rep, &[6, -6, -1], &model), Some(-1));
        assert_eq!(member_line_pdg(&up, &rep, &[6, -6, 4], &model), Some(4));
        let anti_up = ResonanceLine { pdg: -2, ..up };
        assert_eq!(
            member_line_pdg(&anti_up, &[6, -6, -2], &[6, -6, -3], &model),
            Some(-3)
        );
        // A leg that is the line's antiparticle names the member's line by its
        // conjugate.
        assert_eq!(
            member_line_pdg(&up, &[6, -6, -2], &[6, -6, -1], &model),
            Some(1)
        );
        // Legs that name different flavours of the line (`u > u u u~` against
        // `u > u c c~`, and against `u > c u u~`) leave it to the charge rule,
        // whichever of them comes first.
        for member in [[2, 4, -4], [4, 2, -2]] {
            assert_eq!(
                member_line_pdg(&up, &[2, 2, -2], &member, &model),
                Some(2),
                "{member:?}"
            );
        }
    }

    /// A member takes the code its own diagram puts on a line, where the legs
    /// alone would name the representative's. Two degenerate colour triplets
    /// with a width (the shape of MSSM's `ul` and `cl` in
    /// `e+ e- > ul ul~, ul > d x1+` against the same process for `cl`; the SM's
    /// `u` and `c` codes stand in for them, with a squark's mass and width) have
    /// the same mass, width and colour, and their legs below carry the same
    /// charge, so the charge rule keeps the representative's code for the other
    /// member. MadGraph keeps the two in separate matrix elements for exactly
    /// this reason (`helas_objects.py:206-215`) and writes each its own code.
    #[test]
    fn a_member_line_takes_its_own_diagrams_code() {
        let model = sm_model(SMRestrict::Default);
        let squark = |pdg: i32, slots: u64| ResonanceLine {
            slots,
            pdg,
            color: 3 * pdg.signum(),
            mass: 561.119,
            width: 5.477195,
            forced: true,
        };
        let photon = ResonanceLine {
            slots: 0b1111,
            pdg: 22,
            color: 1,
            mass: 0.0,
            width: 0.0,
            forced: false,
        };
        let z = ResonanceLine {
            pdg: 23,
            mass: 91.188,
            width: 2.441404,
            ..photon
        };
        // Outgoing `d W+ d~ W-` against `s W+ s~ W-`.
        let (rep, member) = ([1, 24, -1, -24], [3, 24, -3, -24]);
        let lines = [squark(2, 0b0011), squark(-2, 0b1100), photon];
        assert_eq!(member_line_pdg(&lines[0], &rep, &member, &model), Some(2));
        let own = MemberLines {
            diagrams: vec![
                vec![squark(4, 0b0011), squark(-4, 0b1100), photon],
                vec![squark(4, 0b0011), squark(-4, 0b1100), z],
            ],
        };
        use MemberCode::{Absent, Ambiguous};
        let code = |pdg: i32| {
            MemberCode::Code(LineCode {
                pdg,
                color: if pdg == 22 { 1 } else { 3 * pdg.signum() },
            })
        };
        assert_eq!(
            own.resolve(&lines, &rep, &member, &model),
            [code(4), code(-4), code(22)]
        );
        // A member without a diagram of the configuration's lines reads each line
        // off any of its lines on the same legs, and has none where no line of
        // its carries those legs with that mass: here no `photon` on all four.
        let unmatched = MemberLines {
            diagrams: vec![vec![squark(4, 0b0011), z]],
        };
        assert_eq!(
            unmatched.resolve(&lines, &rep, &member, &model),
            [code(4), Absent, Absent]
        );
        // Where the member's matching diagrams disagree on a line, only a code
        // one of them carries is taken, and the legs' code here is none of them;
        // the legs' code settles it where it is one of them.
        let split = MemberLines {
            diagrams: vec![
                vec![squark(4, 0b0011), squark(-4, 0b1100), photon],
                vec![squark(6, 0b0011), squark(-4, 0b1100), photon],
            ],
        };
        assert_eq!(
            split.resolve(&lines, &rep, &member, &model),
            [Ambiguous, code(-4), code(22)]
        );
        assert_eq!(
            split.resolve(&lines, &rep, &rep, &model),
            [Ambiguous, code(-4), code(22)]
        );
        let with_rep = MemberLines {
            diagrams: vec![
                vec![squark(2, 0b0011), squark(-4, 0b1100), photon],
                vec![squark(6, 0b0011), squark(-4, 0b1100), photon],
            ],
        };
        assert_eq!(
            with_rep.resolve(&lines, &rep, &rep, &model),
            [code(2), code(-4), code(22)]
        );
    }

    /// A member of a flavour group names the representative's line, or its
    /// antiparticle where its legs below the line carry the opposite charge.
    #[test]
    fn a_member_line_keeps_or_conjugates_the_representatives_flavour() {
        let model = sm_model(SMRestrict::Default);
        let top = ResonanceLine {
            slots: 0b0111,
            pdg: 6,
            color: 3,
            mass: 173.0,
            width: 1.49,
            forced: true,
        };
        let rep = [5, -11, 12, 22];
        assert_eq!(member_line_pdg(&top, &rep, &rep, &model), Some(6));
        assert_eq!(
            member_line_pdg(&top, &rep, &[-5, 11, -12, 22], &model),
            Some(-6)
        );
        let w = ResonanceLine {
            slots: 0b0011,
            pdg: 24,
            color: 1,
            mass: 80.4,
            width: 2.05,
            forced: true,
        };
        assert_eq!(
            member_line_pdg(&w, &[2, -1, 21], &[4, -3, 21], &model),
            Some(24)
        );
        assert_eq!(
            member_line_pdg(&w, &[2, -1, 21], &[1, -2, 21], &model),
            Some(-24)
        );
        // Legs whose charge neither matches nor opposes the line's name no
        // flavour of it.
        assert_eq!(
            member_line_pdg(&w, &[2, -1, 21], &[2, -2, 21], &model),
            None
        );
    }
}

//! The colour lines an event record gives its intermediate resonances.
//!
//! The rules are MadEvent's (`addmothers.f`: `elim_indices`, `fix_s_color_indices`
//! and `fix_tchannel_color`), stated on the diagram rather than on the order in
//! which its propagators are written:
//!
//! * A resonance carries the lines the outgoing legs below it leave open once
//!   every line that runs between two of them is contracted: nothing for a
//!   singlet, one colour for a triplet, one of each for an octet, two colours for
//!   a sextet.
//! * A sextet's two lines fill the two `ICOLUP` slots, the second one negated:
//!   `(a, −b)`, and `(−b, a)` for an antisextet. The daughter whose lowest leg
//!   comes last gives the first line, which is the order MadGraph writes the
//!   daughters of a propagator in.
//! * An `ε_ijk` vertex ties three lines together at a point, so a triplet decaying
//!   through one has no line of its daughters' to carry. It gets a label no leg has.
//! * That new line can only end at another `ε` vertex. Everywhere else along the
//!   diagram colour is conserved line by line, so the part of the diagram a line
//!   can reach without crossing an `ε` vertex (its [`ColorPiece`]) is the part
//!   where it can go on as another line. Within the step of the event the record
//!   shows it in (the decay of the innermost listed resonance above it, or the
//!   hard process), it goes on as the new line of the opposite kind of a second
//!   resonance of the piece, or else as the line an external leg of the piece
//!   leaves open. A line that already joins two legs of the step is not open.
//!
//! A pair of diquarks in one piece (`g g > d3 d3~`) is where this departs from
//! MadEvent, which gives the two the lines of the gluons beside them, open or
//! closed. Such a label has an end too many, and Pythia 8.3 rejects or crashes on
//! about half to three quarters of those events; it reads the pair's own line.
//!
//! A new line whose diquark comes out of an `ε` vertex together with a quark that
//! ends one of the diquark's own daughters' lines is not written at all
//! ([`Unwritten::ShowerRejects`]): the event's legs run that line straight from the
//! quark to the daughter, past both junctions the record would draw, and Pythia 8.3
//! hangs on the event or rejects it. MadEvent writes it.
//!
//! `ε` vertices are found by counting: of the couplings of SU(3) particles only
//! they join a different number of colour and anticolour indices, a triplet
//! counting one, a sextet two and an octet one of each.

use crate::diagrams::diagram::{Diagram, PropIdx, Ray};
use crate::ufo::UFOModel;

use super::record::NO_COLOR_LINE;

/// The part of a diagram that colour lines can cross without meeting an `ε`
/// vertex, as seen from one line in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ColorPiece {
    /// Equal for two lines of one piece.
    id: usize,
    /// The external legs in the piece, bit `k` naming external leg `k`, incoming
    /// legs first.
    legs: u64,
}

/// One line of a configuration, as the colour rules read it.
#[derive(Clone, Copy, Debug)]
pub(super) struct ColorLine {
    /// The outgoing legs below it, bit `k` naming the `k`-th outgoing leg.
    pub slots: u64,
    /// Its SU(3) representation in the UFO's code, as it flows towards the final
    /// state.
    pub rep: i32,
    pub piece: ColorPiece,
    /// Whether the event lists it.
    pub listed: bool,
}

/// Why a line has no colours to be written with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Unwritten {
    /// The lines its daughters leave open do not make its representation.
    DoesNotFit,
    /// It is a diquark between two `ε` vertices beside a quark that shares a line
    /// with one of its daughters.
    ShowerRejects,
}

/// The `(colour, anticolour)` lines a representation carries.
fn line_count(rep: i32) -> Option<(usize, usize)> {
    Some(match rep {
        1 => (0, 0),
        3 => (1, 0),
        -3 => (0, 1),
        6 => (2, 0),
        -6 => (0, 2),
        8 => (1, 1),
        _ => return None,
    })
}

/// The colour indices of a representation less its anticolour ones.
fn excess(rep: i32) -> i64 {
    line_count(rep).map_or(0, |(c, a)| c as i64 - a as i64)
}

/// The colour pieces of `props`, in their order.
pub(super) fn color_pieces(
    diagram: &Diagram,
    model: &UFOModel,
    props: &[PropIdx],
) -> Vec<ColorPiece> {
    // One node per external leg, then one per propagator.
    let n_ext = diagram.n_ext();
    let node = |ray: &Ray| match ray {
        Ray::Leg(leg) => leg.0,
        Ray::Prop { prop, .. } => n_ext + prop.0,
    };
    let mut piece: Vec<usize> = (0..n_ext + diagram.props.len()).collect();
    for vertex in &diagram.vertices {
        let reps: Vec<i32> = model
            .vertex_def(vertex.interaction)
            .particles
            .iter()
            .map(|&id| model.particle(id).color)
            .collect();
        if reps.iter().map(|&rep| excess(rep)).sum::<i64>() != 0 {
            continue;
        }
        let colored: Vec<usize> = vertex
            .rays
            .iter()
            .zip(&reps)
            .filter(|(_, &rep)| rep != 1)
            .map(|(ray, _)| piece[node(ray)])
            .collect();
        if let Some(&first) = colored.first() {
            for p in &mut piece {
                if colored.contains(p) {
                    *p = first;
                }
            }
        }
    }
    props
        .iter()
        .map(|prop| {
            let id = piece[n_ext + prop.0];
            ColorPiece {
                id,
                legs: (0..n_ext)
                    .filter(|&leg| piece[leg] == id)
                    .fold(0, |mask, leg| mask | (1 << leg)),
            }
        })
        .collect()
}

/// Colour and anticolour line labels, in the order they were met.
#[derive(Clone, Debug, Default)]
struct Ends {
    color: Vec<i32>,
    anti: Vec<i32>,
}

impl Ends {
    /// Add one particle's `ICOLUP` pair, a negative entry being a line of the
    /// other kind (a sextet's second one).
    fn add(&mut self, [color, anti]: [i32; 2]) {
        for (label, is_color) in [(color, true), (anti, false)] {
            if label == NO_COLOR_LINE {
                continue;
            }
            if (label > NO_COLOR_LINE) == is_color {
                self.color.push(label.abs());
            } else {
                self.anti.push(label.abs());
            }
        }
    }

    /// Drop every line present as colour and as anticolour.
    fn contract(mut self) -> Self {
        let Ends { color, anti } = self.clone();
        self.color.retain(|label| !anti.contains(label));
        self.anti.retain(|label| !color.contains(label));
        self
    }

    /// The `ICOLUP` pair of a particle of representation `rep` carrying exactly
    /// these lines, `None` where it cannot.
    fn pair(&self, rep: i32) -> Option<[i32; 2]> {
        let fits = (self.color.len(), self.anti.len()) == line_count(rep)?;
        fits.then(|| match rep {
            6 => [self.color[0], -self.color[1]],
            -6 => [-self.anti[1], self.anti[0]],
            _ => [
                self.color.first().copied().unwrap_or(NO_COLOR_LINE),
                self.anti.first().copied().unwrap_or(NO_COLOR_LINE),
            ],
        })
    }
}

/// The lines of one configuration with the external legs' colours of one event.
struct Resolver<'a> {
    lines: &'a [ColorLine],
    /// The external legs' `ICOLUP` pairs, incoming legs first.
    legs: &'a [[i32; 2]],
    n_in: usize,
    /// Per line, what it carries; `None` before it is resolved and where its
    /// daughters' lines cannot make its representation.
    colors: Vec<Option<[i32; 2]>>,
    /// The labels given to lines ending at an `ε` vertex, each with the line it
    /// was made for and whether that line carries it as colour.
    made: Vec<(i32, usize, bool)>,
    next_label: i32,
}

/// A direct daughter of a line.
#[derive(Clone, Copy)]
enum Daughter {
    Leg(usize),
    Line(usize),
}

/// The `ICOLUP` pair of every line, or why it has none. `lines` are all the timelike
/// lines of the configuration, each after every line below it.
pub(super) fn line_colors(
    lines: &[ColorLine],
    legs: &[[i32; 2]],
    n_in: usize,
) -> Vec<Result<[i32; 2], Unwritten>> {
    let highest = legs.iter().flatten().map(|label| label.abs()).max();
    let mut resolver = Resolver {
        lines,
        legs,
        n_in,
        colors: vec![None; lines.len()],
        made: Vec::new(),
        next_label: highest.unwrap_or(NO_COLOR_LINE) + 1,
    };
    for i in 0..lines.len() {
        resolver.colors[i] = resolver.resolve(i);
    }
    resolver.join_made_lines();
    let rejected: Vec<usize> = resolver
        .made
        .iter()
        .map(|&(_, i, _)| i)
        .filter(|&i| resolver.shares_a_line_with_a_quark_beside(i))
        .collect();
    let mut out: Vec<Result<[i32; 2], Unwritten>> = resolver
        .colors
        .iter()
        .map(|color| color.ok_or(Unwritten::DoesNotFit))
        .collect();
    for i in rejected {
        out[i] = Err(Unwritten::ShowerRejects);
    }
    out
}

impl Resolver<'_> {
    /// The direct daughters of line `i`, the one holding the lowest leg last.
    fn daughters(&self, i: usize) -> Vec<Daughter> {
        let mut uncovered = self.lines[i].slots;
        let mut out = Vec::new();
        // Lines run children first, so walking down meets the widest first.
        for (j, line) in self.lines[..i].iter().enumerate().rev() {
            if line.slots & !uncovered == 0 && line.slots != 0 {
                out.push((line.slots.trailing_zeros(), Daughter::Line(j)));
                uncovered &= !line.slots;
            }
        }
        while uncovered != 0 {
            let leg = uncovered.trailing_zeros();
            out.push((leg, Daughter::Leg(self.n_in + leg as usize)));
            uncovered &= uncovered - 1;
        }
        out.sort_by_key(|&(lowest, _)| std::cmp::Reverse(lowest));
        out.into_iter().map(|(_, daughter)| daughter).collect()
    }

    /// What the outgoing legs below line `i` carry, daughter by daughter.
    fn add_legs_below(&self, i: usize, ends: &mut Ends) {
        for daughter in self.daughters(i) {
            match daughter {
                Daughter::Leg(leg) => ends.add(self.legs[leg]),
                Daughter::Line(j) => self.add_legs_below(j, ends),
            }
        }
    }

    fn resolve(&mut self, i: usize) -> Option<[i32; 2]> {
        let rep = self.lines[i].rep;
        let (want_color, want_anti) = line_count(rep)?;
        let mut below = Ends::default();
        self.add_legs_below(i, &mut below);
        if let Some(pair) = below.contract().pair(rep) {
            return Some(pair);
        }

        let mut daughters = Ends::default();
        for daughter in self.daughters(i) {
            let pair = match daughter {
                Daughter::Leg(leg) => self.legs[leg],
                Daughter::Line(j) => self.colors[j]?,
            };
            daughters.add(pair);
        }
        let unbalanced = (daughters.color.len() as i64 - daughters.anti.len() as i64) - excess(rep);
        let daughters = daughters.contract();
        if unbalanced != 0 {
            return self.at_epsilon_vertex(i, unbalanced);
        }
        if let Some(pair) = daughters.pair(rep) {
            return Some(pair);
        }

        // The vertex conserves colour, yet lines are left over in pairs: one of
        // each pair was made at an `ε` vertex below and goes on as the other.
        let pairs = daughters.color.len().checked_sub(want_color)?;
        let keep = |labels: Vec<i32>, want: usize| -> Vec<i32> {
            let (made, real): (Vec<i32>, Vec<i32>) =
                labels.into_iter().partition(|&l| self.is_made(l));
            real.into_iter().chain(made).take(want).collect()
        };
        let made = daughters.color.iter().chain(&daughters.anti);
        if made.filter(|&&l| self.is_made(l)).count() < pairs {
            return None;
        }
        Ends {
            color: keep(daughters.color, want_color),
            anti: keep(daughters.anti, want_anti),
        }
        .pair(rep)
    }

    fn is_made(&self, label: i32) -> bool {
        self.made.iter().any(|&(made, ..)| made == label)
    }

    /// Line `i`'s colour where its decay vertex ties lines together: new lines,
    /// and nothing for a singlet, whose daughters' lines all end there.
    fn at_epsilon_vertex(&mut self, i: usize, unbalanced: i64) -> Option<[i32; 2]> {
        if unbalanced % 3 != 0 {
            return None;
        }
        let mut ends = Ends::default();
        let (color, anti) = match self.lines[i].rep {
            8 => return None,
            rep => line_count(rep)?,
        };
        for is_color in std::iter::repeat_n(true, color).chain(std::iter::repeat_n(false, anti)) {
            let label = self.next_label;
            self.next_label += 1;
            self.made.push((label, i, is_color));
            if is_color {
                ends.color.push(label);
            } else {
                ends.anti.push(label);
            }
        }
        ends.pair(self.lines[i].rep)
    }

    /// The innermost listed line above line `i`.
    fn listed_above(&self, i: usize) -> Option<usize> {
        let slots = self.lines[i].slots;
        (i + 1..self.lines.len()).find(|&up| {
            let line = &self.lines[up];
            line.listed && line.slots != slots && slots & !line.slots == 0
        })
    }

    /// The lines the legs of line `i`'s step leave open in `i`'s piece, read with
    /// every particle outgoing: an incoming colour is an open anticolour. The legs
    /// of a decay at an `ε` vertex are not the step's, as that decay is its own.
    fn open_in_step(&self, i: usize) -> Ends {
        let slots = self.lines[i].slots;
        let up = self.listed_above(i);
        let mut step = up.map_or(u64::MAX, |up| self.lines[up].slots);
        for &(_, made, _) in &self.made {
            if made == i || slots & !self.lines[made].slots != 0 {
                step &= !self.lines[made].slots;
            }
        }
        let (mut all, mut piece) = (Ends::default(), Ends::default());
        for (leg, &[color, anti]) in self.legs.iter().enumerate() {
            let (inside, pair) = match leg.checked_sub(self.n_in) {
                None => (up.is_none(), [anti, color]),
                Some(slot) => (step & (1 << slot) != 0, [color, anti]),
            };
            if inside {
                all.add(pair);
                if self.lines[i].piece.legs & (1 << leg) != 0 {
                    piece.add(pair);
                }
            }
        }
        let all = all.contract();
        piece.color.retain(|label| all.color.contains(label));
        piece.anti.retain(|label| all.anti.contains(label));
        piece
    }

    /// Whether a leg that comes out beside line `i`, in the step of the event that
    /// makes it, is a quark or antiquark at the other end of a line of one of `i`'s
    /// legs. A leg in the decay of another listed diquark is not beside it, and a
    /// gluon carries the line on.
    fn shares_a_line_with_a_quark_beside(&self, i: usize) -> bool {
        let slots = self.lines[i].slots;
        let mut beside = self
            .listed_above(i)
            .map_or(u64::MAX, |up| self.lines[up].slots);
        beside &= !slots;
        for &(_, made, _) in &self.made {
            if self.lines[made].listed && slots & !self.lines[made].slots != 0 {
                beside &= !self.lines[made].slots;
            }
        }
        let outgoing = || self.legs[self.n_in..].iter().enumerate();
        let quark = |[color, anti]: [i32; 2]| (color == NO_COLOR_LINE) != (anti == NO_COLOR_LINE);
        outgoing()
            .filter(|&(slot, &leg)| beside & (1 << slot) != 0 && quark(leg))
            .any(|(_, &[color, anti])| {
                outgoing()
                    .filter(|&(slot, _)| slots & (1 << slot) != 0)
                    .any(|(_, &[c, a])| {
                        (c != NO_COLOR_LINE && c == anti) || (a != NO_COLOR_LINE && a == color)
                    })
            })
    }

    /// Give each made line the label of the line it goes on as: the opposite made
    /// line of its piece and step, or else a line the legs there leave open.
    fn join_made_lines(&mut self) {
        let mut single: Vec<(i32, usize, bool)> = Vec::new();
        for (label, i, is_color) in self.made.clone() {
            let partner = single.iter().position(|&(_, j, other)| {
                other != is_color
                    && self.lines[j].piece.id == self.lines[i].piece.id
                    && self.listed_above(j) == self.listed_above(i)
            });
            match partner {
                Some(at) => self.relabel(label, single.remove(at).0),
                None => single.push((label, i, is_color)),
            }
        }
        // Each line ends once: the labels already taken, by kind.
        let mut taken: Vec<(i32, bool)> = Vec::new();
        for (label, i, is_color) in single {
            let Ends { color, anti } = self.open_in_step(i);
            let open = if is_color { anti } else { color }
                .into_iter()
                .find(|&open| !taken.contains(&(open, is_color)));
            if let Some(open) = open {
                taken.push((open, is_color));
                self.relabel(label, open);
            }
        }
    }

    fn relabel(&mut self, from: i32, to: i32) {
        for label in self.colors.iter_mut().flatten().flatten() {
            if label.abs() == from {
                *label = label.signum() * to;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A line alone in its piece, as one between two `ε` vertices is.
    fn alone(slots: u64, rep: i32, id: usize) -> ColorLine {
        ColorLine {
            slots,
            rep,
            piece: ColorPiece { id, legs: 0 },
            listed: true,
        }
    }

    /// A line in the piece `id`, which holds the external legs `legs`.
    fn within(slots: u64, rep: i32, id: usize, legs: u64) -> ColorLine {
        ColorLine {
            slots,
            rep,
            piece: ColorPiece { id, legs },
            listed: true,
        }
    }

    /// `e+ e- > b e+ ve b~ mu- vm~` through a top pair: the top carries its `b`'s
    /// line and the `W` nothing. A singlet over the `b` and a lepton has a line it
    /// cannot carry, so it gets no colour rather than one of its own making, and
    /// the lines beside it keep theirs.
    #[test]
    fn a_resonance_carries_the_lines_its_legs_leave_open() {
        let legs = [
            [0, 0],
            [0, 0],
            [501, 0],
            [0, 0],
            [0, 0],
            [0, 501],
            [0, 0],
            [0, 0],
        ];
        let lines = [
            alone(0b000110, 1, 0),
            alone(0b000111, 3, 1),
            alone(0b111000, -3, 2),
            alone(0b111111, 1, 3),
        ];
        assert_eq!(
            line_colors(&lines, &legs, 2),
            [Ok([0, 0]), Ok([501, 0]), Ok([0, 501]), Ok([0, 0])]
        );
        let odd = [alone(0b000011, 1, 0), alone(0b111000, -3, 1)];
        assert_eq!(
            line_colors(&odd, &legs, 2),
            [Err(Unwritten::DoesNotFit), Ok([0, 501])]
        );
        // An octet over the `b` and the `b~` of another line each.
        let legs = [[501, 502], [0, 0], [501, 0], [0, 502]];
        assert_eq!(
            line_colors(&[alone(0b11, 8, 0)], &legs, 2),
            [Ok([501, 502])]
        );
        assert_eq!(
            line_colors(&[alone(0b11, 1, 0)], &legs, 2),
            [Err(Unwritten::DoesNotFit)]
        );
    }

    /// A sextet carries two colours, the second negated, and an antisextet two
    /// anticolours, the first slot negated; the daughter with the highest lowest
    /// leg gives the first line. The third case is `d6 > ut~* dt, ut~* > ut~ g`
    /// read with a gluon as the last leg: the quark that radiated it holds the
    /// lowest leg and comes second.
    #[test]
    fn a_sextet_carries_two_lines_in_madevents_order() {
        let beams = [[0, 0], [0, 0]];
        let two = |a, b| [beams[0], beams[1], a, b];
        assert_eq!(
            line_colors(&[alone(0b11, 6, 0)], &two([501, 0], [502, 0]), 2),
            [Ok([502, -501])]
        );
        assert_eq!(
            line_colors(&[alone(0b11, -6, 0)], &two([0, 501], [0, 502]), 2),
            [Ok([-501, 502])]
        );
        let legs = [beams[0], beams[1], [501, 0], [502, 0], [503, 501]];
        let lines = [alone(0b101, 3, 0), alone(0b111, 6, 1)];
        assert_eq!(
            line_colors(&lines, &legs, 2),
            [Ok([503, 0]), Ok([502, -503])]
        );
        // One quark is not a sextet.
        assert_eq!(
            line_colors(&[alone(0b01, 6, 0)], &two([501, 0], [502, 0]), 2),
            [Err(Unwritten::DoesNotFit)]
        );
    }

    /// A triplet decaying at an `ε` vertex gets a line no leg has, on the side its
    /// representation puts it; a line above it with no daughter but that triplet
    /// and singlets carries the same one; and a triplet above it that the legs can
    /// colour takes their line.
    #[test]
    fn a_triplet_at_an_epsilon_vertex_carries_a_new_line() {
        // `ut dt > d3~ zt, d3~ > ut dt`, and the same with the `zt` radiated off
        // the `d3~`.
        let legs = [[502, 0], [501, 0], [501, 0], [502, 0], [0, 0]];
        let lines = [within(0b011, -3, 0, 0), within(0b111, -3, 0, 0)];
        assert_eq!(line_colors(&lines, &legs, 2), [Ok([0, 503]), Ok([0, 503])]);
        let conjugate = legs.map(|[c, a]| [a, c]);
        assert_eq!(
            line_colors(&[alone(0b011, 3, 0)], &conjugate, 2),
            [Ok([503, 0])]
        );
    }

    /// `bt > ut~ d3~, d3~ > ut dt`, listed whole and with the `bt` off shell: the
    /// `ut~` ends a line of one of the `d3~`'s daughters, so the `d3~` is left out
    /// and the `bt` is not. Where the quark beside it ends a line of its own (`g ut >
    /// d3~ dt~` with the `dt~` on the gluon's line), or the line is in the decay of
    /// another listed diquark, the `d3~` is written.
    #[test]
    fn a_diquark_sharing_a_line_with_a_quark_beside_it_is_left_out() {
        let legs = [[502, 0], [0, 501], [0, 503], [502, 0], [503, 0], [0, 501]];
        let (d3, bt) = (alone(0b0110, -3, 0), alone(0b0111, 3, 1));
        let left_out = Err(Unwritten::ShowerRejects);
        assert_eq!(line_colors(&[d3, bt], &legs, 2), [left_out, Ok([502, 0])]);
        let off_shell = ColorLine {
            listed: false,
            ..bt
        };
        assert_eq!(line_colors(&[d3, off_shell], &legs, 2)[0], left_out);

        let d3 = alone(0b011, -3, 0);
        let gluon = |beside| [[502, 503], [501, 0], [501, 0], [502, 0], [0, beside]];
        assert_eq!(line_colors(&[d3], &gluon(503), 2), [Ok([0, 504])]);
        let quark = [[502, 503], [503, 0], [501, 0], [502, 0], [0, 501]];
        assert_eq!(line_colors(&[d3], &quark, 2), [left_out]);

        // `ut ut~ > d3 d3~`, and the same with the `d3` off shell.
        let legs = [[503, 0], [0, 501], [0, 501], [0, 502], [502, 0], [503, 0]];
        let pair = [alone(0b0011, 3, 0), alone(0b1100, -3, 1)];
        assert_eq!(line_colors(&pair, &legs, 2), [Ok([504, 0]), Ok([0, 505])]);
        let single = [
            ColorLine {
                listed: false,
                ..pair[0]
            },
            pair[1],
        ];
        assert_eq!(line_colors(&single, &legs, 2)[1], left_out);
    }

    /// `g g > d3 d3~` with both decaying at `ε` vertices. The two gluons and the
    /// two diquarks are one piece, and the diquarks are the two ends of one line,
    /// whether the gluons leave a line open or not.
    #[test]
    fn two_diquarks_of_one_piece_share_a_line() {
        let pair = [
            within(0b0011, 3, 0, 0b000011),
            within(0b1100, -3, 0, 0b000011),
        ];
        let daughters = [[0, 504], [0, 502], [501, 0], [502, 0]];
        let legs = [
            [501, 503],
            [503, 504],
            daughters[0],
            daughters[1],
            daughters[2],
            daughters[3],
        ];
        assert_eq!(line_colors(&pair, &legs, 2), [Ok([505, 0]), Ok([0, 505])]);
        // The gluon they came from is over the legs, which colour it.
        let with_gluon = [pair[0], pair[1], within(0b1111, 8, 0, 0b000011)];
        assert_eq!(line_colors(&with_gluon, &legs, 2)[2], Ok([501, 504]));

        let closed = [
            [504, 503],
            [503, 504],
            [0, 502],
            [0, 501],
            [501, 0],
            [502, 0],
        ];
        assert_eq!(line_colors(&pair, &closed, 2), [Ok([505, 0]), Ok([0, 505])]);
        // In pieces of their own (a pair made through an exchanged quark with an
        // `ε` vertex at each end) the two lines have nothing to go on as.
        let apart = [alone(0b0011, 3, 0), alone(0b1100, -3, 1)];
        assert_eq!(line_colors(&apart, &legs, 2), [Ok([505, 0]), Ok([0, 506])]);
    }

    /// `ut dt > d3~*, d3~* > d3~ g, d3~ > ut dt`. Listed on its own, the inner
    /// diquark is a product of the collision, where the gluon's colour already
    /// runs to a beam, and its line is new. Below a listed outer one it is a
    /// product of that one's decay, where the gluon's colour ends on nothing else.
    #[test]
    fn a_line_is_open_within_the_step_the_record_shows() {
        let legs = [[503, 0], [501, 0], [501, 0], [502, 0], [503, 502]];
        let piece = 0b10000;
        let (inner, outer) = (within(0b011, -3, 0, piece), within(0b111, -3, 0, piece));
        let alone = [
            inner,
            ColorLine {
                listed: false,
                ..outer
            },
        ];
        assert_eq!(line_colors(&alone, &legs, 2)[0], Ok([0, 504]));
        assert_eq!(
            line_colors(&[inner, outer], &legs, 2),
            [Ok([0, 503]), Ok([0, 502])]
        );
    }

    /// A singlet decaying to three quarks through a diquark has no line of its
    /// own, and the diquark carries the third quark's.
    #[test]
    fn a_singlet_may_decay_to_three_quarks() {
        let legs = [[0, 0], [0, 0], [501, 0], [502, 0], [503, 0]];
        let piece = 0b10000;
        let lines = [within(0b011, -3, 0, piece), alone(0b111, 1, 1)];
        assert_eq!(line_colors(&lines, &legs, 2), [Ok([0, 503]), Ok([0, 0])]);
        assert_eq!(line_colors(&[alone(0b111, 1, 0)], &legs, 2), [Ok([0, 0])]);
    }
}

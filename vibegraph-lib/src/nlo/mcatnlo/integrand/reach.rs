//! All the ways in which a real configuration is made: the sectors of every Born that
//! have it, each with its own Born configuration under it.

use std::collections::HashMap;

use super::fold::SameBorn;
use super::{EventKind, MatchedIntegrand, OneLoop, Scratch, SectorWeight};
use crate::helas::repr::lorentz::LorentzVector;
use crate::nlo::fks::integrand::{from_a_beam, onto_a_beam, DrawnBorn};
use crate::nlo::fks::map::{project, Born, Kinematics, RadiationMap};
use crate::unweight::ChannelIntegrand;

type Momentum = LorentzVector<f64>;

/// A sector of a Born for one of the Born's flavour copies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Way {
    pub born: usize,
    pub sector: usize,
    pub copy: usize,
}

/// A way that a configuration is made in, and how densely.
#[derive(Clone, Debug)]
pub(super) struct Reached {
    pub way: Way,
    /// For each leg of the sector's real process the leg of the configuration.
    pub order: Vec<usize>,
    /// The Born under the configuration.
    pub born: Vec<Momentum>,
    /// The part of the H weight, per `dx₁ dx₂ dΦ` of the configuration.
    pub density: f64,
    pub at: SectorWeight,
}

/// The flavours of a configuration up to the order of its outgoing legs.
type Flavours = (Vec<i64>, Vec<i64>);

fn flavours(pdg: &[i64]) -> Flavours {
    let mut outgoing = pdg[2..].to_vec();
    outgoing.sort_unstable();
    (pdg[..2].to_vec(), outgoing)
}

/// By the flavours of the real configuration.
pub(super) struct Ways(HashMap<Flavours, Vec<Way>>);

/// Every order of the legs `from` that has the flavours `to`.
fn orders(from: &[i64], to: &[i64]) -> Vec<Vec<usize>> {
    let mut found: Vec<Vec<usize>> = vec![vec![0, 1]];
    for pdg in &to[2..] {
        found = (found.iter())
            .flat_map(|order| {
                (2..from.len())
                    .filter(|leg| from[*leg] == *pdg && !order.contains(leg))
                    .map(|leg| [&order[..], &[leg]].concat())
            })
            .collect();
    }
    found
}

/// `dX/dr` with `dX = dx₁ dx₂ dΦ` of the event over that of its Born, and `r` the three
/// uniforms of the radiation.
pub(super) fn volume(event: &Kinematics) -> f64 {
    event.measure * 2.0 * event.real.s_hat * event.emission.xi * event.width
}

impl MatchedIntegrand<'_> {
    pub(super) fn ways(&self) -> Ways {
        let mut ways: HashMap<Flavours, Vec<Way>> = HashMap::new();
        for (born, term) in self.fks.process().process().borns().iter().enumerate() {
            for (sector, of) in term.sectors().iter().enumerate() {
                for (copy, map) in term.copies().iter().enumerate() {
                    let pdg = of.sector().real.pdg().iter().map(|&p| map.apply(p));
                    let key = flavours(&pdg.collect::<Vec<_>>());
                    ways.entry(key)
                        .or_default()
                        .push(Way { born, sector, copy });
                }
            }
        }
        Ways(ways)
    }

    /// Every way to the configuration of these legs, with its density. `momenta` are in
    /// any frame with incoming leg 0 along `+z`.
    pub(super) fn reached(
        &self,
        ways: &Ways,
        pdg: &[i64],
        momenta: &[Momentum],
        fractions: [f64; 2],
        scratch: &mut Scratch,
    ) -> Vec<Reached> {
        let mut found = Vec::new();
        for &way in &ways.0[&flavours(pdg)] {
            let term = &self.fks.process().process().borns()[way.born];
            let sector = term.sectors()[way.sector].sector();
            let own = sector.real.pdg().iter();
            let own: Vec<i64> = own.map(|&p| term.copies()[way.copy].apply(p)).collect();
            for order in orders(pdg, &own) {
                let real: Vec<Momentum> = order.iter().map(|&leg| momenta[leg]).collect();
                if let Some((at, born, density)) = self.density(way, &real, fractions, scratch) {
                    found.push(Reached {
                        way,
                        order,
                        born,
                        density,
                        at,
                    });
                }
            }
        }
        found
    }

    fn density(
        &self,
        way: Way,
        real: &[Momentum],
        fractions: [f64; 2],
        scratch: &mut Scratch,
    ) -> Option<(SectorWeight, Vec<Momentum>, f64)> {
        let channels = self.fks.channels();
        let of_born = channels.iter().position(|c| c.born == way.born)?;
        let channel = &channels[of_born];
        let sector = self.fks.process().process().borns()[way.born].sectors()[way.sector].sector();
        let under = project(real, fractions, sector.j);
        let born = Born {
            momenta: &under.momenta,
            fractions: under.fractions,
        };
        let map = RadiationMap::new(born, sector.j);
        let [r_xi, r_y, r_phi] = map.uniforms(&under.emission, channel.tau_min)?;
        let groups = &self.borns[way.born].groups;
        let group = groups.iter().position(|g| g.contains(&way.sector))?;
        let shares = &self.group_shares[EventKind::H as usize][way.born];
        let pick = shares[..group].iter().sum::<f64>() + 0.5 * shares[group];
        let ([u_xi, u_y], slope) = if sector.j < 2 && self.fks.settings().beam_draw {
            let drawn = onto_a_beam([r_xi, r_y], under.fractions[sector.j]);
            (drawn, from_a_beam(drawn, under.fractions[sector.j]).1)
        } else {
            ([r_xi, r_y], 1.0)
        };
        let mut u = vec![0.5; self.channel_grid_ndim(of_born) + 1];
        let first = self.fks.born_ndim(channel);
        u[first..first + 4].copy_from_slice(&[u_xi, u_y, r_phi, pick]);
        let drawn = DrawnBorn {
            momenta: under.momenta,
            fractions: under.fractions,
            measure: 1.0,
        };
        let weights = self.evaluate(
            EventKind::H,
            channel,
            &u,
            &drawn,
            OneLoop::StandIn,
            &mut SameBorn::default(),
            scratch,
            true,
        );
        let at = (weights.sectors.into_iter()).find(|s| s.sector == way.sector)?;
        let event = at.event.as_ref()?;
        let density = at.weights[way.copy] * shares[group] / slope / volume(event);
        Some((at, drawn.momenta, density))
    }
}

#[cfg(test)]
mod tests;

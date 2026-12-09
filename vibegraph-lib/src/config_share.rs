//! An integration's configuration shares and channel membership, as the
//! integrate artifact banks them ([`ConfigShare`], [`ChannelMember`]).
//!
//! The integrands split every point's value over the configurations of each
//! evaluator they sum, in [`share_offsets`](crate::hadronic::share_offsets)'s
//! layout: per evaluator, its configurations in `AMP2` order, then one slot for
//! the weight no configuration carried. The integration accumulates each part
//! per channel ([`ChannelIntegration::shares`]). The functions here sum the
//! parts over channels and say which sets and diagrams each part and each
//! channel stands for. [`ConfigShare`] documents the partition.

use crate::artifact::{ChannelMember, ConfigShare, SetRef};
use crate::diagrams::diagram::Diagram;
use crate::diagrams::DiagramSet;
use crate::hadronic::ChannelIntegration;
use crate::helas::eval::{config_groups, config_tag, AmplitudeEvaluator};
use crate::multiplicity::MultiplicitySum;
use crate::proton::FlavorGroups;
use crate::ufo::UFOModel;

/// Share `k` summed over every channel's term: integrals added, errors in
/// quadrature, both scaled by `unit`, as the cross section's are.
fn summed(per_channel: &[ChannelIntegration], k: usize, unit: f64) -> (f64, f64) {
    let (mut sigma, mut variance) = (0.0, 0.0);
    for c in per_channel {
        // A share outside the channel's window is no part of its term: zero at
        // every point it drew, so leaving it out moves no bit of the sum.
        if let Some(r) = k.checked_sub(c.share_offset).and_then(|i| c.shares.get(i)) {
            sigma += r.integral;
            variance += r.std_dev * r.std_dev;
        }
    }
    (sigma * unit, variance.sqrt() * unit)
}

/// One evaluator's entries: a [`ConfigShare`] per configuration and the
/// unattributed one, its parts from `offset` on.
fn evaluator_shares(
    eval: &AmplitudeEvaluator,
    set: usize,
    members: Vec<SetRef>,
    offset: usize,
    per_channel: &[ChannelIntegration],
    unit: f64,
) -> Vec<ConfigShare> {
    let configs = eval.config_members();
    let mut carried = vec![false; eval.n_diagrams()];
    for d in configs.iter().flatten() {
        carried[*d] = true;
    }
    let contact: Vec<usize> = (0..eval.n_diagrams()).filter(|&d| !carried[d]).collect();
    let entry = |c: Option<usize>, diagrams: Vec<usize>| {
        let k = offset + c.unwrap_or(configs.len());
        let (sigma, sigma_err) = summed(per_channel, k, unit);
        ConfigShare {
            set,
            configuration: c,
            diagrams,
            contact_diagrams: contact.clone(),
            members: members.clone(),
            sigma,
            sigma_err,
        }
    };
    let mut out: Vec<ConfigShare> = configs
        .iter()
        .enumerate()
        .map(|(c, diagrams)| entry(Some(c), diagrams.clone()))
        .collect();
    out.push(entry(None, Vec::new()));
    out
}

/// The evaluator configuration a channel built from `diagrams` (indices into
/// the evaluator's own set) is counted in: the one holding its first diagram
/// that any configuration holds.
fn config_of(configs: &[Vec<usize>], diagrams: &[usize]) -> Option<usize> {
    diagrams
        .iter()
        .find_map(|d| configs.iter().position(|members| members.contains(d)))
}

/// A fixed-energy run's shares and channel members.
///
/// `evals` are the run's subprocesses as compiled, one per non-empty set of
/// `sets` in order. The run's channels, where it has more than one grid's
/// worth, are the [`config_groups`] of every subprocess's diagrams taken
/// together ([`crate::hadronic::channel_diagrams`]); a channel whose group
/// spans several subprocesses serves each of them.
pub fn fixed_energy(
    sets: &[DiagramSet],
    evals: &[AmplitudeEvaluator],
    model: &UFOModel,
    per_channel: &[ChannelIntegration],
    unit: f64,
) -> (Vec<ConfigShare>, Vec<Vec<ChannelMember>>) {
    let set_of: Vec<usize> = sets
        .iter()
        .enumerate()
        .filter(|(_, s)| !s.diagrams.is_empty())
        .map(|(k, _)| k)
        .collect();
    assert_eq!(set_of.len(), evals.len(), "one evaluator per non-empty set");
    let identity = |k: usize| SetRef {
        set: k,
        final_order: (0..sets[k].particles_out.len()).collect(),
    };
    let mut shares = Vec::new();
    let mut offsets = Vec::with_capacity(evals.len());
    for (eval, &k) in evals.iter().zip(&set_of) {
        offsets.push(shares.len());
        shares.extend(evaluator_shares(
            eval,
            k,
            vec![identity(k)],
            shares.len(),
            per_channel,
            unit,
        ));
    }

    // Flattened diagram index → (subprocess, its own index).
    let mut flat: Vec<(usize, usize)> = Vec::new();
    let mut diagrams: Vec<Diagram> = Vec::new();
    for (i, &k) in set_of.iter().enumerate() {
        flat.extend((0..sets[k].diagrams.len()).map(|d| (i, d)));
        diagrams.extend(sets[k].diagrams.iter().cloned());
    }
    let groups = config_groups(&diagrams, model);
    let members = if groups.len() == per_channel.len() && !groups.is_empty() {
        let configs: Vec<Vec<Vec<usize>>> = evals.iter().map(|e| e.config_members()).collect();
        groups
            .iter()
            .map(|group| {
                let mut by_sub: Vec<(usize, Vec<usize>)> = Vec::new();
                for &f in group {
                    let (i, d) = flat[f];
                    match by_sub.iter_mut().find(|(j, _)| *j == i) {
                        Some((_, ds)) => ds.push(d),
                        None => by_sub.push((i, vec![d])),
                    }
                }
                by_sub
                    .into_iter()
                    .map(|(i, ds)| ChannelMember {
                        set: identity(set_of[i]),
                        share: config_of(&configs[i], &ds).map(|c| offsets[i] + c),
                        diagrams: ds,
                    })
                    .collect()
            })
            .collect()
    } else {
        vec![Vec::new(); per_channel.len()]
    };
    (shares, members)
}

/// A member's own diagrams for each of the representative's [`config_groups`]
/// groups, by [`config_tag`]: the member group whose diagrams carry the tag of
/// the representative group's first. The member's legs stand where the
/// representative's do, so a tag is comparable across the two; a group with no
/// counterpart maps to nothing.
fn member_groups(rep: &[Diagram], member: &[Diagram], model: &UFOModel) -> Vec<Vec<usize>> {
    let rep_groups = config_groups(rep, model);
    let own = config_groups(member, model);
    if own == rep_groups {
        return own;
    }
    let own_tags: Vec<_> = own
        .iter()
        .map(|g| config_tag(&member[g[0]], model))
        .collect();
    rep_groups
        .iter()
        .map(|g| {
            let tag = config_tag(&rep[g[0]], model);
            own_tags
                .iter()
                .position(|t| *t == tag)
                .map(|i| own[i].clone())
                .unwrap_or_default()
        })
        .collect()
}

/// What [`hadronic`] keeps per flavour group: its first entry in the shares,
/// its members as enumerated sets, and per member its own diagrams of each of
/// the representative's channel groups ([`member_groups`]).
struct GroupLayout {
    offset: usize,
    origins: Vec<SetRef>,
    own: Vec<Vec<Vec<usize>>>,
}

/// A proton-beam run's shares and channel members: per part of `integ`, per
/// flavour group of `groups[part]`, its representative's evaluator's shares
/// with every member set listed, and per channel every `(group, channel)` pair
/// it serves, once per member of the pair's group.
///
/// # Errors
///
/// Where a group member is not a reordering of any set of `sets`.
pub fn hadronic(
    sets: &[DiagramSet],
    groups: &[FlavorGroups],
    integ: &MultiplicitySum<'_>,
    model: &UFOModel,
    per_channel: &[ChannelIntegration],
    unit: f64,
) -> Result<(Vec<ConfigShare>, Vec<Vec<ChannelMember>>), String> {
    assert_eq!(
        groups.len(),
        integ.parts().len(),
        "one decomposition per part"
    );
    let mut shares = Vec::new();
    let mut layout: Vec<Vec<GroupLayout>> = Vec::new();
    for part in groups {
        let mut part_layout = Vec::new();
        for g in part.groups() {
            let origins = g.member_origins(sets, model)?;
            let rep = g.diagrams();
            let own: Vec<Vec<Vec<usize>>> = (0..g.members().len())
                .map(|m| member_groups(rep, &g.member_diagram_set(m).diagrams, model))
                .collect();
            let offset = shares.len();
            shares.extend(evaluator_shares(
                g.evaluator(),
                origins[0].set,
                origins.clone(),
                offset,
                per_channel,
                unit,
            ));
            part_layout.push(GroupLayout {
                offset,
                origins,
                own,
            });
        }
        layout.push(part_layout);
    }
    assert_eq!(shares.len(), integ.share_count(), "one entry per share");

    let mut members = Vec::with_capacity(per_channel.len());
    for (k, part) in integ.parts().iter().enumerate() {
        let decomposition = &groups[k];
        for pairs in part.channel_members() {
            let mut entries = Vec::new();
            for id in pairs {
                let g = &decomposition.groups()[id.group];
                let GroupLayout {
                    offset,
                    origins,
                    own,
                } = &layout[k][id.group];
                let rep_groups = config_groups(g.diagrams(), model);
                let share = config_of(&g.evaluator().config_members(), &rep_groups[id.channel])
                    .map(|c| offset + c);
                for (origin, own) in origins.iter().zip(own) {
                    entries.push(ChannelMember {
                        set: origin.clone(),
                        diagrams: own.get(id.channel).cloned().unwrap_or_default(),
                        share,
                    });
                }
            }
            members.push(entries);
        }
    }
    Ok((shares, members))
}

#[cfg(test)]
mod tests {
    use super::summed;
    use crate::budget::{integrate_channels, BlockAllocation, Budget, StopSignal};
    use crate::hadronic::ChannelIntegration;
    use crate::unweight::ChannelIntegrand;
    use crate::vegas::{IterationCombination, LaneWidth, VegasConfig};

    /// Four channels in two parts, the way a sum over multiplicities lays its
    /// shares out: channels 0 and 1 write only shares 0..2, channels 2 and 3
    /// only shares 2..5, each value split over its part's shares, with a cut.
    /// `declare` says whether the integrand reports those windows or leaves
    /// every channel the whole split.
    struct Parts {
        declare: bool,
        width: LaneWidth,
    }

    impl Parts {
        fn window(j: usize) -> std::ops::Range<usize> {
            if j < 2 {
                0..2
            } else {
                2..5
            }
        }
    }

    impl ChannelIntegrand for Parts {
        fn channel_count(&self) -> usize {
            4
        }

        fn channel_grid_ndim(&self, _: usize) -> usize {
            2
        }

        fn share_count(&self) -> usize {
            5
        }

        fn share_window(&self, j: usize) -> std::ops::Range<usize> {
            if self.declare {
                Self::window(j)
            } else {
                0..self.share_count()
            }
        }

        fn value_in_channel(&self, j: usize, u: &[f64]) -> f64 {
            self.value_in_channel_shared(j, u, &mut [0.0; 5])
        }

        fn value_in_channel_shared(&self, j: usize, u: &[f64], shares: &mut [f64]) -> f64 {
            if u[1] < 0.15 {
                return 0.0;
            }
            let w = (1.5 * u[0]).exp() * (0.2 + u[1]) * (1 + j) as f64;
            let window = Self::window(j);
            let n = window.len() as f64;
            for (i, s) in shares[window].iter_mut().enumerate() {
                *s += w * (1.0 + i as f64 * u[0]) / (n + u[0] * (n * (n - 1.0) / 2.0));
            }
            w
        }

        fn lane_width(&self) -> LaneWidth {
            self.width
        }
    }

    fn run(declare: bool, width: LaneWidth) -> Vec<ChannelIntegration> {
        let (per_channel, _, _) = integrate_channels(
            &Parts { declare, width },
            &[0.1, 0.2, 0.3, 0.4],
            &VegasConfig::new(0.5),
            IterationCombination::Unweighted,
            Budget::Fixed {
                neval: 3_001,
                niter: 5,
            },
            BlockAllocation::Neyman,
            41,
            &StopSignal::default(),
        );
        per_channel
    }

    /// A channel carries only its own window's shares, and a share outside it
    /// reads as no part of the channel's term: summed over channels, every
    /// configuration share is bitwise the one the whole split gives, where the
    /// out-of-window entries are carried as `+0.0` and added. The whole split's
    /// out-of-window entries are checked to be exactly `+0.0`, which is what
    /// makes leaving them out exact; the channels' own terms are unchanged.
    #[test]
    fn shares_outside_a_channels_window_read_as_absent_and_sum_the_same() {
        for width in [LaneWidth::One, LaneWidth::Four] {
            let windowed = run(true, width);
            let dense = run(false, width);
            for (j, (w, d)) in windowed.iter().zip(&dense).enumerate() {
                let window = Parts::window(j);
                assert_eq!(w.share_offset, window.start, "channel {j}");
                assert_eq!(w.shares.len(), window.len(), "channel {j}");
                assert_eq!((d.share_offset, d.shares.len()), (0, 5), "channel {j}");
                for (k, r) in d.shares.iter().enumerate() {
                    if !window.contains(&k) {
                        assert_eq!(
                            (r.integral.to_bits(), r.std_dev.to_bits()),
                            (0, 0),
                            "channel {j}, share {k} outside its window is not +0.0"
                        );
                    }
                }
                assert_eq!(
                    format!("{:?} {:?}", w.result, w.kept),
                    format!("{:?} {:?}", d.result, d.kept),
                    "channel {j}: its own term moved"
                );
            }
            for k in 0..5 {
                let (a, ea) = summed(&windowed, k, 1.0);
                let (b, eb) = summed(&dense, k, 1.0);
                assert!(
                    a > 0.0,
                    "{width:?}: share {k} is empty, the check is vacuous"
                );
                assert_eq!(
                    (a.to_bits(), ea.to_bits()),
                    (b.to_bits(), eb.to_bits()),
                    "{width:?}: share {k}: {a:e} ± {ea:e} windowed, {b:e} ± {eb:e} whole"
                );
            }
        }
    }
}

//! An integration's configuration shares and channel membership, as the
//! integrate artifact banks them ([`ConfigShare`], [`ChannelMember`]).
//!
//! The integrands split every point's value over the configurations of each
//! evaluator they sum, in [`share_offsets`](crate::hadronic::share_offsets)'s
//! layout: per evaluator, its configurations in `AMP2` order, then one slot for
//! the weight no configuration carried. The integration sums each part over
//! every channel as it goes
//! ([`ConvergenceReport::shares`](crate::budget::ConvergenceReport::shares)).
//! The functions here bank those sums and say which sets and diagrams each part
//! and each channel stands for. [`ConfigShare`] documents the partition.

use crate::artifact::{ChannelMember, ConfigShare, SetRef};
use crate::diagrams::diagram::Diagram;
use crate::diagrams::DiagramSet;
use crate::hadronic::ShareResult;
use crate::helas::eval::{config_groups, config_tag, AmplitudeEvaluator};
use crate::multiplicity::MultiplicitySum;
use crate::proton::{ChannelId, FlavorGroups};
use crate::ufo::UFOModel;

/// Share `k`'s term over every channel, scaled by `unit` as the cross
/// section's is; zero where the run kept no iteration.
fn summed(totals: &[ShareResult], k: usize, unit: f64) -> (f64, f64) {
    totals
        .get(k)
        .map_or((0.0, 0.0), |r| (r.integral * unit, r.std_dev * unit))
}

/// One evaluator's entries: a [`ConfigShare`] per configuration and the
/// unattributed one, its parts from `offset` on.
fn evaluator_shares(
    eval: &AmplitudeEvaluator,
    set: usize,
    members: Vec<SetRef>,
    offset: usize,
    totals: &[ShareResult],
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
        let (sigma, sigma_err) = summed(totals, k, unit);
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
    n_channels: usize,
    totals: &[ShareResult],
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
            totals,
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
    let members = if groups.len() == n_channels && !groups.is_empty() {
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
        vec![Vec::new(); n_channels]
    };
    (shares, members)
}

/// A member's own diagrams for each of the representative's [`config_groups`]
/// groups `rep_groups`, by [`config_tag`]: the member group whose diagrams carry
/// the tag of the representative group's first. The member's legs stand where
/// the representative's do, so a tag is comparable across the two; a group with
/// no counterpart maps to nothing.
fn member_groups(
    rep_groups: &[Vec<usize>],
    rep: &[Diagram],
    member: &[Diagram],
    model: &UFOModel,
) -> Vec<Vec<usize>> {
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
/// its members as enumerated sets, per member its own diagrams of each of the
/// representative's channel groups ([`member_groups`]), the representative's
/// [`config_groups`] themselves, and its evaluator's configurations
/// ([`AmplitudeEvaluator::config_members`]). Every channel of the group reads
/// the last two, so they are formed once here rather than per channel.
struct GroupLayout {
    offset: usize,
    origins: Vec<SetRef>,
    own: Vec<Vec<Vec<usize>>>,
    rep_groups: Vec<Vec<usize>>,
    configs: Vec<Vec<usize>>,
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
    n_channels: usize,
    totals: &[ShareResult],
    unit: f64,
) -> Result<(Vec<ConfigShare>, Vec<Vec<ChannelMember>>), String> {
    assert_eq!(
        groups.len(),
        integ.parts().len(),
        "one decomposition per part"
    );
    let channel_members: Vec<&[Vec<ChannelId>]> = integ
        .parts()
        .iter()
        .map(|part| part.channel_members())
        .collect();
    let (shares, members) = hadronic_from_pairs(
        sets,
        groups,
        &channel_members,
        model,
        n_channels,
        &configuration_totals(integ, totals),
        unit,
    )?;
    let counted: usize = integ
        .parts()
        .iter()
        .map(|part| part.configuration_share_count())
        .sum();
    assert_eq!(shares.len(), counted, "one entry per configuration share");
    Ok((shares, members))
}

/// The shares of `totals` that are configurations', part after part: each
/// part's own, without its process lines' that follow them.
fn configuration_totals(integ: &MultiplicitySum<'_>, totals: &[ShareResult]) -> Vec<ShareResult> {
    if totals.is_empty() {
        return Vec::new();
    }
    integ
        .parts()
        .iter()
        .enumerate()
        .flat_map(|(k, part)| {
            let at = integ.share_offset(k);
            totals[at..at + part.configuration_share_count()]
                .iter()
                .copied()
        })
        .collect()
}

/// [`hadronic`] over each part's channels given as the `(group, channel)` pairs
/// each serves (`channel_members[part]`, in channel order), rather than read off
/// the integrand that built them.
pub(crate) fn hadronic_from_pairs(
    sets: &[DiagramSet],
    groups: &[FlavorGroups],
    channel_members: &[&[Vec<ChannelId>]],
    model: &UFOModel,
    n_channels: usize,
    totals: &[ShareResult],
    unit: f64,
) -> Result<(Vec<ConfigShare>, Vec<Vec<ChannelMember>>), String> {
    let mut shares = Vec::new();
    let mut layout: Vec<Vec<GroupLayout>> = Vec::new();
    for part in groups {
        let mut part_layout = Vec::new();
        for g in part.groups() {
            let origins = g.member_origins(sets, model)?;
            let rep = g.diagrams();
            let rep_groups = config_groups(rep, model);
            let own: Vec<Vec<Vec<usize>>> = (0..g.members().len())
                .map(|m| member_groups(&rep_groups, rep, &g.member_diagram_set(m).diagrams, model))
                .collect();
            let offset = shares.len();
            shares.extend(evaluator_shares(
                g.evaluator(),
                origins[0].set,
                origins.clone(),
                offset,
                totals,
                unit,
            ));
            part_layout.push(GroupLayout {
                offset,
                origins,
                own,
                rep_groups,
                configs: g.evaluator().config_members(),
            });
        }
        layout.push(part_layout);
    }

    let mut members = Vec::with_capacity(n_channels);
    for (k, part_channels) in channel_members.iter().enumerate() {
        for pairs in *part_channels {
            let mut entries = Vec::new();
            for id in pairs {
                let GroupLayout {
                    offset,
                    origins,
                    own,
                    rep_groups,
                    configs,
                } = &layout[k][id.group];
                let share = config_of(configs, &rep_groups[id.channel]).map(|c| offset + c);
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
    use super::*;
    use crate::artifact::IntegrateArtifact;
    use crate::diagrams::{forbidden_onshell_lists, parse_proc_card, ParsingOptions};
    use crate::hadronic::channel_diagrams;
    use crate::hadronic::ShareResult;
    use crate::multiplicity::{multiplicity_groups_of_with, MultiplicityGroups};
    use crate::ufo::bind::bind_recorded;
    use std::time::Instant;

    /// The channel members as [`hadronic_from_pairs`] formed them when every
    /// channel recomputed its group's [`config_groups`] and its evaluator's
    /// configurations, and every member recomputed the representative's groups:
    /// the arithmetic the per-group layout must reproduce entry for entry.
    fn members_recomputed_per_channel(
        groups: &[FlavorGroups],
        channel_members: &[&[Vec<ChannelId>]],
        model: &UFOModel,
        offsets: &[Vec<usize>],
        origins: &[Vec<Vec<SetRef>>],
    ) -> Vec<Vec<ChannelMember>> {
        let own_of = |rep: &[Diagram], member: &[Diagram]| -> Vec<Vec<usize>> {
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
        };
        let mut members = Vec::new();
        for (k, part_channels) in channel_members.iter().enumerate() {
            for pairs in *part_channels {
                let mut entries = Vec::new();
                for id in pairs {
                    let g = &groups[k].groups()[id.group];
                    let rep_groups = config_groups(g.diagrams(), model);
                    let share = config_of(&g.evaluator().config_members(), &rep_groups[id.channel])
                        .map(|c| offsets[k][id.group] + c);
                    for (m, origin) in origins[k][id.group].iter().enumerate() {
                        let own = own_of(g.diagrams(), &g.member_diagram_set(m).diagrams);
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
        members
    }

    /// Forming each group's [`config_groups`] and configurations once, rather
    /// than once per channel and per member, banks the same channel members:
    /// every set, diagram list and share index equal to the per-channel
    /// recomputation's, on a three-jet proton card whose flavour groups have
    /// several members each.
    /// It cannot see a change both sides make, since the shares themselves are
    /// formed by one [`evaluator_shares`].
    #[test]
    fn per_group_layout_banks_the_per_channel_members() {
        use crate::diagrams::EnumerationPool;
        use crate::multiplicity::multiplicity_groups;
        use crate::runcard::RunCard;
        use crate::ufo::sm::{sm_model, SMRestrict};
        use crate::ufo::EvaluatedModel;

        let model = sm_model(SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model(model.clone());
        let parsed = parse_proc_card(
            "define p = g u c d s u~ c~ d~ s~\ndefine j = p\ngenerate p p > j j j\n",
            &ParsingOptions::default(),
        )
        .unwrap();
        let rc = RunCard::parse(
            "  1 = lpp1\n  1 = lpp2\n  6500.0 = ebeam1\n  6500.0 = ebeam2\n  20.0 = ptj\n\
             \x20 5.0 = etaj\n  0.4 = drjj\n  4 = maxjetflavor\n",
        )
        .unwrap();
        let MultiplicityGroups { groups, .. } =
            multiplicity_groups(&parsed, &model, &evaluated, &rc, EnumerationPool::Serial).unwrap();
        let sets: Vec<DiagramSet> = groups
            .iter()
            .flat_map(FlavorGroups::groups)
            .flat_map(|g| (0..g.members().len()).map(|m| g.member_diagram_set(m).clone()))
            .collect();
        let pairs: Vec<Vec<Vec<ChannelId>>> = groups
            .iter()
            .map(|part| {
                part.groups()
                    .iter()
                    .enumerate()
                    .flat_map(|(group, g)| {
                        (0..channel_diagrams(g.diagrams(), &evaluated).len())
                            .map(move |channel| vec![ChannelId { group, channel }])
                    })
                    .collect()
            })
            .collect();
        let pair_refs: Vec<&[Vec<ChannelId>]> = pairs.iter().map(Vec::as_slice).collect();
        let (shares, members) =
            hadronic_from_pairs(&sets, &groups, &pair_refs, &model, 0, &[], 1.0).unwrap();

        let mut offsets = Vec::new();
        let mut origins = Vec::new();
        let mut at = 0;
        for part in &groups {
            let (mut part_offsets, mut part_origins) = (Vec::new(), Vec::new());
            for g in part.groups() {
                part_offsets.push(at);
                at += g.evaluator().n_configs() + 1;
                part_origins.push(g.member_origins(&sets, &model).unwrap());
            }
            offsets.push(part_offsets);
            origins.push(part_origins);
        }
        assert_eq!(shares.len(), at);
        let members_with_several = groups
            .iter()
            .flat_map(FlavorGroups::groups)
            .filter(|g| g.members().len() > 1)
            .count();
        assert!(members_with_several > 1, "{members_with_several}");
        let want = members_recomputed_per_channel(&groups, &pair_refs, &model, &offsets, &origins);
        assert_eq!(members, want);
    }

    /// The flavour groups the bench times, and the channel terms the run banks
    /// (`None` where only a card was read, so no run's count is known).
    struct BenchInput {
        sets: Vec<DiagramSet>,
        groups: Vec<FlavorGroups>,
        model: std::sync::Arc<UFOModel>,
        evaluated: crate::ufo::EvaluatedModel,
        channel_terms: Option<usize>,
    }

    /// A proton-beam artifact rebuilt into its flavour groups as `generate`
    /// rebuilds them.
    fn bench_artifact(path: &str) -> BenchInput {
        let artifact = IntegrateArtifact::read_from_path(std::path::Path::new(path)).unwrap();
        let parsed = parse_proc_card(&artifact.proc_card, &ParsingOptions::default()).unwrap();
        let model = artifact.loaded_model().unwrap().model;
        let evaluated = bind_recorded(
            model.clone(),
            &artifact.inputs.params,
            &artifact.inputs.decays,
        )
        .unwrap();
        let forbidden = forbidden_onshell_lists(&parsed, &model).unwrap();
        let MultiplicityGroups { groups, .. } = multiplicity_groups_of_with(
            artifact.sets.clone(),
            artifact.sets.iter().map(|_| None).collect(),
            &forbidden,
            &model,
            &evaluated,
            &artifact.run_card,
        )
        .unwrap();
        BenchInput {
            sets: artifact.sets,
            groups,
            model,
            evaluated,
            channel_terms: Some(artifact.channels.len()),
        }
    }

    /// The `proc_card.dat` and `run_card.dat` in `dir`, enumerated and grouped
    /// as `integrate` does, under the built-in Standard Model restriction its
    /// `import model sm-<restriction>` line names.
    fn bench_card(dir: &str) -> BenchInput {
        use crate::diagrams::{generate_from_proc_card_in, EnumerationPool};
        use crate::multiplicity::multiplicity_groups_of;
        use crate::runcard::RunCard;
        use crate::ufo::sm::{sm_model, SMRestrict};

        let dir = std::path::Path::new(dir);
        let card = std::fs::read_to_string(dir.join("proc_card.dat")).unwrap();
        let rc =
            RunCard::parse(&std::fs::read_to_string(dir.join("run_card.dat")).unwrap()).unwrap();
        let name = card
            .lines()
            .find_map(|l| l.trim().strip_prefix("import model "))
            .unwrap_or("sm")
            .trim();
        let restrict = SMRestrict::from_suffix(name.strip_prefix("sm-"))
            .unwrap_or_else(|| panic!("`import model {name}` is not a built-in SM restriction"));
        let model = sm_model(restrict);
        let evaluated = crate::ufo::EvaluatedModel::from_model(model.clone());
        let parsed = parse_proc_card(&card, &ParsingOptions::default()).unwrap();
        let clock = Instant::now();
        let sets = generate_from_proc_card_in(&parsed, &model, EnumerationPool::Auto).unwrap();
        eprintln!("enumerated in {:.1} s", clock.elapsed().as_secs_f64());
        let forbidden = forbidden_onshell_lists(&parsed, &model).unwrap();
        let clock = Instant::now();
        let MultiplicityGroups { groups, .. } =
            multiplicity_groups_of(sets.clone(), &forbidden, &model, &evaluated, &rc).unwrap();
        eprintln!(
            "grouped and compiled in {:.1} s",
            clock.elapsed().as_secs_f64()
        );
        BenchInput {
            sets,
            groups,
            model,
            evaluated,
            channel_terms: None,
        }
    }

    /// The configurations phase, timed, on the proton-beam artifact named by
    /// `VIBEGRAPH_CONFIG_SHARE_ARTIFACT` or on the directory of cards named by
    /// `VIBEGRAPH_CONFIG_SHARE_CARD`. Every `(group, channel)` pair the integrand
    /// would build is served by a channel of its own, and [`hadronic_from_pairs`]
    /// runs over them with as many channel terms as the artifact banks (for a
    /// card, `VIBEGRAPH_CONFIG_SHARE_CHANNEL_TERMS`, else one per pair), each
    /// carrying every share, as a run's channels do. A measurement, not a check:
    /// it is ignored unless asked for, and asserts only that the phase ran.
    /// Under callgrind, `--toggle-collect=*hadronic_from_pairs*` counts the
    /// phase alone; with `--instr-atstart=no` the setup runs uninstrumented, and
    /// `VIBEGRAPH_CONFIG_SHARE_PAUSE_S` pauses after the `starting` line for
    /// `callgrind_control -i on` to switch instrumentation on.
    #[test]
    #[ignore = "a benchmark over a large artifact or card named by VIBEGRAPH_CONFIG_SHARE_*"]
    fn bench_configurations_phase() {
        let input = match (
            std::env::var("VIBEGRAPH_CONFIG_SHARE_ARTIFACT"),
            std::env::var("VIBEGRAPH_CONFIG_SHARE_CARD"),
        ) {
            (Ok(path), _) => bench_artifact(&path),
            (_, Ok(dir)) => bench_card(&dir),
            _ => panic!("set VIBEGRAPH_CONFIG_SHARE_ARTIFACT or VIBEGRAPH_CONFIG_SHARE_CARD"),
        };
        let BenchInput {
            sets,
            groups,
            model,
            evaluated,
            channel_terms,
        } = input;

        let pairs: Vec<Vec<Vec<ChannelId>>> = groups
            .iter()
            .map(|part| {
                part.groups()
                    .iter()
                    .enumerate()
                    .flat_map(|(group, g)| {
                        (0..channel_diagrams(g.diagrams(), &evaluated).len())
                            .map(move |channel| vec![ChannelId { group, channel }])
                    })
                    .collect()
            })
            .collect();
        let channels: usize = pairs.iter().map(Vec::len).sum();
        let share_count: usize = groups
            .iter()
            .flat_map(FlavorGroups::groups)
            .map(|g| g.evaluator().n_configs() + 1)
            .sum();
        let zero_share = ShareResult {
            integral: 0.0,
            std_dev: 0.0,
        };
        let channel_terms = channel_terms.unwrap_or_else(|| {
            std::env::var("VIBEGRAPH_CONFIG_SHARE_CHANNEL_TERMS")
                .map(|n| n.parse().expect("a channel-term count"))
                .unwrap_or(channels)
        });
        let totals = vec![zero_share; share_count];
        let pair_refs: Vec<&[Vec<ChannelId>]> = pairs.iter().map(Vec::as_slice).collect();

        // A profiler started with its instrumentation off is switched on here,
        // after the setup and before the phase.
        eprintln!("configurations phase: starting");
        if let Ok(pause) = std::env::var("VIBEGRAPH_CONFIG_SHARE_PAUSE_S") {
            let pause = pause.parse().expect("a pause in seconds");
            std::thread::sleep(std::time::Duration::from_secs(pause));
        }
        let clock = Instant::now();
        let (shares, members) = hadronic_from_pairs(
            &sets,
            &groups,
            &pair_refs,
            &model,
            channel_terms,
            &totals,
            1.0,
        )
        .unwrap();
        let wall = clock.elapsed().as_secs_f64();
        assert_eq!(shares.len(), share_count);
        assert_eq!(members.len(), channels);
        eprintln!(
            "configurations phase: {wall:.3} s over {} flavour groups, {channels} (group, \
             channel) pairs, {} channel terms, {share_count} shares",
            groups.iter().map(|p| p.groups().len()).sum::<usize>(),
            channel_terms
        );
    }
}

#[cfg(test)]
mod share_window_tests {
    use super::summed;
    use crate::budget::{integrate_channels, BlockAllocation, Budget, StopSignal};
    use crate::hadronic::{ChannelIntegration, ShareResult};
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

    fn run(declare: bool, width: LaneWidth) -> (Vec<ChannelIntegration>, Vec<ShareResult>) {
        let (per_channel, _, report) = integrate_channels(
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
        (per_channel, report.shares)
    }

    /// Relative tolerance of a part's shares summed against its channels'
    /// terms: each point's shares add to its value to rounding, so the two
    /// differ only by the order the same terms are added in.
    const PART_REL: f64 = 1e-12;

    /// The run's shares, summed over every channel as blocks close, account for
    /// every channel's term: a part's shares add up to the sum of its channels'
    /// own terms, which the channels combine apart from the shares. A fold that
    /// dropped or doubled one channel's blocks, or wrote them into another
    /// part's shares, moves a part's sum by that channel's whole term. Declaring
    /// the windows changes no bit: a share outside a channel's window is `+0.0`
    /// at every point it draws, so the whole split folds the same sums. What
    /// this cannot see is an error that keeps each part's total, such as two of
    /// a part's shares exchanged; `ShareFold`'s own test pins each share.
    #[test]
    fn folded_shares_account_for_every_channels_term_and_ignore_windows() {
        for width in [LaneWidth::One, LaneWidth::Four] {
            let (windowed, shares) = run(true, width);
            let (dense, dense_shares) = run(false, width);
            assert_eq!(shares.len(), 5);
            for (j, (w, d)) in windowed.iter().zip(&dense).enumerate() {
                assert_eq!(
                    format!("{:?} {:?}", w.result, w.kept),
                    format!("{:?} {:?}", d.result, d.kept),
                    "channel {j}: its own term moved"
                );
            }
            for (part, channels) in [(0..2, 0..2), (2..5, 2..4)] {
                let from_shares: f64 = part.clone().map(|k| summed(&shares, k, 1.0).0).sum();
                let from_channels: f64 = windowed[channels].iter().map(|c| c.result.integral).sum();
                assert!(from_channels > 0.0, "{width:?}: part {part:?} is empty");
                assert!(
                    (from_shares - from_channels).abs() <= PART_REL * from_channels,
                    "{width:?}: part {part:?}: shares {from_shares:e}, channels {from_channels:e}"
                );
            }
            for k in 0..5 {
                let (a, ea) = summed(&shares, k, 1.0);
                let (b, eb) = summed(&dense_shares, k, 1.0);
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

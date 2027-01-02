//! The event scale of a colour sextet decaying to four legs, against MadEvent,
//! one event at a time.
//!
//! `sextet_scale_events_reference.json` (`pixi run generate-sextet-scale-events`)
//! holds one MadEvent run of `ut ut > s6 > ut zt ut zt` made twice. As MadGraph
//! writes a grouped process, its first `setclscales` call, the one that sets the
//! scales, reads the phase-space point before the channel's permutation of
//! identical legs, while the matrix element and the event record read it after.
//! The second run hands that call the record's momenta.
//!
//! The clustering here is always given the record's momenta. It gives the second
//! run's scale on every event, and the first run's wherever the permutation is the
//! identity and MadEvent's on-shell flags are the event's own. Given the legs in
//! the order MadGraph's first call read them, it gives the first run's scale too.
//!
//! What this cannot see: the scales are read off merges of colour lines, so a
//! clustering that took another path to the same last merge agrees; and with no
//! densities the two factorisation scales are never used, only compared.

use serde::Deserialize;
use std::path::Path;
use vibegraph::coupling::cluster::configs::{derive_channels, DerivedChannels};
use vibegraph::coupling::cluster::graph::ColorTable;
use vibegraph::coupling::scales::{ClusterInput, ScaleChoice, ScaleEvent};
use vibegraph::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
use vibegraph::runcard::RunCard;
use vibegraph::ufo::{EvaluatedModel, UFOModel};

#[derive(Deserialize)]
struct Reference {
    counts: Counts,
    events: Vec<Event>,
}

/// How MadEvent's whole sample divides.
#[derive(Deserialize)]
struct Counts {
    events: usize,
    permuted: usize,
    moved: usize,
    stale: usize,
}

#[derive(Deserialize)]
struct Event {
    /// The integration channel's propagators, each the legs on one side of it (the
    /// lower bit mask, beams first) and its PDG code's magnitude.
    channel: Vec<(u32, i64)>,
    /// The legs the matrix element reads, beams first.
    momenta: [[f64; 4]; 6],
    /// The leg of `momenta` MadGraph's first call has in each place.
    first_call: [usize; 6],
    /// `μR`, `μF1`, `μF2` of the run as MadGraph writes it.
    stock: [f64; 3],
    /// The same where the first call reads `momenta`.
    corrected: [f64; 3],
    /// Whether MadEvent's first call had another point's on-shell flags.
    stale: bool,
}

struct Clustering {
    choice: ScaleChoice,
    channels: DerivedChannels,
    colors: ColorTable,
}

impl Clustering {
    fn new(root: &Path) -> Self {
        let model =
            UFOModel::load(&root.join("ufo/vibegraph_toy_diquark_UFO"), None).expect("the toy");
        let evaluated = EvaluatedModel::from_model(model.clone());
        let card = parse_proc_card(
            "generate ut ut > s6 > ut zt ut zt\n",
            &ParsingOptions::default(),
        )
        .expect("proc card");
        let sets = generate_from_proc_card(&card, &model).expect("diagrams");
        let set = sets.iter().find(|s| !s.diagrams.is_empty()).expect("a set");
        let externals: Vec<_> = set
            .particles_in
            .iter()
            .chain(&set.particles_out)
            .map(|name| model.particle_id(name).expect("an external"))
            .collect();
        let channels = derive_channels(&set.diagrams, &externals, 2, &model, &evaluated)
            .expect("channel forests");
        let run = RunCard::parse(
            "0 = lpp1\n0 = lpp2\n450.0 = ebeam1\n450.0 = ebeam2\n-1 = dynamical_scale_choice\n",
        )
        .expect("run card");
        Self {
            choice: ScaleChoice::from_run_card(&run).expect("the clustered scale"),
            channels,
            colors: ColorTable::new(
                model
                    .particles
                    .values()
                    .map(|p| (p.pdg_code, p.color))
                    .collect::<Vec<(i64, i32)>>(),
                4,
            ),
        }
    }

    /// The channel, from 1, whose propagators are `channel`. MadGraph numbers its
    /// channels in its own order.
    fn config(&self, channel: &[(u32, i64)]) -> usize {
        let configs = &self.channels.set.configs;
        let at = configs.iter().position(|config| {
            let mut lines: Vec<(u32, i64)> = config
                .lines
                .iter()
                .filter_map(|line| {
                    let legs = config.mask(line.index).expect("a tree");
                    let legs = legs.min(0b11_1111 - legs);
                    let pdg = line.tprid.abs().max(line.sprop[0].abs());
                    (legs.count_ones() > 1).then_some((legs, pdg))
                })
                .collect();
            lines.sort_unstable();
            lines == channel
        });
        at.expect("one of the process's channels") + 1
    }

    fn scales(&self, config: usize, legs: [[f64; 4]; 6]) -> [f64; 3] {
        let scales = self
            .choice
            .cluster_scales(
                &ScaleEvent {
                    incoming: [legs[0], legs[1]],
                    outgoing: &legs[2..],
                },
                &ClusterInput {
                    set: &self.channels.set,
                    colors: &self.colors,
                    this_config: config,
                    iproc: 1,
                    tables: None,
                },
            )
            .expect("a scale");
        [scales.mu_r, scales.mu_f[0], scales.mu_f[1]]
    }
}

fn agree(a: [f64; 3], b: [f64; 3]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a / b - 1.0).abs() < 1e-9)
}

#[test]
fn a_sextet_event_s_scale_is_madevent_s_on_the_record_s_momenta() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../validation");
    let path = root.join("madgraph/sextet_scale_events_reference.json");
    let reference: Reference =
        serde_json::from_str(&std::fs::read_to_string(path).expect("the reference"))
            .expect("its format");
    let clustering = Clustering::new(&root);

    let (mut off, mut moved, mut permuted) = (Vec::new(), 0, 0);
    let (mut unexplained, mut stale, mut stale_off) = (Vec::new(), 0, 0);
    for (i, event) in reference.events.iter().enumerate() {
        let config = clustering.config(&event.channel);
        let record = clustering.scales(config, event.momenta);
        if !agree(record, event.corrected) {
            off.push((i, record, event.corrected));
        }
        moved += usize::from(!agree(event.stock, event.corrected));
        permuted += usize::from(event.first_call != [0, 1, 2, 3, 4, 5]);
        let as_called = clustering.scales(config, event.first_call.map(|l| event.momenta[l]));
        let explained = agree(as_called, event.stock);
        if event.stale {
            stale += 1;
            stale_off += usize::from(!explained);
        } else if !explained {
            unexplained.push((i, as_called, event.stock));
        }
    }
    println!(
        "{} events, {permuted} permuted, the correction moves {moved}; {stale} with stale flags, \
         {stale_off} of them at a scale the legs as called do not give",
        reference.events.len()
    );
    let Counts {
        events,
        permuted,
        moved,
        stale,
    } = reference.counts;
    println!(
        "MadEvent's whole sample: {events} events, {permuted} permuted, {stale} with stale flags, \
         {moved} at another scale than the corrected run's"
    );
    assert!(off.is_empty(), "{} events differ: {off:?}", off.len());
    assert!(
        unexplained.is_empty(),
        "{} stock scales are not the first call's: {unexplained:?}",
        unexplained.len()
    );
    assert!(stale_off > 0, "no event shows what the stale flags do");
}

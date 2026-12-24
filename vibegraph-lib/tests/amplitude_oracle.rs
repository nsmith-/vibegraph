//! The amplitude gate: vibegraph against MadGraph's own matrix elements at the
//! finest linear level MadGraph exposes, over committed per-process tables.
//!
//! # What is compared
//!
//! Each table (`validation/madgraph/amplitudes/<key>.json`) carries two labelled
//! sets of phase-space points — MadGraph's own banked events, projected exactly
//! on shell, and the fixed RAMBO grid that covers the off-peak corners an event
//! sample under-populates — with MadGraph's values at each:
//!
//! 1. `|M|²` summed over helicities and colour, at every point.
//! 2. `AMP(1:NGRAPHS)` per helicity, at a few points of each set.
//! 3. `JAMP(1:NCOLOR)` per helicity, at the same points.
//! 4. Which `AMP()` entries each `AMP2()` accumulator of the generated
//!    `matrix1.f` sums — MadGraph's integration configurations.
//!
//! and the param card MadGraph evaluated with, so both sides use the same
//! rounded masses, SM inputs and widths and the comparison is not limited by a
//! seven-significant-figure transcription.
//!
//! # Why each level is here
//!
//! `|M|²` is one real number per point: it cannot see a relative sign or phase
//! between two diagrams whose interference is small at the sampled points, a
//! permutation of the helicity assignment that leaves the sum invariant, a
//! per-diagram error compensated by a colour coefficient, or anything at all
//! about the individual colour flows — which is what `JAMP2` selects events
//! from. The per-diagram and per-flow comparisons close those blind spots, and
//! the points they run at are few because one global constant fitted over every
//! (point, helicity, diagram) entry is already a heavily over-determined fit.
//!
//! What is asserted at the linear level, per process:
//!
//! - The helicity-combination set is MadGraph's own `NHEL` table, and (where the
//!   per-diagram table is banked) the diagram count is `NGRAPHS`.
//! - A **single** complex constant `G`, fitted once per process over every
//!   entry, satisfies `A_i^vg = G · c_j · AMP_j^mg` for the diagrams *and*
//!   `J_f^vg = G · JAMP_f^mg` for the flows. One constant for both is what ties
//!   the diagram convention to the colour convention: vibegraph puts the
//!   annihilation/exchange sign in the diagram root and keeps colour
//!   coefficients of +1, MadGraph puts it in `c_i`, and only the product is
//!   observable.
//! - `|G| = 1` — a uniform rescaling is the one deviation the fit absorbs with
//!   zero residual, and it would rescale every `JAMP2` weight — and `Re G = 0`.
//!   The second half is a convention claim with teeth: vibegraph roots its
//!   diagrams with one factor of `i` MadGraph's `AMP()` leaves out, so the
//!   constant is `±i` and nothing else.
//! - Helicity combinations MadGraph's amplitude vanishes on are not stored; ours
//!   must vanish there too, which is what keeps the omission an assertion.
//! - `eval_jamp2` reproduces `Σ_hel |JAMP_f^mg|²` flow by flow — the colour-flow
//!   selection weight itself, against MadGraph rather than against our own JAMPs.
//! - The integration configurations are MadGraph's own: the same count, the same
//!   `AMP()` grouping, in the same order as its `AMP2()` accumulators — which is
//!   what makes a configuration index usable as an `ICOLAMP` column. `g g > g g`
//!   is where it bites: MadGraph writes no accumulator for the four-gluon contact
//!   diagram, so three of its six `AMP()`s carry no configuration at all.
//! - Each configuration's amplitude equals MadGraph's `AMP()` up to a **per-diagram
//!   unit phase**, fitted per configuration over every `(point, helicity)` entry.
//!   Per-diagram rather than global on purpose: MadGraph puts the relative sign
//!   between an annihilation and an exchange diagram into the colour coefficient
//!   `c_i` while vibegraph puts it into the diagram root, so the bare amplitudes
//!   differ by a sign that is a convention rather than an error. `|k| = 1` is
//!   exactly what makes `AMP2` (the modulus) agree, and it would fail for a
//!   diagram carrying a stray symmetry factor or coupling. `k / G` real is the
//!   rest: the per-diagram freedom is a sign and not a phase, so a configuration
//!   amplitude rotated against the process — which `AMP2` cannot see — fails.
//! - Each configuration amplitude against its diagram compiled on its own: the two
//!   differ by a sign, and the per-process sign pattern is banked in
//!   [`CONFIG_AMP_SIGNS`], so a change to either evaluator's sign conventions
//!   fails here although nothing downstream reads the sign.
//! - `eval_amp2` reproduces `Σ_hel |AMP_d^mg|²` configuration by configuration —
//!   the weight the per-event configuration draw uses, and through that
//!   configuration's `ICOLAMP` mask the colour flow an event is written with.
//! - The helicity-pruned evaluator (the production `eval_m2` configuration) is
//!   bit-for-bit against the unpruned one at every point.
//!
//! What is measured and reported, not asserted: the helicity-pruned evaluator's
//! `AMP2` against the unpruned one. Unlike the `|M|²` sum the two need not agree:
//! a combination is dropped when the coherent amplitude cancels, which does not
//! make the individual diagram amplitudes vanish, so the two sums can differ. The
//! difference is printed and written to the report row; only the unpruned `AMP2`
//! is compared with MadGraph's.
//!
//! # Known blind spots
//!
//! - A phase common to every diagram and flow is absorbed into `G` by
//!   construction. It is genuine convention freedom — MadGraph itself chooses
//!   the overall sign of `JAMP(1)` per colour structure — and `|M|²` cannot see
//!   it. Requiring `Re G = 0` narrows it to a sign but cannot remove it.
//! - The diagram pairing is banked in [`MG_DIAGRAM_ORDER`], not searched for.
//!   Two independent enumeration orders have no reason to agree, so a
//!   disagreement is recorded rather than re-derived per run: a reordering on
//!   either side then fails here instead of being silently re-matched.
//! - For `g g > g g`, flows related by trace reversal carry identical JAMPs
//!   (`J₁ = J₆`, `J₂ = J₄`, `J₃ = J₅`, an exact consequence of the four-gluon
//!   amplitude being real-coefficient in the trace basis), so swapping such a
//!   pair is invisible here, to `JAMP2` and to `|M|²`. It is not invisible to
//!   `color_flow_tags_oracle`, which compares the two orientations' colour-line
//!   endpoints against `leshouche.inc`.
//! - The CF matrix itself is not re-derived here; `color_cf_oracle` pins it
//!   against every generated `DATA CF` block.
//! - A row in `common::mg_graphs::ROUNDED_COUPLING_GRAPHS` carries graphs whose
//!   MadGraph value is built on a coupling MadGraph's Fortran writes from a
//!   seven-digit literal. Those graphs, named there and paired with this side's
//!   diagrams through [`MG_DIAGRAM_ORDER`], are compared at the registered modulus
//!   deviation: their share of this side's amplitude is divided by `1 + deviation`
//!   before `|M|²`, the flows and `JAMP2` are compared ([`Rounded`]). A uniform
//!   error of that size on exactly those diagrams cannot be seen, and nothing here
//!   checks the list against MadGraph graph by graph: the row's standalone table
//!   (`standalone_jamps`) is where each listed graph's modulus is measured.
//! - A row named in [`KNOWN_LINEAR_DISAGREEMENT`] is measured but not enforced: its
//!   comparison runs and is reported, and only its verdict is downgraded. Nothing
//!   that row would otherwise pin is pinned while it is listed.

mod common;

use libtest_mimic::{Arguments, Failed, Trial};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use common::mg_graphs;
use common::report::{AmplitudesRow, Stopwatch};

use vibegraph::diagrams::DiagramSet;
use vibegraph::helas::eval::{config_groups, AmplitudeEvaluator, BoundAmplitude};
use vibegraph::helas::repr::C;
use vibegraph::helas::LorentzVector;
use vibegraph::ufo::slha::ParamCard;
use vibegraph::ufo::EvaluatedModel;

/// Relative tolerance on `|M|²` at the fixed-grid points.
///
/// Both sides evaluate the same HELAS kernels in f64 from the same param card,
/// so the difference is accumulated rounding over the diagram sum; the suite max
/// is 5.4e-13 (`ee_to_mumu_tata_qcd0`) and most processes sit at 1e-15..1e-13.
/// The margin rides above that so genuine regressions fail while benign
/// reassociation (fused kernels, balanced sums) passes.
const GRID_REL_TOL: f64 = 1e-12;

/// Relative tolerance on `|M|²` at the projected event points.
///
/// Measured, not assumed: 17 of the 19 tables agree to 6e-14 or better on their
/// event points, at the same scale as their grid points — which is what the
/// on-shell projection is for, since an unprojected event point disagrees at
/// ~1e-10 where the two sides evaluate different gauge-dependent parts of an
/// off-shell configuration.
const EVENT_REL_TOL: f64 = 1e-12;

/// How many times a point's own one-ulp sensitivity a `|M|²` deviation may
/// reach before it stops being that point's conditioning.
///
/// A handful of banked events sit on a narrow resonance, where the propagator's
/// `s - M² + iMΓ` is a difference of large numbers and the last bits of `s`
/// are amplified. There a fixed relative tolerance is measuring the phase-space
/// point rather than the code, so the bound each point is judged against is the
/// larger of [`EVENT_REL_TOL`] and this multiple of what one ulp on one momentum
/// component does to `|M|²` at that point ([`ulp_sensitivity`]).
///
/// Measured over the whole suite: 347 points deviate by more than 1e-14, and of
/// the 31 whose sensitivity exceeds 1e-13 all but two have a deviation *below*
/// their own sensitivity (worst ratio 0.35). The two exceptions are
/// `u u~ > c c~ e+ e- mu+ mu-` event points 3 and 12, the only two points in the
/// suite whose four-lepton invariant mass sits on the Higgs pole — 125.000494
/// and 124.980225 GeV against `Γ_h = 6.4 MeV` — at ratios 2.00 and 3.51. Ten
/// leaves 2.85x headroom on the worst of those while leaving every
/// well-conditioned point judged at `EVENT_REL_TOL`, since their sensitivities
/// are 1e-13 and below.
///
/// What this cannot see: a defect whose size scales with the point's own
/// conditioning. The two points above are read at the linear level instead —
/// their process is `NCOLOR = 1`, so `|M|²` is a sum of positive per-helicity
/// `|JAMP|²` with no cancellation, and the per-flow comparison over the banked
/// helicities holds at 1.5e-14.
const ULP_BUDGET: f64 = 10.0;

/// Relative tolerance on the element-wise per-diagram and per-flow comparisons,
/// normalised to the largest reference entry in the process.
const LINEAR_REL_TOL: f64 = 1e-12;

/// Relative tolerance on the per-configuration `AMP2` comparison, normalised to
/// the largest `AMP2` of the point. Same accumulated-rounding scale as the JAMP2
/// diagonal (a sum of squared moduli over helicities), so it rides at the same
/// margin.
const AMP2_REL_TOL: f64 = 1e-12;

/// Processes where MadGraph's own export merges several diagrams into one
/// integration configuration, so its `AMP2` grouping is coarser than one
/// configuration per non-contact diagram.
///
/// That merge is `get_amp2_lines`' `config_map` branch: diagrams MadGraph's channel
/// mapping calls the same topology are summed *coherently* into one accumulator,
/// `|Σ AMP|²`. Which diagrams those are is derived rather than banked —
/// [`config_groups`] is `IdentifyConfigTag` — and this list is the reading of *why*
/// each row merges, checked both ways against that derivation: a listed row whose
/// derived partition turns out to be one group per diagram fails here, and an
/// unlisted row that merges fails too.
///
/// A merged accumulator is one integration channel on both sides, so the reason a
/// row is listed is also the reason its channel set is coarser than its diagram
/// count.
const KNOWN_CONFIG_MERGE: &[(&str, &str)] = &[
    (
        "ee_to_ee",
        "the two t-channel diagrams (photon and Z exchange) share a configuration; \
         the process is colourless, so its single all-admitting ICOLAMP row makes \
         the configuration label unobservable in an event",
    ),
    (
        "ud_to_epemud_qcd0",
        "MadGraph writes 21 accumulators over the 35 diagrams: the four neutral-current \
         diagrams that differ only in which of γ/Z carries each of two rungs share one, \
         and eight further pairs differing only in the boson on one rung share one each",
    ),
    (
        "ll_to_qqx_toy_yukawa",
        "the toy model's scalar carries an `Identity` and a `Gamma5` bilinear on the \
         same two vertices, so the four combinations of them across one s-channel \
         scalar are one topology to the channel mapping and one accumulator: [1, 4] \
         over the vector exchange and the four scalar ones. It is the row the merge \
         rule was read for — no Standard-Model process puts two interactions between \
         the same three particles",
    ),
    (
        "bbx_to_h_identity",
        "2 -> 1: no diagram of this process has an internal line, so MadGraph's channel \
         mapping has no propagator to key a configuration on and writes a single \
         accumulator over every graph — `AMP2(1) = |AMP(1) + AMP(2)|²` here — under a \
         fake channel id. Ours are one per diagram, which is finer",
    ),
    (
        "gg_to_h_cpeven",
        "2 -> 1, as `bbx_to_h_identity`: one accumulator, `|AMP(1) + AMP(2)|²`, over \
         the two graphs",
    ),
    (
        "gg_to_h_cpodd",
        "2 -> 1, as `bbx_to_h_identity`: one accumulator, `|AMP(1) + AMP(2) + AMP(3)|²`, \
         over the three graphs",
    ),
    (
        "ee_to_ttx_dipole",
        "one accumulator per s-channel boson: the SM current and the four dipole \
         structures on the photon line are one topology to MadGraph's channel mapping, \
         and likewise on the Z line, so its two accumulators cover our ten diagrams",
    ),
    (
        "ee_to_wpwm_cw",
        "one accumulator per topology: the SM `VVV5` triple-gauge vertex and O_W's \
         `VVV7`/`VVV8` sit on the same photon line, and again on the Z line, so \
         MadGraph writes [3, 3, 1] over our seven diagrams",
    ),
    (
        "ee_to_zh_smeft",
        "one accumulator per s-channel boson: the SM `VVS1` vertex and the derivative \
         `VVS4..7` structures share the photon line and the Z line, so MadGraph writes \
         [6, 8] over our fourteen diagrams",
    ),
    (
        "gg_to_gg_cg",
        "one accumulator per topology per exchanged particle: in each channel the five \
         gluon-exchange diagrams (the SM `VVV5` vertex against O_G's `VVV7` and \
         O_Gtil's `VVV8` at either end) share one and the SMHLOOP Higgs exchange has \
         its own, giving [5, 1] three times over our eighteen configuration-carrying \
         diagrams",
    ),
    (
        "wpwm_to_wpwmz_cw",
        "as `ee_to_wpwm_cw` at five legs: the SM and O_W gauge structures on one \
         topology share an accumulator, so MadGraph writes 21 of them over our \
         configuration-carrying diagrams",
    ),
    (
        "ee_to_mumu_4f",
        "one accumulator per s-channel boson: the photon line's three diagrams (the SM \
         current against the shifted ones) share one and the Z line's five share one, \
         so MadGraph writes [3, 5] over our eight configuration-carrying diagrams. The \
         three four-fermion contacts carry no accumulator on either side",
    ),
    (
        "ee_to_ttx_smeft",
        "as `ee_to_mumu_4f` and `ee_to_ttx_dipole` together: MadGraph writes [11, 20] \
         over our thirty-one configuration-carrying diagrams, one accumulator for the \
         photon line and one for the Z line, each covering the SM current, the coupling \
         shifts and the dipole structures at either end",
    ),
    (
        "ll_to_qqx_toy_dipole",
        "one accumulator per s-channel boson, as `ee_to_ttx_dipole`: the plain gauge \
         coupling and the literal-`Sigma` dipole sit on the same `vt` line, one \
         topology to MadGraph's channel mapping, so its single accumulator covers our \
         two diagrams",
    ),
];

/// Rows whose configuration partition cannot be compared against MadGraph's,
/// because nothing pairs the two diagram enumerations.
///
/// The comparison below reads MadGraph's own graph indices, so it needs the
/// pairing [`MG_DIAGRAM_ORDER`] banks. Where a row banks per-diagram amplitudes
/// that pairing is *measured* — over-determined by every helicity at every
/// point under one constant — but a row that banks none has nothing to measure
/// one against, and a pairing chosen to make this one check agree would be
/// fitted to the only check that reads it. So both partitions are printed and
/// the rest of the row's comparison runs: `|M|²`, the per-flow JAMPs and JAMP2
/// need no pairing at all, and the cell reports the deviation it measures
/// instead of reporting nothing.
///
/// A pairing measured on a standalone table that numbers its graphs as the row's
/// MadEvent export does is measured too, and needs no entry here.
///
/// Two-way: a listed row that starts banking per-diagram amplitudes fails here.
/// At that point the pairing is derivable, and an exemption that outlives the
/// reason for it is how a gate stops covering what it claims to.
const KNOWN_CONFIG_PAIRING_UNAVAILABLE: &[(&str, &str)] = &[];

/// Processes whose linear-level comparison is known to disagree with MadGraph, with the
/// finding that keeps them out of the gate.
///
/// A listed row is still evaluated in full — the comparison runs on every commit and its
/// worst deviation is written to the report as an `info` cell — but the failure is
/// recorded rather than raised. That is the "keep a known-wrong informational comparison
/// running" rule: the alternative, leaving the reference table uncommitted until the
/// defect is fixed, is what let one sit behind a cross section instead of being visible
/// at the level it actually lives at.
///
/// Two-way: a listed row that starts agreeing fails here, so the exemption cannot outlive
/// the defect it names.
const KNOWN_LINEAR_DISAGREEMENT: &[(&str, &str)] = &[];

/// Whether a row's cell is enforced or only reported, from
/// `validation/manifest.toml`'s own `categories.amplitudes.mode`.
///
/// [`KNOWN_LINEAR_DISAGREEMENT`] and this answer different questions: that list
/// names a row whose comparison runs and disagrees at a level this gate
/// understands, while a manifest `info` cell is any row the manifest declares
/// reported rather than enforced, whatever the measurement finds — including a
/// row whose comparison cannot start, which is measured as the failure it is.
fn declared_mode(key: &str) -> &'static str {
    static MODES: std::sync::OnceLock<std::collections::BTreeMap<String, String>> =
        std::sync::OnceLock::new();
    let modes = MODES.get_or_init(|| common::manifest::category_modes("amplitudes"));
    match modes.get(key).map(String::as_str) {
        Some("info") => "info",
        _ => "gate",
    }
}

/// MadGraph graph index of each vibegraph diagram, for processes whose two
/// enumeration orders differ. Absent processes pair by the identity.
///
/// Nothing derives one order from the other, so a disagreement is data. The
/// pairing is massively over-determined by what it has to reproduce (every
/// helicity, every point, one constant), so banking it is not fitting it.
const MG_DIAGRAM_ORDER: &[(&str, &[usize])] = &[
    ("ee_to_tatah", &[3, 4, 1, 2, 0]),
    ("ee_to_mumua", &[2, 3, 0, 1, 4, 5, 6, 7]),
    (
        "ee_to_mumu_tata_qcd0",
        &[
            9, 11, 13, 15, 10, 12, 14, 16, 0, 2, 4, 6, 1, 3, 5, 7, 8, 17, 19, 21, 23, 18, 22, 20,
            24,
        ],
    ),
    // MadGraph lists a vertex's Lorentz structures in the reverse of our order, so a
    // row whose SMEFT structures sit on the same topology as the Standard Model's
    // pairs by reversing each topology's block.
    ("ee_to_wpwm_cw", &[2, 1, 0, 5, 4, 3, 6]),
    ("ee_to_ttx_dipole", &[0, 2, 1, 4, 3, 5, 7, 6, 9, 8]),
    // Not a permutation, for the reason `gg_to_gg_cg` carries below: MadGraph writes
    // the four-gluon contact as its three colour-ordered amplitudes, `AMP(1..3)` over
    // one graph, so this row's 4 diagrams face 6 `AMP()`. The contact entry names the
    // first amplitude of its group; the three gluon exchanges follow it.
    ("gg_to_gg", &[0, 3, 4, 5]),
    // Not a permutation: MadGraph writes the three four-gluon contacts as their
    // three colour-ordered amplitudes each, nine `AMP()` over three diagrams, so
    // this row's 21 diagrams face 27 graphs. Only the eighteen
    // configuration-carrying diagrams are read here (the contact entries name the
    // first amplitude of their diagram's group: ours 0 is MadGraph's Standard-Model
    // contact, 1 its O_G contact, 2 its O_Gtil contact).
    (
        "gg_to_gg_cg",
        &[
            6, 3, 0, 13, 12, 11, 10, 9, 14, 19, 18, 17, 16, 15, 20, 25, 24, 23, 22, 21, 26,
        ],
    ),
    (
        "ee_to_zh_smeft",
        &[0, 1, 2, 3, 4, 5, 7, 6, 8, 10, 9, 11, 12, 13],
    ),
    // The three four-fermion contacts are three split interactions of one UFO vertex,
    // and the two loaders enumerate a vertex's couplings differently: this side walks
    // them in `(color, lorentz)` key order, MadGraph in the UFO file's dict order. The
    // vertex writes `cll` first, which the card zeroes, so MadGraph's surviving three
    // start at `cll1` where ours start at `cle`. The eight s-channel diagrams pair by
    // the identity.
    ("ee_to_mumu_4f", &[1, 2, 0, 3, 4, 5, 6, 7, 8, 9, 10]),
    // Both reorderings at once: the five four-fermion contacts are split interactions
    // of two UFO vertices whose couplings the two loaders walk in different orders (as
    // `ee_to_mumu_4f`), and each s-channel boson's block lists the SM current before
    // the dipole structures on one side and after them on the other (as
    // `ee_to_ttx_dipole`), which is the two transpositions among the s-channel diagrams.
    (
        "ee_to_ttx_smeft",
        &[
            1, 2, 3, 0, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 18, 17, 19, 20, 21, 22, 23,
            24, 25, 26, 27, 29, 28, 30, 31, 32, 33, 34, 35,
        ],
    ),
    (
        "ud_to_epemud_qcd0",
        &[
            8, 10, 12, 14, 0, 2, 4, 6, 1, 3, 5, 7, 9, 11, 13, 15, 19, 21, 16, 20, 22, 17, 18, 23,
            25, 27, 29, 31, 33, 28, 32, 30, 34, 24, 26,
        ],
    ),
    // 222 graphs, so this row's table banks no `AMP()`. The pairing is measured per
    // graph on the standalone table of the same process instead, whose `AMP()`
    // numbering is this export's (the amplitude-closing calls are the same lines),
    // and it is what the configuration partition and the rounded-coupling graphs
    // are read through here.
    ("wpwm_to_wpwmz_cw", mg_graphs::WPWM_TO_WPWMZ_CW_GRAPHS),
];

/// A row's registered rounded-coupling graphs as this side's diagrams: per coupling,
/// one evaluator over the diagrams its graphs pair with, and `1 − 1/(1 + deviation)`,
/// the share of their amplitude this side carries above MadGraph's rounded value.
///
/// What it reaches: `|M|²` at every point, the flows and `JAMP2`, each compared
/// with this side's amplitude less that share. A row that also banks `AMP()` would
/// need its diagram and configuration levels corrected the same way, and a
/// multi-flow row its correction per flow; both are refused rather than compared
/// uncorrected.
struct Rounded {
    parts: Vec<(AmplitudeEvaluator, f64)>,
}

impl Rounded {
    fn for_row(
        table: &Table,
        set: &DiagramSet,
        model: &vibegraph::ufo::UFOModel,
        order: &[usize],
        banks_amps: bool,
    ) -> Result<Self, Failed> {
        let name = table.key.as_str();
        let registered = mg_graphs::rounded_couplings(name);
        if registered.is_empty() {
            return Ok(Rounded { parts: Vec::new() });
        }
        if table.n_flows != 1 || banks_amps {
            return Err(format!(
                "[{name}] registers rounded-coupling graphs, which this gate corrects on a \
                 single-flow row that banks no AMP() only"
            )
            .into());
        }
        let is_permutation = order.len() == set.diagrams.len()
            && order.len() == table.n_graphs
            && order.iter().collect::<BTreeSet<_>>().len() == order.len()
            && order.iter().all(|&k| k < table.n_graphs);
        if !is_permutation {
            return Err(format!(
                "[{name}] its rounded-coupling graphs are read through MG_DIAGRAM_ORDER, \
                 which is not a permutation of its {} graphs",
                table.n_graphs
            )
            .into());
        }
        let couplings = read_coupling_table(name)?;
        let mut parts = Vec::new();
        for r in registered {
            if let Some((python, fortran)) = &couplings {
                let (Some(py), Some(ft)) = (python.get(r.coupling), fortran.get(r.coupling)) else {
                    return Err(format!(
                        "[{name}] the row's coupling table does not carry {} in both its \
                         Python and its Fortran column",
                        r.coupling
                    )
                    .into());
                };
                let recorded = py.norm() / ft.norm() - 1.0;
                if (recorded - r.deviation).abs() > 1e-13 {
                    return Err(format!(
                        "[{name}] {} is registered at {:e} and the coupling table's Python \
                         over Fortran reads {recorded:e}",
                        r.coupling, r.deviation
                    )
                    .into());
                }
            }
            let diagrams: Vec<_> = (0..set.diagrams.len())
                .filter(|&d| r.graphs.contains(&order[d]))
                .collect();
            println!(
                "  [{name}] {} on MadGraph AMP{:?} = our diagrams {diagrams:?}, compared at \
                 |ours| / |MadGraph| - 1 = {:e}",
                r.coupling,
                r.graphs.iter().map(|k| k + 1).collect::<Vec<_>>(),
                r.deviation
            );
            let subset = DiagramSet {
                particles_in: set.particles_in.clone(),
                particles_out: set.particles_out.clone(),
                polarizations: set.polarizations.clone(),
                diagrams: diagrams.iter().map(|&d| set.diagrams[d].clone()).collect(),
                mirrored: set.mirrored,
                squared_orders: set.squared_orders.clone(),
                madgraph_symmetry: set.madgraph_symmetry,
            };
            parts.push((
                AmplitudeEvaluator::compile(&subset, model)?,
                r.deviation / (1.0 + r.deviation),
            ));
        }
        Ok(Rounded { parts })
    }

    fn bind<'a>(&'a self, evaluated: &EvaluatedModel) -> Vec<(BoundAmplitude<'a, f64>, f64)> {
        self.parts
            .iter()
            .map(|(e, share)| (BoundAmplitude::<f64>::bind(e, evaluated), *share))
            .collect()
    }
}

/// The part of this side's one flow that MadGraph's rounded couplings do not
/// carry, at one (point, helicity): zero on a row with none registered.
fn rounding_excess(
    parts: &[(BoundAmplitude<f64>, f64)],
    momenta: &[LorentzVector<f64>],
    hel: &[i32],
) -> C<f64> {
    parts
        .iter()
        .map(|(b, share)| b.eval_amplitude(momenta, hel, &mut b.scratch_space()) * *share)
        .sum()
}

/// `Σ_hel |J − excess|² / Σ_hel |J|²` over every helicity combination at one point:
/// what a single-flow `|M|²` or `JAMP2` of this side is multiplied by to compare it
/// with MadGraph's rounded couplings. One on a row with none registered.
fn rounding_ratio(
    bound: &BoundAmplitude<f64>,
    parts: &[(BoundAmplitude<f64>, f64)],
    momenta: &[LorentzVector<f64>],
) -> f64 {
    if parts.is_empty() {
        return 1.0;
    }
    let mut scratch = bound.scratch_space();
    let (mut num, mut den) = (0.0f64, 0.0f64);
    for hel in bound.evaluator().helicities() {
        let j = bound.eval_amplitude(momenta, hel, &mut scratch);
        num += (j - rounding_excess(parts, momenta, hel)).norm_sqr();
        den += j.norm_sqr();
    }
    num / den
}

/// The Python and Fortran columns of the row's committed coupling table, where it
/// has one.
type CouplingColumns = (
    std::collections::BTreeMap<String, C<f64>>,
    std::collections::BTreeMap<String, C<f64>>,
);

fn read_coupling_table(name: &str) -> Result<Option<CouplingColumns>, Failed> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../validation/madgraph/couplings")
        .join(format!("{name}.json"));
    if !path.is_file() {
        return Ok(None);
    }
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let json: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("{e}"))?;
    let column = |field: &str| -> std::collections::BTreeMap<String, C<f64>> {
        json[field]
            .as_object()
            .map(|o| {
                o.iter()
                    .map(|(k, z)| {
                        let c = z.as_array().unwrap();
                        (
                            k.clone(),
                            C::new(c[0].as_f64().unwrap(), c[1].as_f64().unwrap()),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    Ok(Some((column("python"), column("fortran"))))
}

/// Rows whose table is generated from another row's compiled MadGraph module, so
/// the manifest gives them no `mg_amplitude` declaration of their own: the row key,
/// and the row that generates its table.
///
/// Such a table is banked for the process the row's own `.mg5` script generates,
/// and [`measure`] holds it to that string exactly in place of the `mg_amplitude`
/// one. Two-way, in [`coverage`]: every committed table without a declaration is
/// listed, and every listed row has a table and no declaration.
const BORROWED_TABLES: &[(&str, &str)] = &[("uux_to_mumu", "pp_to_ll_qcd0")];

/// The sign each configuration amplitude carries against its diagram compiled on its
/// own, `+` or `-` per configuration amplitude in the order `run_config_amps`
/// returns them, for every row whose per-diagram amplitudes are compared.
///
/// The single-diagram compile carries MadGraph's colour coefficient `c` for the
/// diagram and the configuration amplitude does not, so the second is `±1/|c|`
/// times the first — `±1` wherever `|c| = 1`, `±1/2` on the `g g > h` rows.
/// Measured, not derived: the ratio is exactly that at every banked point and
/// helicity, and its sign is uniform on most rows and not on all. Nothing reads
/// it downstream — `eval_amp2` is a modulus — so it is pinned as data, and a change
/// to either evaluator's sign conventions shows up here first. Two-way: a compared
/// row must be listed, and a listed row must be compared.
const CONFIG_AMP_SIGNS: &[(&str, &str)] = &[
    ("bbx_to_h_identity", "--"),
    ("bbx_to_tapta_ckm_no_b_mass", "++"),
    ("ddx_to_epemg", "++++"),
    ("ee_to_ee", "----"),
    ("ee_to_mumu", "--"),
    ("ee_to_mumu_4f", "--------"),
    ("ee_to_mumu_eml", "--"),
    ("ee_to_mumu_smlimit", "--"),
    ("ee_to_mumu_tata_qcd0", "-----------------++++++++"),
    ("ee_to_mumua", "++++----"),
    ("ee_to_tatah", "++++-"),
    ("ee_to_tlt", "++"),
    ("ee_to_ttx", "++"),
    ("ee_to_ttx_dipole", "++++++++++"),
    ("ee_to_ttx_smeft", "+++++++++++++++++++++++++++++++"),
    ("ee_to_ttx_smlimit", "++"),
    ("ee_to_wp0wm", "+++"),
    ("ee_to_wp0wmt", "+++"),
    ("ee_to_wpwm", "+++"),
    ("ee_to_z0h", "+"),
    ("ee_to_zh", "+"),
    ("ee_to_zh_smeft", "++++++++++++++"),
    ("gg_to_h_cpeven", "++"),
    ("gg_to_h_cpodd", "+++"),
    ("gu_to_epemu", "----"),
    ("gux_to_epemux", "----"),
    ("ll_to_qqx_toy_dipole", "++"),
    ("ll_to_qqx_toy_tensor", "+"),
    ("ll_to_qqx_toy_yukawa", "+----"),
    ("pp_to_ll_qcd0", "++"),
    ("tata_to_ttx_tensor4f", "++-"),
    ("ubx_to_epve_ckm_no_b_mass", "+"),
    ("uux_to_epemg", "++++"),
    ("uux_to_mumu", "++"),
    ("uux_to_ztg", "--"),
];

fn tables_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../validation/madgraph/amplitudes")
}

/// One phase-space point: which set it belongs to, the momenta both sides
/// evaluate at, MadGraph's `|M|²`, and — at a few points — its per-helicity
/// tables.
struct Point {
    set: String,
    momenta: Vec<LorentzVector<f64>>,
    m2: f64,
    detail: Option<Detail>,
}

/// MadGraph's per-helicity tables at one point, over the helicity combinations
/// its amplitude does not vanish on (indices into [`Table::helicities`]).
struct Detail {
    helicities: Vec<usize>,
    /// `jamps[row][flow]`
    jamps: Vec<Vec<C<f64>>>,
    /// `amps[row][graph]`, absent for the processes whose diagram count makes
    /// the table impractical to commit.
    amps: Option<Vec<Vec<C<f64>>>>,
}

struct Table {
    key: String,
    process: String,
    n_graphs: usize,
    n_flows: usize,
    flow_structures: Vec<String>,
    /// The colour coefficients of `JAMP(1) = Σ_i c_i AMP(i)`, single-flow only.
    coefficients: Option<Vec<C<f64>>>,
    /// The `AMP()` indices each `AMP2()` accumulator of MadGraph's generated
    /// `matrix1.f` sums, in its own configuration order.
    amp2_groups: Vec<Vec<usize>>,
    helicities: Vec<Vec<i32>>,
    param_card: String,
    points: Vec<Point>,
}

fn complex_list(v: &serde_json::Value) -> Vec<C<f64>> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|z| {
            let c = z.as_array().unwrap();
            C::new(c[0].as_f64().unwrap(), c[1].as_f64().unwrap())
        })
        .collect()
}

fn parse_table(json: &serde_json::Value) -> Table {
    let helicities = json["helicities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| {
            h.as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_i64().unwrap() as i32)
                .collect()
        })
        .collect();
    let points = json["points"]
        .as_array()
        .unwrap()
        .iter()
        .map(|pt| {
            let momenta = pt["momenta"]
                .as_array()
                .unwrap()
                .iter()
                .map(|m| {
                    let c: Vec<f64> = m
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|v| v.as_f64().unwrap())
                        .collect();
                    LorentzVector::new(c[0], c[1], c[2], c[3])
                })
                .collect();
            let detail = pt.get("detail").map(|d| Detail {
                helicities: d["helicities"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_u64().unwrap() as usize)
                    .collect(),
                jamps: d["jamps"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(complex_list)
                    .collect(),
                amps: d
                    .get("amps")
                    .map(|a| a.as_array().unwrap().iter().map(complex_list).collect()),
            });
            Point {
                set: pt["set"].as_str().unwrap().to_owned(),
                momenta,
                m2: pt["m2"].as_f64().unwrap(),
                detail,
            }
        })
        .collect();
    Table {
        key: json["key"].as_str().unwrap().to_owned(),
        process: json["process"].as_str().unwrap().to_owned(),
        n_graphs: json["n_graphs"].as_u64().unwrap() as usize,
        n_flows: json["n_flows"].as_u64().unwrap() as usize,
        flow_structures: json["flow_structures"]
            .as_array()
            .map(|a| a.iter().map(|s| s.as_str().unwrap().to_owned()).collect())
            .unwrap_or_default(),
        coefficients: json["jamp_coefficients"]
            .as_array()
            .map(|_| complex_list(&json["jamp_coefficients"])),
        amp2_groups: json["amp2_groups"]
            .as_array()
            .expect("the table banks MadGraph's AMP2 configuration grouping")
            .iter()
            .map(|g| {
                g.as_array()
                    .unwrap()
                    .iter()
                    .map(|i| i.as_u64().unwrap() as usize)
                    .collect()
            })
            .collect(),
        helicities,
        param_card: json["param_card"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| l.as_str().unwrap())
            .collect::<Vec<_>>()
            .join("\n"),
        points,
    }
}

/// How much a point's `|M|²` moves when one momentum component moves by one
/// unit in the last place, relative to `|M|²` itself.
///
/// This separates the two things a `|M|²` disagreement can mean. Two programs
/// summing the same diagrams in different orders differ in the last bits of the
/// momenta they feed each propagator; where the amplitude is well conditioned
/// that is invisible, and where it is not — a point sitting a few widths from a
/// narrow resonance, so that `s - M² + iMΓ` is a difference of large numbers —
/// it is amplified by the propagator. A deviation of the same size as this
/// number is the point's conditioning; one much larger is a real disagreement.
fn ulp_sensitivity(bound: &BoundAmplitude<f64>, momenta: &[LorentzVector<f64>]) -> f64 {
    let mut scratch = bound.scratch_space();
    let base = bound.eval_m2(momenta, &mut scratch);
    let mut worst = 0.0f64;
    for leg in 0..momenta.len() {
        let p = momenta[leg];
        for c in 0..4 {
            let mut components = [p.e(), p.px(), p.py(), p.pz()];
            components[c] = f64::from_bits(components[c].to_bits() + 1);
            let mut nudged: Vec<LorentzVector<f64>> = momenta.to_vec();
            nudged[leg] =
                LorentzVector::new(components[0], components[1], components[2], components[3]);
            let moved = bound.eval_m2(&nudged, &mut scratch);
            worst = worst.max((moved - base).abs() / base.abs().max(1e-300));
        }
    }
    worst
}

/// The largest of the per-set `|M|²` deviations, reported whether or not it
/// fails so the gate's own margin stays measurable.
struct M2Result {
    grid: f64,
    event: f64,
    /// Largest relative gap between the helicity-pruned and unpruned `AMP2`,
    /// over every point and configuration.
    amp2_pruned: f64,
    /// Points that exceeded the flat tolerance but stayed inside their own
    /// conditioning. Reported rather than dropped: a point that starts being
    /// carried by [`ULP_BUDGET`] is a change in what the gate is measuring.
    conditioned: Vec<String>,
    failures: Vec<String>,
}

fn compare_m2(
    table: &Table,
    bound: &BoundAmplitude<f64>,
    pruned: &BoundAmplitude<f64>,
    rounded: &[(BoundAmplitude<f64>, f64)],
) -> M2Result {
    let mut scratch = bound.scratch_space();
    let mut scratch_pruned = pruned.scratch_space();
    let mut result = M2Result {
        grid: 0.0,
        event: 0.0,
        amp2_pruned: 0.0,
        conditioned: Vec::new(),
        failures: Vec::new(),
    };
    let n_configs = bound.evaluator().n_configs();
    let (mut amp2, mut amp2_pruned) = (vec![0.0; n_configs], vec![0.0; n_configs]);
    for (i, pt) in table.points.iter().enumerate() {
        let raw = bound.eval_m2(&pt.momenta, &mut scratch);
        let ours = raw * rounding_ratio(bound, rounded, &pt.momenta);
        let rel = (ours - pt.m2).abs() / pt.m2.abs().max(1e-300);
        let (worst, tol) = if pt.set == "grid" {
            (&mut result.grid, GRID_REL_TOL)
        } else {
            (&mut result.event, EVENT_REL_TOL)
        };
        if rel > *worst {
            *worst = rel;
        }
        if rel > tol {
            // Only now, because it costs 4 x n_ext extra evaluations: how much
            // of this deviation is the point rather than the code.
            let sensitivity = ulp_sensitivity(bound, &pt.momenta);
            let budget = tol.max(ULP_BUDGET * sensitivity);
            let account = format!(
                "point {i} ({}): |M|² {ours:e} vs MadGraph {:e}, rel {rel:.3e}; one ulp on a \
                 momentum component moves |M|² by {sensitivity:.3e}, so the point's own \
                 conditioning carries {:.2}x of it",
                pt.set,
                pt.m2,
                rel / sensitivity.max(1e-300),
            );
            if rel > budget {
                result
                    .failures
                    .push(format!("{account} — over the {budget:.3e} budget"));
            } else {
                result.conditioned.push(account);
            }
        }
        // The same pruning against `AMP2`, which is a sum of *incoherent* moduli
        // and so has no reason a priori to be unmoved by dropping a combination
        // whose coherent amplitude cancels. Measured, not asserted.
        bound.eval_amp2(&pt.momenta, &mut scratch, &mut amp2);
        pruned.eval_amp2(&pt.momenta, &mut scratch_pruned, &mut amp2_pruned);
        let scale = amp2.iter().cloned().fold(0.0f64, f64::max).max(1e-300);
        for (a, b) in amp2.iter().zip(&amp2_pruned) {
            result.amp2_pruned = result.amp2_pruned.max((a - b).abs() / scale);
        }

        // The production configuration drops helicity combinations that provably
        // contribute below rounding, so it must not move the sum at all.
        let m2_pruned = pruned.eval_m2(&pt.momenta, &mut scratch_pruned);
        if m2_pruned.to_bits() != raw.to_bits() {
            result.failures.push(format!(
                "point {i} ({}): helicity-pruned eval_m2 diverged from unpruned, \
                 {m2_pruned:e} vs {raw:e}",
                pt.set
            ));
        }
    }
    result
}

/// Per-diagram breakdown printed when the element-wise comparison fails: each
/// vibegraph diagram's own best-fit constant with its residual under it, and the
/// normalised overlap against every MadGraph term. A constant that is unit and a
/// residual that is at rounding on every row means the diagrams are individually
/// right and only their relative weighting is wrong; a single off-diagonal
/// overlap of 1 names the diagram this one should have been paired with.
fn report_breakdown(name: &str, vg: &[Vec<C<f64>>], mg: &[Vec<C<f64>>], scale: f64) {
    let n = mg.first().map_or(0, Vec::len);
    eprintln!("[{name}] per-diagram breakdown (vibegraph row vs MadGraph term):");
    let mut best = Vec::with_capacity(n);
    for i in 0..n {
        let (mut num, mut den) = (C::new(0.0, 0.0), 0.0f64);
        for (row, ours) in mg.iter().zip(vg) {
            num += row[i].conj() * ours[i];
            den += row[i].norm_sqr();
        }
        let g = if den > 0.0 {
            num / den
        } else {
            C::new(0.0, 0.0)
        };
        let mut res = 0.0f64;
        let mut overlaps = String::new();
        let (mut top, mut top_at) = (0.0f64, 0usize);
        for j in 0..n {
            let (mut o, mut a, mut b) = (C::new(0.0, 0.0), 0.0f64, 0.0f64);
            for (row, ours) in mg.iter().zip(vg) {
                if j == i {
                    res = res.max((ours[i] - g * row[i]).norm() / scale);
                }
                o += row[j].conj() * ours[i];
                a += ours[i].norm_sqr();
                b += row[j].norm_sqr();
            }
            let overlap = o.norm() / (a * b).sqrt().max(1e-300);
            overlaps.push_str(&format!(" {overlap:.4}"));
            if overlap > top {
                top = overlap;
                top_at = j;
            }
        }
        best.push(top_at);
        eprintln!(
            "  diagram {i}: own constant |g|={:.6} arg={:+7.2}° residual={res:.2e} \
             | overlaps{overlaps}",
            g.norm(),
            g.arg().to_degrees()
        );
    }
    // A candidate pairing, not a fix: it only says which MadGraph term each row
    // looks most like. It becomes a pairing when it is a permutation *and*
    // reproduces every entry under one constant, which is what banking it in
    // MG_DIAGRAM_ORDER and re-running asserts.
    eprintln!("  strongest-overlap pairing: {best:?}");
}

/// The per-flow partial amplitudes at one (point, helicity).
///
/// A single-flow amplitude has no flow node to run — its one flow *is* the
/// coherent amplitude — so the two cases go through different entry points and
/// come back in the same shape.
fn flows(
    bound: &BoundAmplitude<f64>,
    n_flows: usize,
    momenta: &[LorentzVector<f64>],
    hel: &[i32],
    scratch: &mut vibegraph::helas::eval::ScratchSpace<f64>,
) -> Vec<C<f64>> {
    if n_flows == 1 {
        vec![bound.eval_amplitude(momenta, hel, scratch)]
    } else {
        bound.run_flows(momenta, hel, scratch)
    }
}

/// One row of the flattened linear comparison: what MadGraph says, what we say,
/// and where it came from.
struct Entry {
    mg: C<f64>,
    vg: C<f64>,
    what: String,
}

fn fit_constant(entries: &[Entry]) -> (C<f64>, f64) {
    let mut num = C::new(0.0, 0.0);
    let mut den = 0.0f64;
    let mut scale = 0.0f64;
    for e in entries {
        num += e.mg.conj() * e.vg;
        den += e.mg.norm_sqr();
        scale = scale.max(e.mg.norm());
    }
    (num / den, scale)
}

fn worst_deviation(entries: &[Entry], g: C<f64>, scale: f64) -> (f64, String) {
    let mut worst = 0.0f64;
    let mut what = String::new();
    for e in entries {
        let dev = (e.vg - g * e.mg).norm() / scale;
        if dev > worst {
            worst = dev;
            what = format!(
                "{}: vibegraph {:?} vs G·MadGraph {:?}",
                e.what,
                e.vg,
                g * e.mg
            );
        }
    }
    (worst, what)
}

/// The trial, and the report row it writes either way: a failure is a cell the
/// collator has to see as failed, not a cell that silently went missing.
fn run_trial(path: PathBuf) -> Result<(), Failed> {
    let clock = Stopwatch::start();
    let key = path.file_stem().unwrap().to_string_lossy().into_owned();
    let known = KNOWN_LINEAR_DISAGREEMENT
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, why)| *why);
    // A row the manifest declares informational is measured and reported, never
    // enforced — including when the measurement cannot start at all, as for a row
    // whose model writes a structure this crate has no primitive for. "Cannot
    // start" arrives as an `Err` from a loader or as a panic from deeper in — the
    // rooting refusing a structure it has no rule for — with equal legitimacy, so
    // an informational row runs under the panic-catching path and a gated one does
    // not.
    let informational = known.is_some() || declared_mode(&key) == "info";
    let manifest_info = declared_mode(&key) == "info";
    let outcome = if informational {
        common::catching_panics(|| {
            measure(path, true).map_err(|f| f.message().unwrap_or_default().to_string())
        })
        .map_err(Failed::from)
    } else {
        measure(path, false)
    };
    match (outcome, known) {
        (Ok(mut row), None) if manifest_info => {
            if row.note.is_none() {
                println!(
                    "  [{key}] the manifest declares this cell informational and it now \
                     agrees with MadGraph at every level — the cell is ready to be \
                     promoted to a gate"
                );
            }
            row.mode = "info";
            row.status = "info";
            row.duration_s = Some(clock.seconds());
            row.write();
            Ok(())
        }
        (Ok(mut row), None) => {
            row.duration_s = Some(clock.seconds());
            row.write();
            Ok(())
        }
        // An informational row that violated nothing is a row whose defect is gone.
        (Ok(mut row), Some(why)) if row.note.is_none() => {
            let failed: Failed = format!(
                "[{key}] is listed in KNOWN_LINEAR_DISAGREEMENT ({why}) but now agrees with \
                 MadGraph at every level — drop the exemption and promote the manifest cell \
                 from info to gate"
            )
            .into();
            row.status = "fail";
            row.note = Some(failed.message().unwrap_or_default().to_string());
            row.duration_s = Some(clock.seconds());
            row.write();
            Err(failed)
        }
        (Ok(mut row), Some(why)) => {
            // The whole comparison ran and every number it measured is on the row; only
            // the verdict is downgraded. The note carries the standing finding *and* what
            // this run observed, so a change in the disagreement is visible in the report.
            let observed = row.note.take().unwrap_or_default();
            row.note = Some(format!("{why}. This run: {observed}"));
            println!("  [{key}] informational (not gated): {why}.\n    this run: {observed}");
            row.duration_s = Some(clock.seconds());
            row.write();
            Ok(())
        }
        (Err(failed), _) => {
            let info = known.is_some() || manifest_info;
            let mut row = AmplitudesRow::new(&key, "", if info { "info" } else { "gate" });
            row.status = if info { "info" } else { "fail" };
            row.note = Some(failed.message().unwrap_or_default().to_string());
            row.duration_s = Some(clock.seconds());
            row.write();
            if info {
                println!(
                    "  [{key}] no comparison: {}",
                    row.note.as_deref().unwrap_or("")
                );
                return Ok(());
            }
            Err(failed)
        }
    }
}

/// Compare one committed table. `informational` is set for a
/// [`KNOWN_LINEAR_DISAGREEMENT`] process: its linear-level checks are recorded on the
/// row instead of failing the trial, and everything downstream of them still runs.
fn measure(path: PathBuf, informational: bool) -> Result<AmplitudesRow, Failed> {
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let json: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("{e}"))?;
    let table = parse_table(&json);
    let name = table.key.as_str();

    check_declarations(&table)?;

    let model = common::model_for_row(name)?;
    let card = table
        .param_card
        .parse::<ParamCard>()
        .map_err(|e| format!("[{name}] banked param card: {e:?}"))?;
    let evaluated = EvaluatedModel::from_model_card(model.clone(), &card).unwrap();

    let sets = common::generate_with(&table.process, model.as_ref());
    let set = sets
        .first()
        .ok_or_else(|| format!("[{name}] no diagram set for '{}'", table.process))?;

    let evaluator = AmplitudeEvaluator::compile(set, model.as_ref())?;
    if evaluator.n_flows() != table.n_flows {
        return Err(format!(
            "[{name}] NCOLOR: vibegraph {} vs MadGraph {}",
            evaluator.n_flows(),
            table.n_flows
        )
        .into());
    }

    // The helicity sum both sides run over must be the same set, or the
    // element-wise comparisons would silently skip combinations and the |M|²
    // comparison would compare different sums.
    let ours: BTreeSet<Vec<i32>> = evaluator.helicities().iter().map(|h| h.to_vec()).collect();
    let theirs: BTreeSet<Vec<i32>> = table.helicities.iter().cloned().collect();
    if ours != theirs {
        return Err(format!(
            "[{name}] helicity sets differ: vibegraph {} combinations, MadGraph {}",
            ours.len(),
            theirs.len()
        )
        .into());
    }

    let mut pruned = AmplitudeEvaluator::compile(set, model.as_ref())?;
    let n_dropped = pruned.prune_zero_helicities(&evaluated);
    let bound = BoundAmplitude::<f64>::bind(&evaluator, &evaluated);
    let bound_pruned = BoundAmplitude::<f64>::bind(&pruned, &evaluated);

    // ── the linear level ──────────────────────────────────────────────────────

    let banks_amps = table
        .points
        .iter()
        .filter_map(|p| p.detail.as_ref())
        .any(|d| d.amps.is_some());
    // The per-diagram *contribution* comparison needs the single-flow colour
    // coefficients to form `c_i·AMP(i)`; a multi-flow process banks its per-diagram
    // amplitudes without them and is compared at the configuration level below.
    let per_diagram_fit = banks_amps && table.coefficients.is_some();
    let order: Vec<usize> = MG_DIAGRAM_ORDER
        .iter()
        .find(|(p, _)| *p == name)
        .map(|(_, o)| o.to_vec())
        .unwrap_or_else(|| (0..table.n_graphs).collect());

    // Where MadGraph's graph list is one entry per diagram — which is what banking
    // the per-diagram amplitudes beside the single-flow colour coefficients says —
    // the two enumerations must agree before anything derived from them is read.
    // A coupling-order bound present on one side and absent on the other shows up
    // here as a missing diagram, and every check below would otherwise report that
    // as its own kind of disagreement. `NGRAPHS` is not universally our diagram
    // count: for `g g > g g` MadGraph writes the four-gluon contact as its three
    // colour-ordered amplitudes, six `AMP()` over four diagrams, which is why the
    // comparison is made only where the table pairs them one to one.
    if per_diagram_fit {
        if set.diagrams.len() != table.n_graphs {
            return Err(format!(
                "[{name}] diagram count for '{}': vibegraph {} vs MadGraph NGRAPHS {}",
                table.process,
                set.diagrams.len(),
                table.n_graphs
            )
            .into());
        }
        if order.len() != table.n_graphs
            || order.iter().collect::<BTreeSet<_>>().len() != order.len()
        {
            return Err(format!(
                "[{name}] MG_DIAGRAM_ORDER is not a permutation of {} indices",
                table.n_graphs
            )
            .into());
        }
    }

    let configs = check_configurations(&table, set, &model, &evaluator, &order, banks_amps)?;

    let rounded = Rounded::for_row(&table, set, model.as_ref(), &order, banks_amps)?;
    let rounded_bound = rounded.bind(&evaluated);
    let m2 = compare_m2(&table, &bound, &bound_pruned, &rounded_bound);

    let mut per_diagram: Vec<AmplitudeEvaluator> = Vec::new();
    if per_diagram_fit {
        // One evaluator per diagram: a single-diagram `DiagramSet` compiles the
        // same rooted tree the full set gives that diagram — the rooting and its
        // fermion sign are properties of the diagram — so its amplitude root is
        // the diagram's contribution up to the process-wide constant fitted below.
        per_diagram = set
            .diagrams
            .iter()
            .map(|d| {
                AmplitudeEvaluator::compile(
                    &DiagramSet {
                        particles_in: set.particles_in.clone(),
                        particles_out: set.particles_out.clone(),
                        polarizations: set.polarizations.clone(),
                        diagrams: vec![d.clone()],
                        mirrored: set.mirrored,
                        squared_orders: set.squared_orders.clone(),
                        madgraph_symmetry: set.madgraph_symmetry,
                    },
                    model.as_ref(),
                )
            })
            .collect::<Result<_, _>>()?;
    }

    let linear = collect_linear(
        &table,
        &bound,
        &evaluated,
        &order,
        &configs,
        &per_diagram,
        &rounded_bound,
    );
    let Verdict {
        violations,
        worst_diagram,
        worst_flow,
        worst_jamp2,
        worst_config,
        worst_amp2,
    } = judge(
        &table,
        informational,
        linear,
        &m2,
        n_dropped,
        per_diagram_fit,
        configs.merges,
    )?;

    let mut row = AmplitudesRow::new(
        name,
        &table.process,
        if informational { "info" } else { "gate" },
    );
    if let Some(first) = violations.first() {
        // The row's numeric fields already carry every deviation; the note says how many
        // checks the disagreement reached and names the first, rather than pasting a
        // per-point dump into the report.
        let head: String = first.chars().take(220).collect();
        row.note = Some(format!(
            "{} of the linear-level checks failed; first: {head}",
            violations.len()
        ));
    }
    row.n_graphs = table.n_graphs;
    row.n_flows = table.n_flows;
    row.points_grid = table.points.iter().filter(|p| p.set == "grid").count();
    row.points_event = table.points.len() - row.points_grid;
    row.max_rel_grid = m2.grid;
    row.max_rel_event = m2.event;
    row.per_diagram = per_diagram_fit.then_some(worst_diagram);
    row.per_flow = worst_flow;
    row.jamp2 = worst_jamp2;
    row.n_configs = table.amp2_groups.len();
    row.per_config = worst_config;
    row.amp2 = (!table.amp2_groups.is_empty()).then_some(worst_amp2);
    row.amp2_pruned = m2.amp2_pruned;
    // Every row is compared as the full per-helicity × per-flow outer product;
    // nothing here weakens it to the two projections of it.
    row.factorized = false;
    Ok(row)
}

/// The table's declarations against the manifest and the row's script: the
/// process it was banked for, and the coupling-order bounds it was generated under.
fn check_declarations(table: &Table) -> Result<(), Failed> {
    let name = table.key.as_str();
    // The table's process string is what this side enumerates from, and the
    // manifest's is what generated the table; a row whose two statements have
    // drifted apart compares one process against another's numbers.
    let declared = common::manifest::mg_amplitude_processes()
        .get(name)
        .cloned();
    if let Some(declared) = &declared {
        if declared != &table.process {
            return Err(format!(
                "[{name}] the banked table was generated for '{}' and the manifest \
                 declares mg_amplitude.process = '{declared}'",
                table.process
            )
            .into());
        }
    }

    // And the coupling-order bounds must be the row's script's own. The particle
    // content legitimately differs — `pp_to_ll_qcd0` gates a hadronic process at
    // the diagram level and one partonic subprocess of it here — but a bound
    // MadGraph generated under and this side does not enumerate under makes the two
    // sides different processes of the same model, with no other symptom than a
    // diagram MadGraph has and we do not.
    let script = common::script_for_row(name)?;
    let script_process = common::script_process(&script)
        .ok_or_else(|| format!("[{name}] no `generate` line in the row's .mg5 script"))?;
    // A borrowed table has no declaration to be held to, so it is held to the
    // process its own row's script generates, which is what it was banked for.
    if declared.is_none() && table.process != script_process {
        return Err(format!(
            "[{name}] the banked table was generated for '{}' and the row's script \
             generates '{script_process}'",
            table.process
        )
        .into());
    }
    let (theirs, ours) = (
        common::order_constraints(&script_process),
        common::order_constraints(&table.process),
    );
    if theirs != ours {
        return Err(format!(
            "[{name}] the script generates '{script_process}' and the amplitude table \
             was banked for '{}': the coupling-order bounds differ ({theirs:?} against \
             {ours:?})",
            table.process
        )
        .into());
    }

    Ok(())
}

/// What [`check_configurations`] establishes about a row's integration
/// configurations, for the per-point comparison to read.
struct Configurations {
    /// The configuration partition `config_groups` derives, in our diagram indices.
    derived: Vec<Vec<usize>>,
    /// Whether any configuration holds more than one diagram.
    merges: bool,
    /// The MadGraph `AMP()` index of each configuration amplitude, in the order
    /// `run_config_amps` returns them.
    mg_amp_index: Vec<usize>,
    /// Our diagram behind each configuration amplitude, in the same order.
    amp_diagrams: Vec<usize>,
}

/// The configuration partition, its `ICOLAMP` columns and the exemption lists that
/// describe it, checked before any value is compared.
fn check_configurations(
    table: &Table,
    set: &DiagramSet,
    model: &std::sync::Arc<vibegraph::ufo::UFOModel>,
    evaluator: &AmplitudeEvaluator,
    order: &[usize],
    banks_amps: bool,
) -> Result<Configurations, Failed> {
    let name = table.key.as_str();
    // ── the integration configurations ───────────────────────────────────────
    // MadGraph's own AMP2 accumulators, against the partition
    // `helas::eval::compile::config_groups` derives from the diagrams by MadGraph's
    // own rule. The grouping decides which ICOLAMP column an event's colour draw is
    // masked with, so it is compared before any value is — as sets of MadGraph graph
    // indices, because the two enumeration orders differ (`MG_DIAGRAM_ORDER`) and a
    // sequence of group sizes would compare two orderings rather than two partitions.
    let our_counts = evaluator.config_amp_counts().to_vec();
    let derived = config_groups(&set.diagrams, model.as_ref());
    let ours_grouped: BTreeSet<BTreeSet<usize>> = derived
        .iter()
        .map(|group| group.iter().map(|&d| order[d]).collect())
        .collect();
    let theirs_grouped: BTreeSet<BTreeSet<usize>> = table
        .amp2_groups
        .iter()
        .map(|group| group.iter().copied().collect())
        .collect();
    let unpaired = KNOWN_CONFIG_PAIRING_UNAVAILABLE
        .iter()
        .find(|(k, _)| *k == name);
    match unpaired {
        Some((_, why)) if banks_amps => {
            return Err(format!(
                "[{name}] is listed in KNOWN_CONFIG_PAIRING_UNAVAILABLE ({why}) but its table \
                 banks per-diagram amplitudes now, so the pairing is measurable — bank it in \
                 MG_DIAGRAM_ORDER and drop the exemption"
            )
            .into());
        }
        Some(_) => {
            // No pairing, so the two partitions are printed side by side rather
            // than compared: what they are read for here is the shape of the
            // disagreement, not a verdict.
            println!(
                "  [{name}] integration configurations not compared (no diagram pairing): \
                 ours group {:?}, MadGraph's AMP2 accumulators group {:?}",
                ours_grouped
                    .iter()
                    .map(|g| g.iter().copied().collect::<Vec<_>>())
                    .collect::<Vec<_>>(),
                table.amp2_groups
            );
        }
        None if ours_grouped != theirs_grouped => {
            return Err(format!(
                "[{name}] the integration configurations are not MadGraph's: ours group \
                 {:?}, MadGraph's AMP2 accumulators group {:?}",
                ours_grouped
                    .iter()
                    .map(|g| g.iter().copied().collect::<Vec<_>>())
                    .collect::<Vec<_>>(),
                table.amp2_groups
            )
            .into());
        }
        None => {}
    }
    // The colour flows a configuration admits are the union over its diagrams,
    // where MadGraph writes the column of one representative
    // (`get_icolamp_lines` takes `mapconfig`'s diagram per config). The two are the
    // same column only while a configuration's diagrams agree, so that is asserted
    // rather than assumed — it is the claim the merged `ICOLAMP` mask rests on.
    let per_diagram_flows = evaluator.leading_color_flows();
    for (c, group) in derived.iter().enumerate() {
        for &d in group {
            if per_diagram_flows.reached_by(d) != evaluator.config_flows(c) {
                return Err(format!(
                    "[{name}] configuration {c} admits {:?} over its diagrams {group:?} \
                     while diagram {d} alone reaches {:?}, so the union this crate masks \
                     with is not the representative column MadGraph writes",
                    evaluator.config_flows(c),
                    per_diagram_flows.reached_by(d)
                )
                .into());
            }
        }
    }
    let merges = derived.iter().any(|group| group.len() > 1);
    let merge = KNOWN_CONFIG_MERGE.iter().find(|(k, _)| *k == name);
    match (merges, merge) {
        (true, None) => {
            return Err(format!(
                "[{name}] MadGraph merges diagrams into one AMP2 accumulator {:?} and \
                 the row is not listed as merging — add it to KNOWN_CONFIG_MERGE with \
                 what it merges",
                table.amp2_groups
            )
            .into());
        }
        (false, Some((_, why))) => {
            return Err(format!(
                "[{name}] is listed in KNOWN_CONFIG_MERGE ({why}) but MadGraph writes one \
                 accumulator per diagram here — drop the exemption"
            )
            .into());
        }
        _ => {}
    }
    // The MadGraph AMP index of each of our configuration amplitudes, in the order
    // `run_config_amps` returns them: the diagram behind each, through the banked
    // diagram order.
    let mg_amp_index: Vec<usize> = evaluator
        .config_amp_diagrams()
        .iter()
        .map(|&d| order[d])
        .collect();
    let n_config_amps: usize = our_counts.iter().sum();
    if mg_amp_index.len() != n_config_amps {
        return Err(format!(
            "[{name}] {n_config_amps} configuration amplitudes against MadGraph's {}",
            mg_amp_index.len()
        )
        .into());
    }

    Ok(Configurations {
        derived,
        merges,
        mg_amp_index,
        amp_diagrams: evaluator.config_amp_diagrams().to_vec(),
    })
}

/// Every linear-level entry of one table, paired with ours, and the worst of the
/// checks read off MadGraph's tables directly rather than through a fitted constant.
struct Linear {
    diagram_entries: Vec<Entry>,
    flow_entries: Vec<Entry>,
    vg_rows: Vec<Vec<C<f64>>>,
    mg_rows: Vec<Vec<C<f64>>>,
    worst_zero: f64,
    worst_zero_where: String,
    worst_jamp2: f64,
    worst_jamp2_where: String,
    worst_amp2: f64,
    worst_amp2_where: String,
    /// One entry table per configuration amplitude.
    config_entries: Vec<Vec<Entry>>,
    /// One entry table per configuration amplitude, against the single-diagram
    /// compile of its diagram (`mg` holds the single-diagram value over the modulus
    /// of MadGraph's colour coefficient for it). Empty where the per-diagram
    /// amplitudes are not compared.
    config_sign_entries: Vec<Vec<Entry>>,
}

/// Evaluate every banked per-helicity point: the flows, the configuration
/// amplitudes, the per-diagram contributions where they are banked, and the
/// `JAMP2` and `AMP2` weights against MadGraph's own.
fn collect_linear(
    table: &Table,
    bound: &BoundAmplitude<f64>,
    evaluated: &EvaluatedModel,
    order: &[usize],
    configs: &Configurations,
    per_diagram: &[AmplitudeEvaluator],
    rounded: &[(BoundAmplitude<f64>, f64)],
) -> Linear {
    let Configurations {
        derived,
        mg_amp_index,
        amp_diagrams,
        ..
    } = configs;
    let n_config_amps = mg_amp_index.len();
    let mut scratch = bound.scratch_space();
    let mut diagram_entries: Vec<Entry> = Vec::new();
    let mut flow_entries: Vec<Entry> = Vec::new();
    // Kept aligned for the failure breakdown, which needs the tables rather than
    // the flattened entries.
    let (mut vg_rows, mut mg_rows) = (Vec::new(), Vec::new());
    let mut worst_zero = 0.0f64;
    let mut worst_zero_where = String::new();
    let mut worst_jamp2 = 0.0f64;
    let mut worst_jamp2_where = String::new();
    let mut worst_amp2 = 0.0f64;
    let mut worst_amp2_where = String::new();
    // One entry table per configuration amplitude: the fit is per configuration,
    // not global (see the module header on why the phase is per diagram).
    let mut config_entries: Vec<Vec<Entry>> = (0..n_config_amps).map(|_| Vec::new()).collect();
    let mut config_sign_entries: Vec<Vec<Entry>> = (0..n_config_amps).map(|_| Vec::new()).collect();
    let mut our_amp2 = vec![0.0f64; derived.len()];

    for (pi, pt) in table.points.iter().enumerate() {
        let Some(detail) = pt.detail.as_ref() else {
            continue;
        };
        let listed: BTreeSet<usize> = detail.helicities.iter().copied().collect();

        // Every helicity combination MadGraph's amplitude vanishes on must vanish
        // for us too — the reason the banked tables can omit them.
        let scale_here = detail
            .jamps
            .iter()
            .flatten()
            .fold(0.0f64, |m, z| m.max(z.norm()));
        for (hi, hel) in table.helicities.iter().enumerate() {
            if listed.contains(&hi) {
                continue;
            }
            let ours = flows(bound, table.n_flows, &pt.momenta, hel, &mut scratch);
            for (fi, value) in ours.iter().enumerate() {
                let dev = value.norm() / scale_here.max(1e-300);
                if dev > worst_zero {
                    worst_zero = dev;
                    worst_zero_where =
                        format!("point {pi}, hel {hel:?}, flow {fi}: vibegraph {value:?}");
                }
            }
            // The same for the configuration amplitudes: a combination MadGraph
            // omits carries no `AMP()` either (the bank keeps a combination when
            // *any* AMP or JAMP is non-zero), so ours must vanish there too or our
            // `AMP2` would sum over combinations MadGraph's does not.
            for (ci, value) in bound
                .run_config_amps(&pt.momenta, hel, &mut scratch)
                .iter()
                .enumerate()
            {
                let dev = value.norm() / scale_here.max(1e-300);
                if dev > worst_zero {
                    worst_zero = dev;
                    worst_zero_where = format!(
                        "point {pi}, hel {hel:?}, configuration amplitude {ci}: \
                         vibegraph {value:?}"
                    );
                }
            }
        }

        for (row, &hi) in detail.helicities.iter().enumerate() {
            let hel = &table.helicities[hi];
            let mut ours = flows(bound, table.n_flows, &pt.momenta, hel, &mut scratch);
            if !rounded.is_empty() {
                ours[0] -= rounding_excess(rounded, &pt.momenta, hel);
            }
            for (fi, mg) in detail.jamps[row].iter().enumerate() {
                let structure = table
                    .flow_structures
                    .get(fi)
                    .map(String::as_str)
                    .unwrap_or("?");
                flow_entries.push(Entry {
                    mg: *mg,
                    vg: ours[fi],
                    what: format!("point {pi}, hel {hel:?}, flow {fi} [{structure}]"),
                });
            }
            let Some(amps) = detail.amps.as_ref() else {
                continue;
            };
            // The configuration amplitudes against MadGraph's bare `AMP()`: no
            // colour coefficient and no symmetry factor on either side, which is
            // what makes them comparable one to one and their moduli `AMP2`.
            let ours_cfg = bound.run_config_amps(&pt.momenta, hel, &mut scratch);
            for (ci, &j) in mg_amp_index.iter().enumerate() {
                config_entries[ci].push(Entry {
                    mg: amps[row][j],
                    vg: ours_cfg[ci],
                    what: format!(
                        "point {pi}, hel {hel:?}, configuration amplitude {ci} \
                         (MadGraph AMP({}))",
                        j + 1
                    ),
                });
            }
            let Some(coefficients) = table.coefficients.as_ref() else {
                continue;
            };
            let mut vg_row = Vec::with_capacity(table.n_graphs);
            let mut mg_row = Vec::with_capacity(table.n_graphs);
            for (di, &j) in order.iter().enumerate() {
                let ours = BoundAmplitude::<f64>::bind(&per_diagram[di], evaluated);
                let mut own_scratch = ours.scratch_space();
                let value = ours.eval_amplitude(&pt.momenta, hel, &mut own_scratch);
                // MadGraph's per-diagram *contribution* to the amplitude: it puts
                // the relative sign between an annihilation and an exchange
                // diagram into c_i, we put it into the diagram root, and only the
                // product is observable.
                let term = coefficients[j] * amps[row][j];
                diagram_entries.push(Entry {
                    mg: term,
                    vg: value,
                    what: format!(
                        "point {pi}, hel {hel:?}, diagram {di} (MadGraph graph {})",
                        j + 1
                    ),
                });
                vg_row.push(value);
                mg_row.push(term);
            }
            // The single-diagram value carries MadGraph's colour coefficient and
            // the configuration amplitude does not, so the second is ±1/|c| times
            // the first; dividing by |c| leaves the sign alone to be read.
            for (ci, &d) in amp_diagrams.iter().enumerate() {
                config_sign_entries[ci].push(Entry {
                    mg: vg_row[d] / coefficients[mg_amp_index[ci]].norm(),
                    vg: ours_cfg[ci],
                    what: format!(
                        "point {pi}, hel {hel:?}, configuration amplitude {ci} against \
                         diagram {d} compiled alone"
                    ),
                });
            }
            vg_rows.push(vg_row);
            mg_rows.push(mg_row);
        }

        // The colour-flow selection weight, against MadGraph's own JAMPs rather
        // than against ours, so it does not inherit the fit below.
        let mut mg_jamp2 = vec![0.0f64; table.n_flows];
        for row in &detail.jamps {
            for (acc, z) in mg_jamp2.iter_mut().zip(row) {
                *acc += z.norm_sqr();
            }
        }
        let mut ours = vec![0.0f64; table.n_flows];
        bound.eval_jamp2(&pt.momenta, &mut scratch, &mut ours);
        let ratio = rounding_ratio(bound, rounded, &pt.momenta);
        for jamp2 in &mut ours {
            *jamp2 *= ratio;
        }
        let norm = mg_jamp2.iter().cloned().fold(0.0f64, f64::max);
        for (fi, (a, b)) in ours.iter().zip(&mg_jamp2).enumerate() {
            let dev = (a - b).abs() / norm;
            if dev > worst_jamp2 {
                worst_jamp2 = dev;
                worst_jamp2_where = format!("point {pi}, flow {fi}: {a:e} vs {b:e}");
            }
        }

        // The configuration-selection weight, against MadGraph's own AMP() the
        // same way. A configuration owning several amplitudes is MadGraph's
        // coherent `|Σ AMP|²` (the `config_map` branch of `get_amp2_lines`), and
        // is formed that way here from the banked amplitudes so an accumulator
        // summed incoherently on this side cannot pass unnoticed.
        if let (Some(amps), false) = (detail.amps.as_ref(), table.amp2_groups.is_empty()) {
            let mut mg_amp2 = vec![0.0f64; derived.len()];
            for row in amps {
                for (acc, group) in mg_amp2.iter_mut().zip(derived) {
                    let coherent = group
                        .iter()
                        .fold(C::new(0.0, 0.0), |sum, &d| sum + row[order[d]]);
                    *acc += coherent.norm_sqr();
                }
            }
            // Ours is read off the evaluator, over every helicity rather than only
            // the tabulated ones: the combinations MadGraph omits carry no
            // amplitude, which the zero check above is what establishes.
            bound.eval_amp2(&pt.momenta, &mut scratch, &mut our_amp2);
            let norm = mg_amp2.iter().cloned().fold(0.0f64, f64::max).max(1e-300);
            for (ci, (a, b)) in our_amp2.iter().zip(&mg_amp2).enumerate() {
                let dev = (a - b).abs() / norm;
                if dev > worst_amp2 {
                    worst_amp2 = dev;
                    worst_amp2_where = format!("point {pi}, configuration {ci}: {a:e} vs {b:e}");
                }
            }
        }
    }

    Linear {
        diagram_entries,
        flow_entries,
        vg_rows,
        mg_rows,
        worst_zero,
        worst_zero_where,
        worst_jamp2,
        worst_jamp2_where,
        worst_amp2,
        worst_amp2_where,
        config_entries,
        config_sign_entries,
    }
}

/// The worst deviation of each linear-level check, and every check that failed.
struct Verdict {
    violations: Vec<String>,
    worst_diagram: f64,
    worst_flow: f64,
    worst_jamp2: f64,
    worst_config: f64,
    worst_amp2: f64,
}

/// Fit the process constant and judge every linear-level check and the `|M|²`
/// comparison. A failed check returns the error, or for an `informational` row is
/// recorded in [`Verdict::violations`] while the rest still runs.
fn judge(
    table: &Table,
    informational: bool,
    linear: Linear,
    m2: &M2Result,
    n_dropped: usize,
    per_diagram_fit: bool,
    merges: bool,
) -> Result<Verdict, Failed> {
    let name = table.key.as_str();
    let Linear {
        diagram_entries,
        flow_entries,
        vg_rows,
        mg_rows,
        worst_zero,
        worst_zero_where,
        worst_jamp2,
        worst_jamp2_where,
        worst_amp2,
        worst_amp2_where,
        config_entries,
        config_sign_entries,
    } = linear;
    // One constant for the whole process, least squares over every entry it has.
    // Fitting it globally rather than per diagram, per flow or per point is what
    // makes the residual sensitive to relative structure: the fit has nowhere to
    // hide it. The diagram entries define it when they exist, because they are
    // the finer object; the flows then have to follow the *same* constant, which
    // is what ties our colour coefficients to MadGraph's.
    let (g, diagram_scale) = fit_constant(if diagram_entries.is_empty() {
        &flow_entries
    } else {
        &diagram_entries
    });
    if !g.norm().is_finite() || g.norm() == 0.0 {
        return Err(format!("[{name}] the reference has no non-zero amplitude").into());
    }

    // Each linear-level check below either fails the trial or, for a process listed in
    // [`KNOWN_LINEAR_DISAGREEMENT`], records what it saw and lets the rest of the
    // comparison run — so an informational row still carries every number a gated one
    // does and the report shows the size of the disagreement rather than a zero.
    let mut violations: Vec<String> = Vec::new();
    macro_rules! violation {
        ($($arg:tt)*) => {{
            let message = format!($($arg)*);
            if !informational {
                return Err(message.into());
            }
            violations.push(message);
        }};
    }

    let (worst_diagram, worst_diagram_where) = worst_deviation(&diagram_entries, g, diagram_scale);
    if worst_diagram > LINEAR_REL_TOL {
        report_breakdown(name, &vg_rows, &mg_rows, diagram_scale);
        violation!(
            "[{name}] per-diagram amplitudes disagree with MadGraph beyond a single \
             global phase (max element-wise deviation {worst_diagram:.3e}) at \
             {worst_diagram_where}"
        );
    }

    let flow_scale = flow_entries.iter().fold(0.0f64, |m, e| m.max(e.mg.norm()));
    let (worst_flow, worst_flow_where) = worst_deviation(&flow_entries, g, flow_scale);
    if worst_flow > LINEAR_REL_TOL {
        violation!(
            "[{name}] per-flow JAMPs disagree with MadGraph beyond the per-diagram \
             constant (max element-wise deviation {worst_flow:.3e}) at {worst_flow_where}"
        );
    }

    // A uniform rescaling is the one deviation the fit absorbs with zero
    // residual, and it multiplies every JAMP2 weight by |G|².
    let mag_dev = (g.norm() - 1.0).abs();
    if mag_dev > LINEAR_REL_TOL {
        violation!(
            "[{name}] the vibegraph↔MadGraph amplitude constant is not a pure phase: \
             |G| = {:.17} (deviation {mag_dev:.3e})",
            g.norm()
        );
    }
    if g.re.abs() > LINEAR_REL_TOL {
        violation!(
            "[{name}] the vibegraph↔MadGraph amplitude constant is not ±i: G = {g:?}. \
             The two sides are expected to differ by exactly the one factor of i \
             vibegraph's diagram roots carry and MadGraph's AMP() does not"
        );
    }

    if worst_zero > LINEAR_REL_TOL {
        violation!(
            "[{name}] a helicity combination MadGraph's amplitude vanishes on does not \
             vanish for us (largest {worst_zero:.3e} of the point's scale) at \
             {worst_zero_where}"
        );
    }
    if worst_jamp2 > LINEAR_REL_TOL {
        violation!(
            "[{name}] eval_jamp2 disagrees with Σ_hel |MadGraph JAMP|²: max relative \
             deviation {worst_jamp2:.3e} at {worst_jamp2_where}"
        );
    }

    // One constant per configuration amplitude. The residual under it says the
    // amplitude is MadGraph's; its modulus being 1 says `AMP2` — which is blind to
    // the phase — is MadGraph's too; and its ratio to the process constant being
    // real says the configuration amplitude carries no phase of its own beyond a
    // sign, which `AMP2` cannot see either.
    let mut worst_config = 0.0f64;
    let mut worst_config_where = String::new();
    let mut worst_config_phase = 0.0f64;
    let mut worst_config_rotation = 0.0f64;
    for (ci, entries) in config_entries.iter().enumerate() {
        if entries.is_empty() {
            continue;
        }
        let (k, scale) = fit_constant(entries);
        let (worst, what) = worst_deviation(entries, k, scale);
        if worst > worst_config {
            worst_config = worst;
            worst_config_where = what;
        }
        let dev = (k.norm() - 1.0).abs();
        if dev > worst_config_phase {
            worst_config_phase = dev;
        }
        let rotation = (k / g).im.abs();
        worst_config_rotation = worst_config_rotation.max(rotation);
        if worst > LINEAR_REL_TOL {
            violation!(
                "[{name}] configuration amplitude {ci} is not MadGraph's AMP() up to one \
                 phase (max element-wise deviation {worst:.3e}) at {worst_config_where}"
            );
        }
        if dev > LINEAR_REL_TOL {
            violation!(
                "[{name}] configuration amplitude {ci} differs from MadGraph's AMP() by \
                 more than a phase: |k| = {:.17} (deviation {dev:.3e}). AMP2 is the \
                 modulus of exactly this, so the configuration draw is off by |k|²",
                k.norm()
            );
        }
        if rotation > LINEAR_REL_TOL {
            violation!(
                "[{name}] configuration amplitude {ci} is rotated against the process: \
                 k/G = {:?}, |Im(k/G)| = {rotation:.3e}, where every configuration \
                 amplitude is MadGraph's AMP() times ±G",
                k / g
            );
        }
    }

    // Each configuration amplitude against its diagram compiled alone, over the
    // modulus of the diagram's colour coefficient: the two differ by exactly ±1, a
    // sign pattern per process that is banked in [`CONFIG_AMP_SIGNS`] rather than
    // derived, because nothing downstream reads it and `AMP2` is blind to it.
    let measured_signs: Option<String> = if config_sign_entries.iter().any(|e| !e.is_empty()) {
        let mut signs = String::new();
        for (ci, entries) in config_sign_entries.iter().enumerate() {
            let (s, scale) = fit_constant(entries);
            let sign = if s.re >= 0.0 { 1.0 } else { -1.0 };
            let (worst, what) = worst_deviation(entries, C::new(sign, 0.0), scale);
            if worst > LINEAR_REL_TOL {
                violation!(
                    "[{name}] configuration amplitude {ci} is not ±1/|c| times its \
                     diagram compiled alone (fitted {s:?}, max element-wise deviation \
                     {worst:.3e}) at {what}"
                );
            }
            signs.push(if sign > 0.0 { '+' } else { '-' });
        }
        Some(signs)
    } else {
        None
    };
    let banked_signs = CONFIG_AMP_SIGNS
        .iter()
        .find(|(k, _)| *k == name)
        .map(|(_, s)| *s);
    match (measured_signs.as_deref(), banked_signs) {
        (Some(ours), Some(banked)) if ours == banked => {}
        (Some(ours), Some(banked)) => violation!(
            "[{name}] the configuration amplitudes' signs against their diagrams compiled \
             alone read {ours}, and CONFIG_AMP_SIGNS banks {banked}"
        ),
        (Some(ours), None) => violation!(
            "[{name}] the configuration amplitudes' signs against their diagrams compiled \
             alone read {ours} and CONFIG_AMP_SIGNS banks none for this row"
        ),
        (None, Some(banked)) => violation!(
            "[{name}] CONFIG_AMP_SIGNS banks {banked}, but the row compares no \
             per-diagram amplitudes to measure it against"
        ),
        (None, None) => {}
    }
    if worst_amp2 > AMP2_REL_TOL {
        violation!(
            "[{name}] eval_amp2 disagrees with MadGraph's own AMP2 accumulation: max \
             relative deviation {worst_amp2:.3e} at {worst_amp2_where}"
        );
    }

    println!(
        "  [{name}] '{}' NGRAPHS={} NCOLOR={}: |M|² max_rel grid {:.2e} / event {:.2e}, \
         per-diagram {worst_diagram:.2e}{}, per-flow {worst_flow:.2e}, JAMP2 {worst_jamp2:.2e} \
         (G = {:+.6}{:+.6}i, |G|-1 = {mag_dev:.1e}, {n_dropped} helicity combinations pruned); \
         {} configurations{}: amplitude {worst_config:.2e}, |k|-1 {worst_config_phase:.1e}, \
         |Im(k/G)| {worst_config_rotation:.1e}, AMP2 {worst_amp2:.2e}, pruning moves AMP2 by {:.2e}",
        table.process,
        table.n_graphs,
        table.n_flows,
        m2.grid,
        m2.event,
        if per_diagram_fit { "" } else { " (not banked)" },
        g.re,
        g.im,
        table.amp2_groups.len(),
        if merges {
            " (MadGraph merges some into one accumulator)"
        } else {
            ""
        },
        m2.amp2_pruned,
    );

    for line in &m2.conditioned {
        println!("  [{name}] carried by its own conditioning: {line}");
    }

    if !m2.failures.is_empty() {
        violation!(
            "[{name}] {} of {} points disagree with MadGraph's |M|²:\n  {}",
            m2.failures.len(),
            table.points.len(),
            m2.failures.join("\n  ")
        );
    }

    Ok(Verdict {
        violations,
        worst_diagram,
        worst_flow,
        worst_jamp2,
        worst_config,
        worst_amp2,
    })
}

/// The committed tables, sorted.
fn table_paths() -> Vec<PathBuf> {
    let dir = tables_dir();
    let mut paths: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", dir.display()))
        .map(|e| {
            e.unwrap_or_else(|e| panic!("cannot read an entry of {}: {e}", dir.display()))
                .path()
        })
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    paths.sort();
    paths
}

/// The committed tables against the manifest, both ways: one table for every row
/// whose `amplitudes` cell is hermetic and none for any other row, every
/// `mg_amplitude` declaration among them, and the tables without one exactly
/// [`BORROWED_TABLES`]. A table deleted, or a row promoted without its table, fails
/// here rather than leaving the gate one trial short.
fn coverage() -> Result<(), Failed> {
    let banked: BTreeSet<String> = table_paths()
        .iter()
        .map(|p| p.file_stem().unwrap().to_string_lossy().into_owned())
        .collect();
    let mut problems = Vec::new();
    let hermetic = common::manifest::hermetic_amplitude_rows();
    if hermetic != banked {
        problems.push(format!(
            "the manifest declares {} hermetic amplitudes cells and {} tables are \
             committed; only in the manifest: {:?}; only on disk: {:?}",
            hermetic.len(),
            banked.len(),
            hermetic.difference(&banked).collect::<Vec<_>>(),
            banked.difference(&hermetic).collect::<Vec<_>>(),
        ));
    }
    let declared: BTreeSet<String> = common::manifest::mg_amplitude_processes()
        .into_keys()
        .collect();
    let untabled: Vec<&String> = declared.difference(&banked).collect();
    if !untabled.is_empty() {
        problems.push(format!(
            "`mg_amplitude` rows with no committed table: {untabled:?}"
        ));
    }
    let borrowed: BTreeSet<String> = banked.difference(&declared).cloned().collect();
    let listed: BTreeSet<String> = BORROWED_TABLES
        .iter()
        .map(|(key, _)| (*key).to_owned())
        .collect();
    if borrowed != listed {
        problems.push(format!(
            "committed tables without an `mg_amplitude` declaration are {borrowed:?}, \
             and BORROWED_TABLES lists {listed:?}"
        ));
    }
    let unbanked_signs: Vec<&str> = CONFIG_AMP_SIGNS
        .iter()
        .map(|(key, _)| *key)
        .filter(|key| !banked.contains(*key))
        .collect();
    if !unbanked_signs.is_empty() {
        problems.push(format!(
            "CONFIG_AMP_SIGNS lists rows with no committed table: {unbanked_signs:?}"
        ));
    }
    for (_, lender) in BORROWED_TABLES {
        if !declared.contains(*lender) {
            problems.push(format!(
                "BORROWED_TABLES names '{lender}' as a generating row, and it has no \
                 `mg_amplitude` declaration"
            ));
        }
    }
    if !problems.is_empty() {
        return Err(problems.join("\n").into());
    }
    println!(
        "  {} tables cover the hermetic amplitudes cells, {} of them borrowed",
        banked.len(),
        borrowed.len()
    );
    Ok(())
}

fn main() {
    let args = Arguments::from_args();

    let dir = tables_dir();
    let paths = table_paths();
    assert!(
        !paths.is_empty(),
        "no amplitude tables in {} — the committed references are the gate's only input",
        dir.display()
    );

    let mut trials: Vec<Trial> = paths
        .into_iter()
        .map(|p| {
            let name = p.file_stem().unwrap().to_string_lossy().into_owned();
            Trial::test(name, move || run_trial(p))
        })
        .collect();
    trials.push(Trial::test(
        "every_hermetic_amplitudes_row_is_covered",
        coverage,
    ));

    libtest_mimic::run(&args, trials).exit();
}

//! A matched cross section's integration, saved for event generation.
//!
//! A [`MatchedArtifact`] is to a matched run what
//! [`IntegrateArtifact`](crate::artifact::IntegrateArtifact) is to a leading-order
//! one: the trained grids, the unweighting maxima, the cross sections and
//! everything the run was set up from. It is a format of its own, since what it
//! records differs: per part a signed cross section and its modulus, and no
//! diagram sets or amplitude probe but values of the integrand itself.
//!
//! The file is zstd-compressed: [`MAGIC`], the format version as a little-endian
//! `u32`, then the bincode of the struct.

use std::path::Path;
use std::sync::Arc;

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use super::{EventIntegrand, EventPart};
use crate::artifact::{ArtifactError, EmbeddedModel, RunInputs, StoredMaxima};
use crate::generate::GenerateSettings;
use crate::nlo::mcatnlo::integrand::TrainedEvents;
use crate::nlo::mcatnlo::scale::EventKind;
use crate::nlo::virtuals::{QuarkLineProvider, VirtualProvider};
use crate::oneloop::amplitude::provider::{OneLoopProvider, QuarkLoops};
use crate::runcard::RunCard;
use crate::ufo::identity::{digest_bytes, model_digest, ModelIdentity};
use crate::ufo::loaded::LoadedModel;
use crate::ufo::loop_model::{LoopModel, LoopModelError, ParsedLoopContent};
use crate::ufo::reader_version::MODEL_READER_VERSION;
use crate::ufo::UFOModel;
use crate::vegas::VegasGrid;

/// What a decompressed matched artifact starts with.
const MAGIC: [u8; 8] = *b"VGMATCHD";

/// The layout this build writes, and the only one it reads. The counterterms of
/// [`Virtuals::Loops`] are part of it.
pub const MATCHED_FORMAT_VERSION: u32 = 6;

const ZSTD_LEVEL: i32 = 19;

/// How far a build's value at a stored point may be from the recorded one,
/// relative to it. Rounding differences between platforms are amplified by the
/// cancellations of a subtracted integrand, so this is wide of them, and any
/// changed input moves some value by more.
const PROBE_TOLERANCE: f64 = 1e-6;

#[derive(Serialize, Deserialize)]
#[serde(remote = "EventKind")]
enum EventKindForm {
    S,
    H,
}

/// How a merged sample was made, as a shower's matching needs to know it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Merging {
    /// The generation jet cut `ptj`, in GeV.
    pub ptj: f64,
    /// The largest Born multiplicity merged.
    pub max_multiplicity: u32,
}

/// One part's cross section.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct MatchedPart {
    #[serde(with = "EventKindForm")]
    pub kind: EventKind,
    pub born_multiplicity: u32,
    pub channels: usize,
    /// The signed cross section, which may be of either sign.
    pub sigma_pb: f64,
    pub sigma_err_pb: f64,
    /// The integral of the integrand's modulus: `sigma_pb` itself where no value
    /// was negative.
    pub sigma_abs_pb: f64,
    /// The integral of the leading-order weight's modulus, which is part of S; zero for
    /// an integrand that does not say.
    pub leading_order_pb: f64,
    /// That of it at points without a one-loop amplitude.
    pub without_virtual_pb: f64,
}

/// The share of events of negative weight where the signed weights integrate to `sigma`
/// and their moduli to `modulus`; 0 where there are none.
fn negative_fraction(sigma: f64, modulus: f64) -> f64 {
    if modulus == 0.0 {
        return 0.0;
    }
    0.5 * (1.0 - sigma / modulus)
}

/// How many times more events a sample needs than one of positive weights for the same
/// relative error, with this share of negative ones: `(1 − 2f)⁻²`.
pub fn cost_factor(negative_fraction: f64) -> f64 {
    (1.0 - 2.0 * negative_fraction).powi(-2)
}

impl MatchedPart {
    pub fn layout(&self) -> EventPart {
        EventPart {
            kind: self.kind,
            born_multiplicity: self.born_multiplicity,
            channels: self.channels,
        }
    }

    /// The part in words, for messages: `S, 0 jets`.
    pub fn label(&self) -> String {
        let jets = self.born_multiplicity;
        let plural = if jets == 1 { "" } else { "s" };
        format!("{:?}, {jets} jet{plural}", self.kind)
    }

    /// The share of the part's events that have negative weight.
    pub fn negative_fraction(&self) -> f64 {
        negative_fraction(self.sigma_pb, self.sigma_abs_pb)
    }
}

/// One channel's trained grid.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MatchedChannel {
    /// The channel weight its value includes.
    pub alpha: f64,
    /// Points per iteration it had when the integration ended.
    pub neval: usize,
    pub grid: VegasGrid,
    pub sigma_pb: f64,
    pub sigma_err_pb: f64,
}

/// [`EventIntegrand::event_value`] at one point.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProbePoint {
    pub channel: usize,
    /// The point, the draws after the grid's coordinates included.
    pub u: Vec<f64>,
    pub value: f64,
}

/// Where the one-loop amplitudes of a run come from, with what it takes to have them again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Virtuals {
    /// [`QuarkLineProvider`].
    Analytic,
    /// [`OneLoopProvider`].
    Loops {
        /// The counterterms that go with the embedded model.
        content: ParsedLoopContent,
        /// The quarks in its closed loops: part of the theory the grids were trained on.
        quarks: QuarkLoops,
    },
}

impl Virtuals {
    /// The amplitudes for evaluations of `model`, the artifact's embedded one.
    pub fn provider(
        &self,
        model: &Arc<UFOModel>,
    ) -> Result<Box<dyn VirtualProvider>, LoopModelError> {
        Ok(match self {
            Virtuals::Analytic => Box::new(QuarkLineProvider),
            Virtuals::Loops { content, quarks } => {
                let loops = LoopModel::over(model.clone(), content)?;
                Box::new(OneLoopProvider::with_quark_loops(loops, *quarks))
            }
        })
    }
}

/// What a matched run was set up from, as its artifact and event files record it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MatchedSetup {
    /// The process, as an event file's header names it.
    pub process: String,
    pub proc_card: String,
    /// `IDBMUP`: the PDG codes of the beams' particles.
    pub beam_pdg: [i32; 2],
    pub model: ModelIdentity,
    pub embedded: EmbeddedModel,
    pub virtuals: Virtuals,
    pub param_card: Option<String>,
    pub inputs: RunInputs,
    pub run_card: RunCard,
    pub generate: GenerateSettings,
    /// `None` for a sample of one Born multiplicity that is not to be merged.
    pub merging: Option<Merging>,
    /// What the integrand of each Born multiplicity had learnt before the integration;
    /// none for an integrand that learns nothing.
    pub trained: Vec<TrainedEvents>,
}

/// A matched integration ready to generate from.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MatchedArtifact {
    pub writer_version: String,
    pub model_reader_version: u32,
    pub setup: MatchedSetup,
    pub neval: usize,
    pub niter: usize,
    pub seed: u64,
    pub parts: Vec<MatchedPart>,
    /// Every part's channels, in part order.
    pub channels: Vec<MatchedChannel>,
    /// The unweighting maxima, scanned on the integrand's modulus.
    pub maxima: StoredMaxima,
    /// Values of the integrand, for a later build or machine to reproduce.
    pub probe: Vec<ProbePoint>,
}

/// Why a [`MatchedArtifact`] cannot be used.
#[derive(Debug, thiserror::Error)]
pub enum MatchedArtifactError {
    #[error(transparent)]
    File(#[from] ArtifactError),
    #[error("not the artifact of a matched next-to-leading-order integration")]
    NotMatched,
    #[error(
        "matched artifact format version {found}, but this build reads only version {expected}; \
         integrate again"
    )]
    Version { found: u32, expected: u32 },
    #[error("the artifact is inconsistent: {0}; the file is corrupt or was edited")]
    Inconsistent(String),
    #[error("{0}; integrate again")]
    OtherIntegrand(String),
}

impl MatchedArtifact {
    /// The signed cross section of every part together, and its error.
    pub fn sigma_pb(&self) -> (f64, f64) {
        (
            self.parts.iter().map(|p| p.sigma_pb).sum(),
            self.parts
                .iter()
                .map(|p| p.sigma_err_pb * p.sigma_err_pb)
                .sum::<f64>()
                .sqrt(),
        )
    }

    /// The parts' moduli together: the weight, up to its sign, of every event.
    pub fn sigma_abs_pb(&self) -> f64 {
        self.parts.iter().map(|p| p.sigma_abs_pb).sum()
    }

    /// The share of the leading-order cross section at points that had no one-loop
    /// amplitude and count with what stands in for it.
    pub fn without_virtual(&self) -> f64 {
        let sum = |of: fn(&MatchedPart) -> f64| self.parts.iter().map(of).sum::<f64>();
        let all = sum(|p| p.leading_order_pb);
        if all == 0.0 {
            return 0.0;
        }
        sum(|p| p.without_virtual_pb) / all
    }

    /// The share of events of negative weight a sample of this artifact has.
    pub fn negative_fraction(&self) -> f64 {
        negative_fraction(self.sigma_pb().0, self.sigma_abs_pb())
    }

    pub fn loaded_model(&self) -> Result<LoadedModel, ArtifactError> {
        Ok(LoadedModel::from_restricted(
            self.setup.embedded.parsed.clone(),
            self.setup.embedded.naming.clone(),
            &self.setup.model.name,
            &self.setup.model.restrict,
        )?)
    }

    pub fn write_to_path(&self, path: &Path, force: bool) -> Result<(), MatchedArtifactError> {
        if !force && path.exists() {
            return Err(ArtifactError::AlreadyExists {
                path: path.display().to_string(),
            }
            .into());
        }
        let mut raw = MAGIC.to_vec();
        raw.extend(MATCHED_FORMAT_VERSION.to_le_bytes());
        bincode::serialize_into(&mut raw, self).map_err(ArtifactError::Encode)?;
        let compressed =
            zstd::encode_all(raw.as_slice(), ZSTD_LEVEL).map_err(ArtifactError::Zstd)?;
        std::fs::write(path, compressed).map_err(|source| io_error(path, source))?;
        Ok(())
    }

    /// Whether the file at `path` is a matched artifact, of any version. A file
    /// that cannot be read is not one.
    pub fn is_at(path: &Path) -> bool {
        use std::io::Read;
        let mut start = [0; MAGIC.len()];
        std::fs::File::open(path)
            .and_then(zstd::stream::read::Decoder::new)
            .and_then(|mut file| file.read_exact(&mut start))
            .is_ok_and(|()| start == MAGIC)
    }

    /// The artifact at `path`, and the SHA-256 of the file.
    pub fn read_hashed(path: &Path) -> Result<(Self, String), MatchedArtifactError> {
        let compressed = std::fs::read(path).map_err(|source| io_error(path, source))?;
        let sha256 = digest_bytes(&compressed);
        let raw = zstd::decode_all(compressed.as_slice()).map_err(ArtifactError::Zstd)?;
        let body = raw
            .strip_prefix(&MAGIC)
            .ok_or(MatchedArtifactError::NotMatched)?;
        let (version, body) = body
            .split_first_chunk::<4>()
            .ok_or_else(|| inconsistent("it ends before its version"))?;
        let found = u32::from_le_bytes(*version);
        if found != MATCHED_FORMAT_VERSION {
            return Err(MatchedArtifactError::Version {
                found,
                expected: MATCHED_FORMAT_VERSION,
            });
        }
        let artifact: Self = bincode::deserialize(body).map_err(ArtifactError::Decode)?;
        artifact.check()?;
        Ok((artifact, sha256))
    }

    fn check(&self) -> Result<(), MatchedArtifactError> {
        if self.model_reader_version != MODEL_READER_VERSION {
            return Err(ArtifactError::ModelReaderVersion {
                found: self.model_reader_version,
                expected: MODEL_READER_VERSION,
            }
            .into());
        }
        let embedded = model_digest(&self.setup.embedded.parsed);
        if embedded != self.setup.model.digest {
            return Err(ArtifactError::ModelDigestMismatch {
                label: self.setup.model.label(),
                recorded: self.setup.model.digest.clone(),
                embedded,
            }
            .into());
        }
        let channels: usize = self.parts.iter().map(|p| p.channels).sum();
        let maxima = &self.maxima.channels;
        if channels != self.channels.len() || channels != maxima.len() {
            return Err(inconsistent(&format!(
                "its parts have {channels} channels, with {} grids and {} maxima",
                self.channels.len(),
                maxima.len()
            )));
        }
        if self.probe.is_empty() || self.probe.iter().any(|p| p.channel >= channels) {
            return Err(inconsistent("its probe points do not fit its channels"));
        }
        Ok(())
    }

    /// Refuse an integrand that is not the one the artifact was made with: other
    /// parts, other channels, or other values at the points the artifact banked.
    ///
    /// The values see any input that moves them: densities, couplings, cuts,
    /// scales, the channels' weights. Not a change in what
    /// [`candidate`](EventIntegrand::candidate) makes of a point.
    pub fn check_integrand(
        &self,
        integrand: &impl EventIntegrand,
    ) -> Result<(), MatchedArtifactError> {
        let other = |what: String| Err(MatchedArtifactError::OtherIntegrand(what));
        let parts: Vec<EventPart> = self.parts.iter().map(MatchedPart::layout).collect();
        if parts != integrand.parts() {
            return other(format!(
                "the artifact's parts are {parts:?} and this build's {:?}",
                integrand.parts()
            ));
        }
        for (j, channel) in self.channels.iter().enumerate() {
            let ndim = integrand.channel_grid_ndim(j);
            if channel.grid.ndim() != ndim {
                return other(format!(
                    "channel {j}'s grid is over {} coordinates and this build's channel over {ndim}",
                    channel.grid.ndim()
                ));
            }
        }
        self.probe.par_iter().try_for_each(|p| {
            let ndim = self.channels[p.channel].grid.ndim() + integrand.scale_draw_ndim();
            if p.u.len() != ndim {
                return other(format!(
                    "a point of channel {} has {} coordinates in the artifact and {ndim} in this \
                     build",
                    p.channel,
                    p.u.len()
                ));
            }
            let value = integrand.event_value(p.channel, &p.u);
            // Written so that a NaN fails.
            if !((value - p.value).abs() <= PROBE_TOLERANCE * p.value.abs()) {
                return other(format!(
                    "this build's integrand is {value:e} at a point of channel {} where the \
                     artifact's was {:e}, so its events would not follow the stored grids and \
                     cross sections",
                    p.channel, p.value
                ));
            }
            Ok(())
        })
    }
}

fn io_error(path: &Path, source: std::io::Error) -> ArtifactError {
    ArtifactError::Io {
        path: path.display().to_string(),
        source,
    }
}

fn inconsistent(what: &str) -> MatchedArtifactError {
    MatchedArtifactError::Inconsistent(what.to_string())
}

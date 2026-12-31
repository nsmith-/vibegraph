//! [`OneLoopProvider`] beside the analytic [`QuarkLineProvider`] at the points an
//! integration visits.
//!
//! [`Comparison`] is a provider that answers with the analytic value, so the run it is
//! used in is the analytic provider's to the last bit, and notes at every `stride`-th
//! call what the loop engine says there. The points are therefore the sampler's own.
//!
//! Needs `loop_sm` of the MadGraph submodule.
#![allow(dead_code)]

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use vibegraph::diagrams::DiagramSet;
use vibegraph::helas::LorentzVector;
use vibegraph::nlo::insertion::LaurentCoefficients;
use vibegraph::nlo::integrand::process::{BoundProcess, PointScratch};
use vibegraph::nlo::virtuals::{
    OutsideClass, QuarkFormFactor, QuarkLineProvider, VirtualAmplitude, VirtualProvider,
    VirtualRefusal,
};
use vibegraph::oneloop::amplitude::provider::OneLoopProvider;
use vibegraph::oneloop::amplitude::renormalised::RenormalisedAmplitude;
use vibegraph::ufo::loop_model::LoopModel;
use vibegraph::ufo::EvaluatedModel;

type Momentum = LorentzVector<f64>;

/// `loop_sm` at its default restriction: `b` and `t` massive, four light flavours.
pub fn loop_sm() -> LoopModel {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../research/refs/mg5amcnlo/models/loop_sm");
    LoopModel::load(&path, None).unwrap_or_else(|e| {
        panic!("{e}\nrun `git submodule update --init --depth=1 research/refs/mg5amcnlo`")
    })
}

/// One evaluation of both providers.
#[derive(Clone, Debug)]
pub struct Visit {
    pub subprocess: String,
    pub momenta: Vec<Momentum>,
    pub born: f64,
    /// The engine's own Born at the same momenta.
    pub own_born: f64,
    pub mu_r2: f64,
    pub analytic: LaurentCoefficients,
    pub engine: LaurentCoefficients,
    /// The engine's own bound over its largest coefficient; `NaN` without a value.
    pub bound: f64,
}

pub fn coefficients(v: &LaurentCoefficients) -> [f64; 3] {
    [v.double_pole, v.single_pole, v.finite]
}

pub fn largest(v: &LaurentCoefficients) -> f64 {
    coefficients(v).into_iter().fold(0.0, |m, c| m.max(c.abs()))
}

impl Visit {
    /// The largest deviation of a coefficient over the largest analytic one; `NaN` if the
    /// engine gave none.
    pub fn deviation(&self) -> f64 {
        let (a, e) = (coefficients(&self.analytic), coefficients(&self.engine));
        if e.iter().any(|c| !c.is_finite()) {
            return f64::NAN;
        }
        let worst = a
            .iter()
            .zip(e)
            .fold(0.0, |m: f64, (a, e)| m.max((a - e).abs()));
        worst / largest(&self.analytic)
    }

    /// The relative deviation of the engine's Born from the integrand's.
    ///
    /// `V` over the Born of a quark line depends on nothing but `s`, so this is what sees
    /// momenta in another order than the diagrams' legs.
    pub fn born_deviation(&self) -> f64 {
        (self.own_born / self.born - 1.0).abs()
    }
}

/// The provider described in the [module](self).
pub struct Comparison {
    engine: OneLoopProvider,
    stride: u64,
    shared: Arc<Shared>,
}

#[derive(Debug, Default)]
struct Shared {
    calls: AtomicU64,
    engine_nanos: AtomicU64,
    visits: Mutex<Vec<Visit>>,
}

impl Comparison {
    pub fn new(model: LoopModel, stride: u64) -> Self {
        Self {
            engine: OneLoopProvider::new(model),
            stride,
            shared: Arc::default(),
        }
    }

    /// How often the integration asked for a virtual, compared or not.
    pub fn calls(&self) -> u64 {
        self.shared.calls.load(Ordering::Relaxed)
    }

    /// The engine's time at one point, summed over the threads.
    pub fn engine_time(&self) -> Duration {
        let nanos = self.shared.engine_nanos.load(Ordering::Relaxed);
        Duration::from_nanos(nanos) / self.visits().len().max(1) as u32
    }

    pub fn visits(&self) -> Vec<Visit> {
        self.shared.visits.lock().unwrap().clone()
    }
}

impl VirtualProvider for Comparison {
    fn amplitude(
        &self,
        born: &DiagramSet,
        model: &EvaluatedModel,
    ) -> Result<Box<dyn VirtualAmplitude>, VirtualRefusal> {
        let engine = self.engine.admit(born, model).map_err(|e| VirtualRefusal {
            subprocess: born.label(),
            reason: OutsideClass::OneLoop(e.to_string()),
        })?;
        Ok(Box::new(Both {
            subprocess: born.label(),
            analytic: QuarkLineProvider.admit(born, model)?,
            engine,
            stride: self.stride,
            shared: self.shared.clone(),
        }))
    }
}

#[derive(Debug)]
struct Both {
    subprocess: String,
    analytic: QuarkFormFactor,
    engine: RenormalisedAmplitude,
    stride: u64,
    shared: Arc<Shared>,
}

impl VirtualAmplitude for Both {
    fn interference(&self, momenta: &[Momentum], born: f64, mu_r2: f64) -> LaurentCoefficients {
        let analytic = self.analytic.interference(momenta, born, mu_r2);
        let call = self.shared.calls.fetch_add(1, Ordering::Relaxed);
        if !call.is_multiple_of(self.stride) {
            return analytic;
        }
        let start = Instant::now();
        let engine = VirtualAmplitude::interference(&self.engine, momenta, born, mu_r2);
        let nanos = start.elapsed().as_nanos() as u64;
        self.shared.engine_nanos.fetch_add(nanos, Ordering::Relaxed);
        let bound = (self.engine.interference(momenta, mu_r2))
            .map_or(f64::NAN, |i| i.error / largest(&i.value));
        self.shared.visits.lock().unwrap().push(Visit {
            subprocess: self.subprocess.clone(),
            momenta: momenta.to_vec(),
            born,
            own_born: (self.engine).born_squared(&self.engine.loops().born_flows(momenta)),
            mu_r2,
            analytic,
            engine,
            bound,
        });
        analytic
    }
}

/// The two poles of `V + I`, each over the size it is judged against in
/// [`BoundBorn::one_loop`](vibegraph::nlo::integrand::process::BoundBorn::one_loop).
pub fn uncancelled(v: &LaurentCoefficients, i: &LaurentCoefficients) -> [f64; 2] {
    [
        (v.double_pole + i.double_pole).abs() / i.double_pole.abs(),
        (v.single_pole + i.single_pole).abs() / (i.double_pole.abs() + i.single_pole.abs()),
    ]
}

/// [`uncancelled`] of the engine at a visit, the larger of the two; `process` is the one
/// the visit is of.
pub fn uncancelled_at(process: &BoundProcess, n_f: u32, visit: &Visit) -> f64 {
    let born = (process.born.iter())
        .find(|b| b.subprocess().correlated().diagrams().label() == visit.subprocess)
        .expect("the visit is of this process");
    let mut scratch = PointScratch::default();
    let point = born.point(&visit.momenta, &mut scratch);
    worse(uncancelled(
        &visit.engine,
        &point.i_operator(visit.mu_r2, n_f),
    ))
}

/// The larger of the two, and `NaN` if either is.
pub fn worse([a, b]: [f64; 2]) -> f64 {
    if a > b || a.is_nan() {
        a
    } else {
        b
    }
}

/// `values` sorted, a `NaN` last.
pub fn sorted(mut values: Vec<f64>) -> Vec<f64> {
    values.sort_by(f64::total_cmp);
    values
}

/// The median, 90 %, 99 %, 99.9 % and the largest of `values`.
pub fn distribution(values: Vec<f64>) -> String {
    let values = sorted(values);
    let at = |q: f64| values[((values.len() - 1) as f64 * q).round() as usize];
    format!(
        "median {:.1e}, 90% {:.1e}, 99% {:.1e}, 99.9% {:.1e}, worst {:.1e}",
        at(0.5),
        at(0.9),
        at(0.99),
        at(0.999),
        at(1.0)
    )
}

/// Print the comparison by subprocess and as a whole, and return the visits.
pub fn report(what: &str, comparison: &Comparison, process: &BoundProcess, n_f: u32) -> Vec<Visit> {
    let visits = comparison.visits();
    println!(
        "{what}: {} virtual points, {} compared, the engine takes {:.2} ms at one",
        comparison.calls(),
        visits.len(),
        1e3 * comparison.engine_time().as_secs_f64()
    );
    let mut names: Vec<&str> = visits.iter().map(|v| v.subprocess.as_str()).collect();
    names.sort_unstable();
    names.dedup();
    for name in names {
        let of: Vec<&Visit> = visits.iter().filter(|v| v.subprocess == name).collect();
        let deviations = of.iter().map(|v| v.deviation()).collect();
        println!("  {name}, {}: {}", of.len(), distribution(deviations));
    }
    let each = |f: &dyn Fn(&Visit) -> f64| -> Vec<f64> { visits.iter().map(f).collect() };
    let failed = visits.iter().filter(|v| v.deviation().is_nan()).count();
    let bounds = each(&|v| v.bound);
    let above = |values: &[f64], cut: f64| values.iter().filter(|&&b| !(b <= cut)).count();
    println!("  V:          {}", distribution(each(&|v| v.deviation())));
    println!(
        "  Born:       {}",
        distribution(each(&|v| v.born_deviation()))
    );
    println!("  own bound:  {}", distribution(bounds.clone()));
    println!(
        "  no value at {failed}; bound above 1e-10, 1e-8, 1e-6, 1e-4 at {}, {}, {}, {}",
        above(&bounds, 1e-10),
        above(&bounds, 1e-8),
        above(&bounds, 1e-6),
        above(&bounds, 1e-4),
    );
    let poles = each(&|v| uncancelled_at(process, n_f, v));
    println!("  poles V+I:  {}", distribution(poles.clone()));
    println!(
        "  poles above 1e-14, 1e-13, 1e-12, 1e-10 at {}, {}, {}, {}",
        above(&poles, 1e-14),
        above(&poles, 1e-13),
        above(&poles, 1e-12),
        above(&poles, 1e-10),
    );
    visits
}

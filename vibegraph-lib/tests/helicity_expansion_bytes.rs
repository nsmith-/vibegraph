//! Heap the helicity filters need on a wide gluon set, against the heap the
//! pruned evaluator keeps.
//!
//! `prune_zero_helicities` decides which helicity combinations and which
//! per-diagram amplitudes vanish. It decides them one combination at a time on the
//! unexpanded arena, so its working memory is one unexpanded arena's values per
//! thread and the only expansion ever built is the filtered one it keeps.
//! Deciding them on the full expansion instead holds nodes × helicities values at
//! once: about 5 GB on `g g > g g g g g`, several times what is kept. This binary
//! installs an allocator that records the peak of the live bytes and measures the
//! same ratio on `g g > g g g g`.
//!
//! What it cannot see: the resident memory allocator slack adds, the cost of
//! filtering many sets at once, and an evaluator that keeps more than it needs,
//! which raises both sides of the ratio. The kept bytes have a bound of their own
//! for the last.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicIsize, Ordering::Relaxed};

use vibegraph::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
use vibegraph::helas::eval::AmplitudeEvaluator;
use vibegraph::ufo::sm::{sm_model, SMRestrict};
use vibegraph::ufo::EvaluatedModel;

struct Peaking;

/// Bytes currently allocated by the process, and their maximum since it was last
/// reset. This binary holds a single test, so nothing else allocates meanwhile.
static LIVE: AtomicIsize = AtomicIsize::new(0);
static PEAK: AtomicIsize = AtomicIsize::new(0);

fn grow(bytes: isize) {
    let live = LIVE.fetch_add(bytes, Relaxed) + bytes;
    PEAK.fetch_max(live, Relaxed);
}

unsafe impl GlobalAlloc for Peaking {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        grow(layout.size() as isize);
        System.alloc(layout)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size() as isize, Relaxed);
        System.dealloc(ptr, layout)
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        grow(layout.size() as isize);
        System.alloc_zeroed(layout)
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // Both blocks are live while the contents move.
        grow(new_size as isize);
        LIVE.fetch_sub(layout.size() as isize, Relaxed);
        System.realloc(ptr, layout, new_size)
    }
}

#[global_allocator]
static ALLOCATOR: Peaking = Peaking;

/// The peak while filtering, over the bytes kept. Measured at 1.19; 6.3 when the
/// per-diagram cuts are decided on the full expansion.
const PEAK_OVER_KEPT_LIMIT: f64 = 1.5;

/// The bytes the pruned evaluator of `g g > g g g g` adds to the compiled one.
/// Measured at 18.3 MB.
const KEPT_LIMIT: isize = 24_000_000;

#[test]
fn the_helicity_filters_never_hold_the_full_expansion() {
    let model = sm_model(SMRestrict::Default);
    let evaluated = EvaluatedModel::from_model(model.clone());
    let card = parse_proc_card("generate g g > g g g g", &ParsingOptions::default()).unwrap();
    let sets = generate_from_proc_card(&card, &model).unwrap();
    let mut evaluator = AmplitudeEvaluator::compile(&sets[0], &model).unwrap();
    let combinations = evaluator.helicities().len();

    // One thread: the filters hold one arena's values per thread.
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(1)
        .build()
        .unwrap();
    let before = LIVE.load(Relaxed);
    PEAK.store(before, Relaxed);
    let dropped = pool.install(|| evaluator.prune_zero_helicities(&evaluated));
    let peak = PEAK.load(Relaxed) - before;
    let kept = LIVE.load(Relaxed) - before;
    println!("{combinations} combinations, {dropped} dropped: peak {peak} B, kept {kept} B");
    // The filters ran and the expansion was built, or both bounds are vacuous.
    assert_eq!((combinations, dropped), (64, 14));
    assert!(kept > 1_000_000, "no expansion was kept");
    assert!(
        peak as f64 <= PEAK_OVER_KEPT_LIMIT * kept as f64,
        "the helicity filters peak at {peak} B for an evaluator that keeps {kept} B, over \
         {PEAK_OVER_KEPT_LIMIT} times: they hold the values of more than one combination"
    );
    assert!(
        kept <= KEPT_LIMIT,
        "the pruned evaluator keeps {kept} B, over {KEPT_LIMIT}"
    );
}

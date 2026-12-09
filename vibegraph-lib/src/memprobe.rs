//! Scratch memory probe for the card-986 attribution run. Not for merge.
//!
//! `probe(tag)` prints `MEMPROBE <tag> t=<s since first probe> rss_kb=<kb>` to
//! stderr: VmRSS on Linux, `ps -o rss=` elsewhere (macOS). Active only when
//! `VG_MEMPROBE` is set.

use std::sync::OnceLock;
use std::time::Instant;

fn start() -> &'static Instant {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now)
}

pub fn enabled() -> bool {
    std::env::var_os("VG_MEMPROBE").is_some()
}

pub fn rss_kb() -> u64 {
    if let Ok(s) = std::fs::read_to_string("/proc/self/status") {
        if let Some(v) = s
            .lines()
            .find(|l| l.starts_with("VmRSS:"))
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|v| v.parse().ok())
        {
            return v;
        }
    }
    std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0)
}

pub fn probe(tag: &str) {
    if !enabled() {
        return;
    }
    eprintln!(
        "MEMPROBE {tag} t={:.1} rss_kb={}",
        start().elapsed().as_secs_f64(),
        rss_kb()
    );
}

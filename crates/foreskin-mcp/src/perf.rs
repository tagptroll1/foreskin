//! Timing and process numbers for performance work: every tool call is timed, and the
//! process CPU time and memory come from `/proc` (Linux only; elsewhere they are `null`).

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

#[derive(Default)]
struct CallStat {
    count: u64,
    total: Duration,
    max: Duration,
    last: Duration,
}

pub(crate) struct Stats {
    started: Instant,
    calls: BTreeMap<String, CallStat>,
    preset_load: Option<(String, Duration)>,
}

impl Default for Stats {
    fn default() -> Self {
        Self {
            started: Instant::now(),
            calls: BTreeMap::new(),
            preset_load: None,
        }
    }
}

pub(crate) fn ms(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

impl Stats {
    pub fn record(&mut self, tool: &str, elapsed: Duration) {
        let stat = self.calls.entry(tool.to_string()).or_default();
        stat.count += 1;
        stat.total += elapsed;
        stat.max = stat.max.max(elapsed);
        stat.last = elapsed;
    }

    pub fn preset_loaded(&mut self, preset: &str, elapsed: Duration) {
        self.preset_load = Some((preset.to_string(), elapsed));
    }

    pub fn reset_calls(&mut self) {
        self.calls.clear();
    }

    pub fn to_json(&self) -> Value {
        let uptime = self.started.elapsed();
        let cpu = cpu_time();
        let calls: Vec<Value> = self
            .calls
            .iter()
            .map(|(tool, stat)| {
                json!({
                    "tool": tool,
                    "count": stat.count,
                    "total_ms": ms(stat.total),
                    "mean_ms": ms(stat.total) / stat.count.max(1) as f64,
                    "max_ms": ms(stat.max),
                    "last_ms": ms(stat.last),
                })
            })
            .collect();
        json!({
            "uptime_s": uptime.as_secs_f64(),
            "cpu": cpu.map(|cpu| json!({
                "user_s": cpu.user,
                "system_s": cpu.system,
                "average_load": (cpu.user + cpu.system) / uptime.as_secs_f64().max(1e-9),
            })),
            "memory": memory(),
            "threads": proc_stat_field(THREADS_FIELD),
            "last_preset_load": self.preset_load.as_ref().map(|(preset, elapsed)| json!({
                "preset": preset,
                "ms": ms(*elapsed),
            })),
            "tool_calls": calls,
        })
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct CpuTime {
    pub user: f64,
    pub system: f64,
}

impl CpuTime {
    pub fn total(self) -> f64 {
        self.user + self.system
    }
}

// Fields of `/proc/self/stat` counted after the `(comm)` field, which may hold spaces.
const UTIME_FIELD: usize = 11;
const STIME_FIELD: usize = 12;
const THREADS_FIELD: usize = 17;
/// `USER_HZ`, 100 on every Linux there is; asking `sysconf` would need `libc`.
const CLOCK_TICKS: f64 = 100.0;

fn proc_stat_field(index: usize) -> Option<u64> {
    let stat = std::fs::read_to_string("/proc/self/stat").ok()?;
    let (_, after_comm) = stat.rsplit_once(')')?;
    after_comm.split_whitespace().nth(index)?.parse().ok()
}

/// CPU seconds this process used, all threads.
pub(crate) fn cpu_time() -> Option<CpuTime> {
    let user = proc_stat_field(UTIME_FIELD)? as f64 / CLOCK_TICKS;
    let system = proc_stat_field(STIME_FIELD)? as f64 / CLOCK_TICKS;
    Some(CpuTime { user, system })
}

/// Resident and peak resident memory in MiB.
fn memory() -> Option<Value> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let kib = |key: &str| -> Option<f64> {
        let rest = status.lines().find_map(|line| line.strip_prefix(key))?;
        rest.split_whitespace().next()?.parse::<f64>().ok()
    };
    Some(json!({
        "rss_mib": kib("VmRSS:")? / 1024.0,
        "peak_rss_mib": kib("VmHWM:").map(|peak| peak / 1024.0),
    }))
}

/// Wall times of `iterations` runs of `run`, with the CPU time they took. What `run` returns
/// is dropped after the clock stops, so freeing it is not timed.
pub(crate) fn measure<T>(iterations: usize, mut run: impl FnMut() -> Result<T, String>) -> Result<Value, String> {
    let cpu_before = cpu_time();
    let mut times = Vec::with_capacity(iterations);
    for _ in 0..iterations {
        let start = Instant::now();
        // Keeps the optimizer from dropping work whose result is unused.
        let result = std::hint::black_box(run()?);
        times.push(ms(start.elapsed()));
        drop(result);
    }
    let cpu_after = cpu_time();
    let total: f64 = times.iter().sum();
    times.sort_by(f64::total_cmp);
    let cpu_ms = cpu_before
        .zip(cpu_after)
        .map(|(before, after)| (after.total() - before.total()) * 1000.0);
    Ok(json!({
        "iterations": iterations,
        "wall_ms": {
            "min": times.first(),
            "median": times.get(times.len() / 2),
            "mean": total / times.len().max(1) as f64,
            "max": times.last(),
            "total": total,
        },
        "cpu_ms": cpu_ms,
        // Above 1 means more than one core was busy; /proc counts in 10 ms ticks.
        "cpu_load": cpu_ms.map(|cpu| cpu / total.max(1e-9)),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measure_counts_every_run() {
        let mut runs = 0;
        let result = measure(5, || {
            runs += 1;
            Ok(())
        })
        .unwrap();
        assert_eq!(runs, 5);
        assert_eq!(result["iterations"], 5);
        let wall = &result["wall_ms"];
        assert!(wall["min"].as_f64() <= wall["max"].as_f64());
    }

    #[test]
    fn calls_are_summed_per_tool() {
        let mut stats = Stats::default();
        stats.record("solve", Duration::from_millis(4));
        stats.record("solve", Duration::from_millis(2));
        let json = stats.to_json();
        let call = &json["tool_calls"][0];
        assert_eq!(call["tool"], "solve");
        assert_eq!(call["count"], 2);
        assert!((call["max_ms"].as_f64().unwrap() - 4.0).abs() < 1e-9);
        stats.reset_calls();
        assert_eq!(stats.to_json()["tool_calls"], json!([]));
    }
}

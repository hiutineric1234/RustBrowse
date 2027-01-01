//! On-demand counters for PIDs already identified by WebView2. No system-wide
//! process scans, renderer instrumentation, or process handles between samples.
use std::{
    collections::HashMap,
    mem::size_of,
    time::{Duration, Instant},
};
use windows::{
    core::Owned,
    Win32::{
        Foundation::FILETIME,
        System::{ProcessStatus::*, Threading::*},
    },
};

#[derive(Default, Debug, PartialEq, Eq, Clone, Copy)]
pub struct Report {
    /// Tenths of a percent of all logical processors. Needs two snapshots.
    pub cpu: Option<u16>,
    pub mib: Option<u32>,
    pub committed: bool,
    pub partial: bool,
}

#[derive(Clone, Copy, Default)]
struct Counters {
    born: u64,
    ticks: u64,
    resident: Option<u64>,
    commit: Option<u64>,
}
fn ticks(t: FILETIME) -> u64 {
    (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime)
}
impl Counters {
    fn read(pid: u32) -> Option<Self> {
        unsafe {
            let process =
                Owned::new(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?);
            let mut times = [FILETIME::default(); 4];
            GetProcessTimes(
                *process,
                &mut times[0],
                &mut times[1],
                &mut times[2],
                &mut times[3],
            )
            .ok()?;
            let mut result = Self {
                born: ticks(times[0]),
                ticks: ticks(times[2]).saturating_add(ticks(times[3])),
                ..Default::default()
            };
            let mut mem = PROCESS_MEMORY_COUNTERS_EX2 {
                cb: size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32,
                ..Default::default()
            };
            if K32GetProcessMemoryInfo(*process, (&raw mut mem).cast(), mem.cb).as_bool() {
                result.resident = Some(mem.PrivateWorkingSetSize as u64);
                result.commit = Some(mem.PrivateUsage as u64);
            } else {
                // Older Windows builds provide private committed bytes, which
                // include paged-out memory. Always label this separately.
                let mut old = PROCESS_MEMORY_COUNTERS_EX {
                    cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
                    ..Default::default()
                };
                if K32GetProcessMemoryInfo(*process, (&raw mut old).cast(), old.cb).as_bool() {
                    result.commit = Some(old.PrivateUsage as u64);
                }
            }
            Some(result)
        }
    }
    fn delta(self, previous: Option<&Self>) -> Option<u64> {
        let old = previous.filter(|p| p.born == self.born)?;
        self.ticks.checked_sub(old.ticks)
    }
}

#[derive(Default)]
pub struct Sampler {
    at: Option<Instant>,
    previous: HashMap<u32, Counters>,
}

fn tenths(ticks: u64, elapsed: Duration, cores: u32) -> Option<u16> {
    if cores == 0 || !(Duration::from_millis(250)..=Duration::from_secs(8)).contains(&elapsed) {
        return None;
    }
    // GetProcessTimes reports 100 ns units. Scale by 1000 to get tenths.
    let capacity = elapsed.as_nanos() * u128::from(cores);
    Some(((u128::from(ticks) * 100_000 + capacity / 2) / capacity).min(1000) as u16)
}

impl Sampler {
    pub fn measure(&mut self, groups: &[Vec<u32>]) -> Vec<Report> {
        let mut current = HashMap::new();
        for &pid in groups.iter().flatten() {
            current.entry(pid).or_insert_with(|| Counters::read(pid));
        }
        let now = Instant::now();
        let cores = unsafe { GetActiveProcessorCount(ALL_PROCESSOR_GROUPS) };
        self.finish(groups, current, now, cores)
    }

    fn finish(
        &mut self,
        groups: &[Vec<u32>],
        current: HashMap<u32, Option<Counters>>,
        now: Instant,
        cores: u32,
    ) -> Vec<Report> {
        let elapsed = self.at.map(|t| now.saturating_duration_since(t));
        let mut results = Vec::with_capacity(groups.len());
        for group in groups {
            let mut unique = group.clone();
            unique.sort_unstable();
            unique.dedup();
            let mut available = 0;
            let mut cpu = Some(0u64);
            let mut ram = Some(0u64);
            let mut commit = Some(0u64);
            for &pid in &unique {
                let Some(c) = current.get(&pid).copied().flatten() else {
                    continue;
                };
                available += 1;
                cpu = cpu.and_then(|n| n.checked_add(c.delta(self.previous.get(&pid))?));
                ram = ram.and_then(|n| n.checked_add(c.resident?));
                commit = commit.and_then(|n| n.checked_add(c.commit?));
            }
            results.push(if available == 0 {
                Report::default()
            } else {
                Report {
                    cpu: cpu.and_then(|n| tenths(n, elapsed?, cores)),
                    mib: ram.or(commit).map(|n| (n.div_ceil(1024 * 1024)) as u32),
                    committed: ram.is_none() && commit.is_some(),
                    partial: available != unique.len(),
                }
            });
        }
        self.at = Some(now);
        self.previous = current
            .into_iter()
            .filter_map(|(id, c)| Some((id, c?)))
            .collect();
        results
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cpu_uses_machine_capacity_and_actual_elapsed_time() {
        assert_eq!(tenths(20_000_000, Duration::from_secs(2), 4), Some(250));
        assert_eq!(tenths(0, Duration::from_secs(2), 4), Some(0));
        assert_eq!(tenths(1, Duration::ZERO, 8), None);
        assert_eq!(tenths(1, Duration::from_secs(600), 8), None);
        assert_eq!(tenths(1, Duration::from_secs(1), 0), None);
        assert_eq!(tenths(u64::MAX, Duration::from_secs(1), 1), Some(1000));
    }
    #[test]
    fn duplicate_ids_partial_reads_pid_reuse_and_shared_renderers() {
        let mut s = Sampler::default();
        let now = Instant::now();
        let groups = [vec![1, 1, 2], vec![2, 3], vec![3], vec![1]];
        let point = |born, ticks, resident| {
            Some(Counters {
                born,
                ticks,
                resident,
                commit: Some(5 << 20),
            })
        };
        let snapshot = |born, n| {
            HashMap::from([
                (1, point(born, n, Some(2 << 20))),
                (2, point(5, n, None)),
                (3, None),
            ])
        };
        let first = s.finish(&groups, snapshot(4, 0), now, 4);
        assert_eq!(first[0].cpu, None);
        assert_eq!(first[0].mib, Some(10));
        assert!(first[0].committed && !first[0].partial);
        assert!(first[1].partial);
        assert_eq!(first[2], Report::default());
        assert!(!first[3].committed);
        assert_eq!(first[3].mib, Some(2));
        let next = s.finish(
            &groups,
            snapshot(4, 10_000_000),
            now + Duration::from_secs(2),
            4,
        );
        assert_eq!(next[0].cpu, Some(250));
        assert_eq!(next[1].cpu, Some(125));
        let reused = s.finish(
            &groups,
            snapshot(17, 20_000_000),
            now + Duration::from_secs(4),
            4,
        );
        assert_eq!(reused[0].cpu, None);
        assert_eq!(reused[1].cpu, Some(125));
    }
    #[test]
    fn read_the_current_process_without_elevated_rights() {
        let report = Sampler::default().measure(&[vec![std::process::id()]])[0];
        assert!(report.mib.is_some_and(|n| n > 0), "{report:?}");
        assert!(!report.partial);
        assert!(report.cpu.is_none());
    }
}

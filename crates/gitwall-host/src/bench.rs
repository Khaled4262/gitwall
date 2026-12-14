//! `gitwall --bench [seconds]`: shows each built-in wallpaper in turn on every monitor, measures
//! what gitwall and its WebView2 processes use, writes the results to `gitwall-bench.txt` and
//! quits. Settings are left as they were. Run it before a release, on mains power.
use crate::feeds::{gpu_busy, gpu_counter};
use std::collections::VecDeque;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{CloseHandle, FILETIME};
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Performance::{PDH_HCOUNTER, PDH_HQUERY};
use windows::Win32::System::ProcessStatus::{
    GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
};
use windows::Win32::System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};

pub const FLAG: &str = "--bench";
/// Time for a wallpaper to load and settle before it is measured: WebView2 takes a few seconds
/// to start.
const SETTLE: Duration = Duration::from_secs(10);

pub enum Step {
    /// Show this wallpaper everywhere.
    Show(String),
    Wait,
    /// All measured: the report to save.
    Done(String),
}

/// When measuring began, the CPU time used until then, and the graphics card readings so far.
type Measuring = (Instant, u64, Vec<f64>);

pub struct Bench {
    queue: VecDeque<String>,
    length: Duration,
    gpu: Option<(PDH_HQUERY, PDH_HCOUNTER)>,
    /// The wallpaper showing, since when, and once it has settled, its measuring.
    current: Option<(String, Instant, Option<Measuring>)>,
    report: String,
}

impl Bench {
    /// `seconds` of measuring for each of `wallpapers`; `about` heads the report.
    pub fn new(wallpapers: Vec<String>, seconds: u64, about: String) -> Bench {
        let report = format!(
            "{about}\nCPU is a share of the whole processor, as in Task Manager, then of one core.\n\n\
             {:<22}{:>8}{:>10}{:>9}{:>10}\n",
            "wallpaper", "CPU", "one core", "GPU 3D", "memory"
        );
        Bench {
            queue: wallpapers.into(),
            length: Duration::from_secs(seconds),
            gpu: gpu_counter(),
            current: None,
            report,
        }
    }

    /// Called every tick: says what to do next.
    pub fn tick(&mut self) -> Step {
        let Some((id, shown, measuring)) = &mut self.current else {
            return match self.queue.pop_front() {
                Some(id) => {
                    self.current = Some((id.clone(), Instant::now(), None));
                    Step::Show(id)
                }
                None => Step::Done(std::mem::take(&mut self.report)),
            };
        };
        if shown.elapsed() < SETTLE {
            return Step::Wait;
        }
        let gpu = || self.gpu.map_or(0.0, |(q, c)| gpu_busy(q, c, Some(&family())));
        let Some((from, cpu, readings)) = measuring else {
            gpu(); // starts the graphics card's measuring period
            *measuring = Some((Instant::now(), cpu_time(), Vec::new()));
            return Step::Wait;
        };
        readings.push(gpu());
        if from.elapsed() < self.length {
            return Step::Wait;
        }
        let secs = from.elapsed().as_secs_f64();
        let cpu = (cpu_time() - *cpu) as f64 / 1e7 / secs * 100.0;
        let gpu = readings.iter().sum::<f64>() / readings.len().max(1) as f64;
        let memory = private_memory() / (1024 * 1024);
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get()) as f64;
        self.report += &format!("{id:<22}{:>7.2}%{cpu:>9.1}%{gpu:>8.1}%{memory:>7} MB\n", cpu / cores);
        self.current = None;
        Step::Wait
    }
}

/// gitwall and the processes it started (WebView2 and its helpers).
fn family() -> Vec<u32> {
    let mut family = vec![std::process::id()];
    let Ok(snapshot) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else { return family };
    let mut all = Vec::new();
    let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
    let mut more = unsafe { Process32FirstW(snapshot, &mut entry) }.is_ok();
    while more {
        all.push((entry.th32ProcessID, entry.th32ParentProcessID));
        more = unsafe { Process32NextW(snapshot, &mut entry) }.is_ok();
    }
    let _ = unsafe { CloseHandle(snapshot) };
    // Children, then their children, and so on.
    let mut i = 0;
    while i < family.len() {
        let parent = family[i];
        family.extend(all.iter().filter(|(pid, p)| *p == parent && *pid != parent).map(|(pid, _)| *pid));
        i += 1;
    }
    family
}

/// Each process in the family, open for reading its use.
fn each_process(mut f: impl FnMut(windows::Win32::Foundation::HANDLE)) {
    for pid in family() {
        if let Ok(h) = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) } {
            f(h);
            let _ = unsafe { CloseHandle(h) };
        }
    }
}

/// CPU time the family has used, in units of 100 ns.
fn cpu_time() -> u64 {
    let mut total = 0;
    each_process(|h| {
        let (mut a, mut b, mut kernel, mut user) = Default::default();
        if unsafe { GetProcessTimes(h, &mut a, &mut b, &mut kernel, &mut user) }.is_ok() {
            let ticks = |t: FILETIME| (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64;
            total += ticks(kernel) + ticks(user);
        }
    });
    total
}

/// Memory only the family uses, in bytes.
fn private_memory() -> u64 {
    let mut total = 0;
    each_process(|h| {
        let mut m = PROCESS_MEMORY_COUNTERS_EX::default();
        let size = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        if unsafe { GetProcessMemoryInfo(h, &mut m as *mut _ as *mut PROCESS_MEMORY_COUNTERS, size) }.is_ok() {
            total += m.PrivateUsage as u64;
        }
    });
    total
}

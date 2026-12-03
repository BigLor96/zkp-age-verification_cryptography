/// Peak resident memory of this process in MB (Windows: PeakWorkingSetSize).
#[cfg(windows)]
pub fn peak_mb() -> f64 {
    use windows_sys::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    unsafe {
        let mut c: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        let size = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        if GetProcessMemoryInfo(GetCurrentProcess(), &mut c, size) == 0 {
            return -1.0;
        }
        c.PeakWorkingSetSize as f64 / (1024.0 * 1024.0)
    }
}
#[cfg(not(windows))]
pub fn peak_mb() -> f64 {
    -1.0
}

/// median, 25th percentile, 75th percentile, min, max
pub fn quart(v: &mut Vec<f64>) -> (f64, f64, f64, f64, f64) {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let q = |p: f64| v[((p * (v.len() - 1) as f64) + 0.5) as usize];
    (q(0.5), q(0.25), q(0.75), v[0], v[v.len() - 1])
}

//! Phones have a few fast cores and many slow ones. Threads that share the work of one picture
//! have to wait for the slowest of them, so they should all be on fast cores.

use std::ffi::c_int;

unsafe extern "C" {
    fn sched_setaffinity(thread: c_int, size: usize, cores: *const u64) -> c_int;
}

const MOST: usize = 4;

/// Ties this thread, and all it starts from now on, to the fast cores, if there are any. Returns
/// how many threads make sense.
pub fn use_fast_ones() -> usize {
    let speeds: Vec<u32> = (0..64)
        .map_while(|i| {
            let path = format!("/sys/devices/system/cpu/cpu{i}/cpufreq/cpuinfo_max_freq");
            std::fs::read_to_string(path).ok()?.trim().parse().ok()
        })
        .collect();
    let (mask, threads) = fast(&speeds);
    if mask != 0 {
        tie(mask);
    }
    threads
}

pub fn use_all() {
    tie(u64::MAX);
}

fn tie(mask: u64) {
    // Android may forbid it, for example while the app is in the background. Then all stays as it
    // was, which only is slower.
    // SAFETY: one number of 64 cores.
    unsafe { sched_setaffinity(0, size_of::<u64>(), &mask) };
}

/// Which cores to use, or 0 for any, and how many threads.
fn fast(speeds: &[u32]) -> (u64, usize) {
    let mut sorted = speeds.to_vec();
    sorted.sort_unstable_by(|a, b| b.cmp(a));
    // One very fast core alone does not help two threads.
    let (Some(second), Some(slowest)) = (sorted.get(1), sorted.last()) else {
        return (0, 2);
    };
    if second == slowest {
        return (0, 2);
    }
    let mut mask = 0;
    for (i, _) in speeds.iter().enumerate().filter(|s| s.1 >= second) {
        mask |= 1 << i;
    }
    (mask, (mask.count_ones() as usize).min(MOST))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_the_fast_cores() {
        // Six slow and two fast ones, like the Unisoc T7250.
        assert_eq!(fast(&[16, 16, 16, 16, 16, 16, 18, 18]), (0b1100_0000, 2));
        // One very fast, three fast, four slow.
        assert_eq!(fast(&[10, 10, 10, 10, 24, 24, 24, 30]), (0b1111_0000, 4));
        assert_eq!(fast(&[20; 4]), (0, 2));
        assert_eq!(fast(&[]), (0, 2));
    }
}

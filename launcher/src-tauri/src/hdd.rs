//! Optional "HDD boost": read the game's largest data files one time, front to
//! back, so Windows keeps them in its file cache while the game loads. A hard
//! disk is far faster at one long sequential read than at the many small random
//! reads a cold start makes. This is read-only: nothing is written or changed.

use std::{
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
    thread,
};

const CHUNK: usize = 8 * 1024 * 1024;
const MIN_FILE: u64 = 64 * 1024 * 1024;
const MAX_BUDGET: u64 = 8 * 1024 * 1024 * 1024;
const MIN_FREE: u64 = 4 * 1024 * 1024 * 1024;
const MAX_DEPTH: usize = 6;

/// Start the background read. It stops by itself and never blocks the launcher.
pub fn start_prewarm(game_dir: PathBuf) {
    let _ = thread::Builder::new()
        .name("poi-hdd-boost".into())
        .spawn(move || {
            lower_priority();
            let budget = budget_bytes();
            if budget > 0 {
                read_files(&game_dir, budget);
            }
        });
}

/// Use at most 40% of the memory that is free right now, capped at 8 GiB, and
/// do nothing when less than 4 GiB is free so the game never has to compete.
fn budget_bytes() -> u64 {
    match free_memory() {
        Some(free) if free >= MIN_FREE => (free / 10 * 4).min(MAX_BUDGET),
        Some(_) => 0,
        None => 2 * 1024 * 1024 * 1024,
    }
}

#[cfg(windows)]
fn free_memory() -> Option<u64> {
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut status = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: `status` is a valid, correctly sized MEMORYSTATUSEX.
    unsafe { GlobalMemoryStatusEx(&mut status).ok()? };
    Some(status.ullAvailPhys)
}

#[cfg(not(windows))]
fn free_memory() -> Option<u64> {
    None
}

/// Run this thread at background priority so its disk reads yield to the game's own.
#[cfg(windows)]
fn lower_priority() {
    use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN};
    // SAFETY: the pseudo handle of the current thread is always valid.
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN);
    }
}

#[cfg(not(windows))]
fn lower_priority() {}

/// Large files under `dir`, sorted by path so reads follow the on-disk order
/// the archive writer normally produces.
fn collect(dir: &Path, depth: usize, out: &mut Vec<(PathBuf, u64)>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = entry.metadata() else { continue };
        if meta.is_dir() {
            if depth < MAX_DEPTH {
                collect(&path, depth + 1, out);
            }
        } else if meta.is_file() && meta.len() >= MIN_FILE {
            out.push((path, meta.len()));
        }
    }
}

fn read_files(dir: &Path, mut budget: u64) {
    let mut files = Vec::new();
    collect(dir, 0, &mut files);
    files.sort();
    let mut buffer = vec![0u8; CHUNK];
    for (path, len) in files {
        if len > budget {
            continue;
        }
        let Ok(mut file) = File::open(&path) else { continue };
        let mut read = 0u64;
        while let Ok(count) = file.read(&mut buffer) {
            if count == 0 {
                break;
            }
            read += count as u64;
            // Stop at once when memory gets tight, so the game never has to compete.
            if matches!(free_memory(), Some(free) if free < MIN_FREE) {
                return;
            }
        }
        budget = budget.saturating_sub(read);
        if budget == 0 {
            break;
        }
    }
}

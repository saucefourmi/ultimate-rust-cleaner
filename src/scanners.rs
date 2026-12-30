use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

use crate::models::{DashboardSummary, DiskInfo, ScanOptions, ScanReport};
use crate::platform::desktop_platform_context;

pub fn list_disks() -> Vec<DiskInfo> {
    let disks = sysinfo::Disks::new_with_refreshed_list();
    let mut out: Vec<DiskInfo> = disks
        .iter()
        .map(|d| {
            let name = d.name().to_string_lossy().trim().to_string();
            let mount = d.mount_point().to_path_buf();
            let display_name = if name.is_empty() {
                mount.display().to_string()
            } else {
                format!("{name} ({})", mount.display())
            };
            DiskInfo {
                name: display_name,
                mount,
                total: d.total_space(),
                available: d.available_space(),
            }
        })
        .collect();
    out.sort_by(|a, b| a.mount.cmp(&b.mount));
    out
}

pub fn scan(
    options: &ScanOptions,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(usize, String, Option<f32>),
) -> ScanReport {
    let ctx = desktop_platform_context();
    cleaner_core::scanners::scan(options, &ctx, cancel, on_progress)
}

pub fn scan_dashboard_summary(
    excluded_dirs: &[PathBuf],
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(usize, String, Option<f32>),
) -> DashboardSummary {
    let ctx = desktop_platform_context();
    let disks = list_disks();
    cleaner_core::scanners::scan_dashboard_summary(disks, excluded_dirs, &ctx, cancel, on_progress)
}

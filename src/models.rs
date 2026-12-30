pub use cleaner_core::models::*;

pub enum WorkerMsg {
    Progress {
        scanned: usize,
        stage: String,
        fraction: Option<f32>,
    },
    ScanDone(ScanReport),
    ActionDone(ActionReport),
    DashboardDone(DashboardSummary),
    StartupDone(Vec<crate::startup::StartupEntry>),
    StartupToggled {
        action_label: String,
        result: Result<String, String>,
        entries: Vec<crate::startup::StartupEntry>,
    },
}

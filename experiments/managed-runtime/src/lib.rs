pub mod agent;
pub mod codex_guard;
pub mod compatibility;
pub mod config;
pub mod doctor;
pub mod git;
pub mod guard;
pub mod inbox;
pub mod opencode;
pub mod policy;
pub mod process;
pub mod review;
pub mod store;

pub fn timestamp() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        .try_into()
        .unwrap_or(i64::MAX)
}

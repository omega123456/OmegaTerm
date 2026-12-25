use std::time::Duration;

const SECONDS_IN_MINUTE: u64 = 60;
const MINUTES_IN_HOUR: u64 = 60;

pub fn elapsed_text(elapsed: Duration) -> String {
    let all_seconds = elapsed.as_secs();
    let seconds = all_seconds % SECONDS_IN_MINUTE;
    let all_minutes = all_seconds / SECONDS_IN_MINUTE;
    let minutes = all_minutes % MINUTES_IN_HOUR;
    let hours = all_minutes / MINUTES_IN_HOUR;
    if hours > 0 {
        return format!("{hours}h {minutes}m");
    }
    if minutes > 0 {
        return format!("{minutes}m {seconds}s");
    }
    format!("{seconds}s")
}

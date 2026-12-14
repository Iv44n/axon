use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn epoch() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// The local hour and minute (`std` does not know the time zone): Windows asks the system, in `os/windows.rs`.
#[cfg(windows)]
pub use super::windows::local_hm;

/// The local hour and minute: the time zone's offset comes from our own reader of the zone files (`tz.rs`).
#[cfg(target_os = "linux")]
pub fn local_hm() -> (u32, u32) {
    let t = epoch();
    let s = (t + i64::from(super::tz::offset(t))).rem_euclid(86_400);
    ((s / 3600) as u32, (s / 60 % 60) as u32)
}

/// How long until the minute changes: when the time chip has to be repainted.
pub fn until_next_minute() -> Duration {
    Duration::from_secs(60 - epoch().rem_euclid(60) as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_local_time_is_a_real_time() {
        let (h, m) = local_hm();
        assert!(h < 24 && m < 60);
        assert!((1..=60).contains(&until_next_minute().as_secs()));
    }
}

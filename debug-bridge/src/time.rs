use chrono::{Local, TimeZone};

const WIRE_TIME_FORMAT: &str = "%Y%m%d-%H%M%S";

pub fn now_wire_time() -> String {
    format_epoch_ms(now_epoch_ms())
}

pub fn now_epoch_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

pub fn format_epoch_ms(epoch_ms: i64) -> String {
    Local
        .timestamp_millis_opt(epoch_ms)
        .single()
        .map(|dt| dt.format(WIRE_TIME_FORMAT).to_string())
        .unwrap_or_default()
}

pub fn parse_wire_time(value: &str) -> Option<i64> {
    chrono::NaiveDateTime::parse_from_str(value, WIRE_TIME_FORMAT)
        .ok()
        .and_then(|dt| Local.from_local_datetime(&dt).single())
        .map(|dt| dt.timestamp_millis())
}

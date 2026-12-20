//! 한국 시간(Asia/Seoul) 기준 날짜/시간 유틸.
//! 기기 시간대나 UTC 기준 날짜를 쓰면 한국 시간 00:00~09:00 사이에는 어제 날짜가 됩니다.
//! 대한민국은 서머타임이 없어 항상 UTC+9 입니다.

const SEOUL_OFFSET_MS: f64 = 9.0 * 60.0 * 60.0 * 1000.0;

fn seoul_shifted(now_ms: f64) -> js_sys::Date {
    js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(now_ms + SEOUL_OFFSET_MS))
}

fn pad2(n: u32) -> String {
    format!("{:02}", n)
}

/// 한국 시간 기준 오늘 날짜 'YYYY-MM-DD'
pub fn seoul_today() -> String {
    let d = seoul_shifted(js_sys::Date::now());
    format!(
        "{:04}-{}-{}",
        d.get_utc_full_year(),
        pad2(d.get_utc_month() + 1),
        pad2(d.get_utc_date())
    )
}

/// 한국 시간 기준 현재 시각 'HH:MM'
pub fn seoul_now_time() -> String {
    let d = seoul_shifted(js_sys::Date::now());
    format!("{}:{}", pad2(d.get_utc_hours()), pad2(d.get_utc_minutes()))
}

/// 'YYYY-MM-DD' 에 일수를 더한 'YYYY-MM-DD' (달력 날짜 연산, 시간대 영향 없음)
pub fn add_days(ymd: &str, days: i64) -> String {
    let base = js_sys::Date::parse(&format!("{}T00:00:00Z", ymd));
    let ms = base + (days as f64) * 86_400_000.0;
    let dt = js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(ms));
    format!(
        "{:04}-{}-{}",
        dt.get_utc_full_year(),
        pad2(dt.get_utc_month() + 1),
        pad2(dt.get_utc_date())
    )
}

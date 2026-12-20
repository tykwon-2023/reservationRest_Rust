//! Firebase 연동 (REST API, 순수 Rust/WASM)
//!
//! 기존 Vue 앱과 같은 Firebase 프로젝트 reservationrest-55074 를 사용합니다.
//! - Firestore REST: documents, :runQuery, :commit (원자적 배치)
//! - Firebase Auth REST: accounts:signInWithPassword, securetoken 토큰 갱신
//!
//! 데이터 구조 (Vue 앱과 100% 동일)
//! - phones/{휴대폰숫자}/reservations/{id} : 예약 본문
//! - slots/{날짜_시간_테이블번호}           : 테이블 잠금 (번호는 0~4, 시간당 5테이블)
//! - counters/{YYYYMMDD}                  : 날짜별 예약번호 순번 (예약번호 = YYYYMMDD-NNNN)

use std::collections::HashMap;

use gloo_net::http::Request;
use serde_json::{json, Value};

// Firebase Web SDK 설정 (공개되어도 안전한 값입니다. 보안은 firestore.rules 가 담당합니다.)
pub const API_KEY: &str = "AIzaSyCUGyAV4EVEcNSvEBYKmGVIxrg4bRY5Ikc";
pub const PROJECT_ID: &str = "reservationrest-55074";

pub const TIME_SLOTS: [&str; 12] = [
    "11:30", "12:00", "12:30", "13:00", "13:30", "17:30", "18:00", "18:30", "19:00", "19:30",
    "20:00", "20:30",
];
pub const TABLES_PER_SLOT: usize = 5;

pub fn phone_key_of(phone: &str) -> String {
    phone.chars().filter(|c| c.is_ascii_digit()).collect()
}

pub fn lock_id_of(date: &str, time: &str, n: usize) -> String {
    format!("{}_{}_{}", date, time, n)
}

fn docs_base() -> String {
    format!("projects/{}/databases/(default)/documents", PROJECT_ID)
}

fn api_base() -> String {
    format!(
        "https://firestore.googleapis.com/v1/projects/{}/databases/(default)/documents",
        PROJECT_ID
    )
}

/// 오류 코드는 Vue(Firebase SDK) 코드와 맞춰 관리자 화면의 메시지 분기에 사용합니다.
/// 'timeout' | 'permission-denied' | 'unavailable' | 'unauthenticated' | 'taken' | 'full' | 기타
#[derive(Clone, Debug, PartialEq)]
pub struct FsError {
    pub code: String,
    pub message: String,
}

impl FsError {
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        Self { code: code.to_string(), message: message.into() }
    }
    pub fn is_taken(&self) -> bool {
        self.code == "taken"
    }
}

impl std::fmt::Display for FsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

fn status_to_code(status: u16, body: &Value) -> String {
    let s = body
        .get("error")
        .and_then(|e| e.get("status"))
        .and_then(|s| s.as_str())
        .unwrap_or("");
    match s {
        "PERMISSION_DENIED" => "permission-denied".into(),
        "UNAVAILABLE" => "unavailable".into(),
        "UNAUTHENTICATED" => "unauthenticated".into(),
        "FAILED_PRECONDITION" => "failed-precondition".into(),
        "ALREADY_EXISTS" => "already-exists".into(),
        "ABORTED" => "aborted".into(),
        "NOT_FOUND" => "not-found".into(),
        _ => match status {
            401 => "unauthenticated".into(),
            403 => "permission-denied".into(),
            404 => "not-found".into(),
            409 => "aborted".into(),
            503 => "unavailable".into(),
            _ => format!("http-{}", status),
        },
    }
}

async fn send(builder: gloo_net::http::RequestBuilder, body: Option<Value>) -> Result<Value, FsError> {
    let req = match body {
        Some(b) => builder.body(b.to_string()),
        None => builder.body(wasm_bindgen::JsValue::NULL),
    }
    .map_err(|e| FsError::new("unavailable", e.to_string()))?;
    let resp = req
        .send()
        .await
        .map_err(|e| FsError::new("unavailable", e.to_string()))?;
    let status = resp.status();
    let text = resp.text().await.unwrap_or_default();
    let value: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    if !(200..300).contains(&status) {
        let msg = value
            .get("error")
            .and_then(|e| e.get("message"))
            .and_then(|m| m.as_str())
            .unwrap_or("")
            .to_string();
        return Err(FsError { code: status_to_code(status, &value), message: msg });
    }
    Ok(value)
}

async fn post(url: &str, token: Option<&str>, body: Value) -> Result<Value, FsError> {
    let mut req = Request::post(url).header("Content-Type", "application/json");
    if let Some(t) = token {
        req = req.header("Authorization", &format!("Bearer {}", t));
    }
    send(req, Some(body)).await
}

async fn get(url: &str, token: Option<&str>) -> Result<Value, FsError> {
    let mut req = Request::get(url);
    if let Some(t) = token {
        req = req.header("Authorization", &format!("Bearer {}", t));
    }
    send(req, None).await
}

// ---------------- 값 변환 ----------------

fn s(v: &str) -> Value {
    json!({ "stringValue": v })
}

/// Firestore 문서 fields → 평평한 JSON 객체
fn fields_to_json(fields: &Value) -> serde_json::Map<String, Value> {
    let mut out = serde_json::Map::new();
    if let Some(obj) = fields.as_object() {
        for (k, v) in obj {
            out.insert(k.clone(), fs_value_to_json(v));
        }
    }
    out
}

fn fs_value_to_json(v: &Value) -> Value {
    if let Some(x) = v.get("stringValue") {
        return x.clone();
    }
    if let Some(x) = v.get("integerValue") {
        let n = x.as_i64().or_else(|| x.as_str().and_then(|t| t.parse::<i64>().ok()));
        return n.map(|n| json!(n)).unwrap_or(Value::Null);
    }
    if let Some(x) = v.get("doubleValue") {
        return x.clone();
    }
    if let Some(x) = v.get("booleanValue") {
        return x.clone();
    }
    if let Some(x) = v.get("timestampValue") {
        return x.clone();
    }
    if v.get("nullValue").is_some() {
        return Value::Null;
    }
    if let Some(x) = v.get("mapValue") {
        return Value::Object(fields_to_json(x.get("fields").unwrap_or(&Value::Null)));
    }
    if let Some(x) = v.get("arrayValue") {
        let arr = x
            .get("values")
            .and_then(|a| a.as_array())
            .map(|a| a.iter().map(fs_value_to_json).collect())
            .unwrap_or_default();
        return Value::Array(arr);
    }
    Value::Null
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Reservation {
    pub id: String,
    pub path: String,
    pub date: String,
    pub time: String,
    pub people: i64,
    pub name: String,
    pub phone: String,
    pub phone_key: String,
    pub request: String,
    pub status: String,
    pub lock_id: String,
    pub created_at: String,
}

fn doc_to_reservation(doc: &Value) -> Reservation {
    let name = doc.get("name").and_then(|n| n.as_str()).unwrap_or("");
    let rel = name.split("/documents/").nth(1).unwrap_or(name).to_string();
    let id = rel.rsplit('/').next().unwrap_or("").to_string();
    let f = fields_to_json(doc.get("fields").unwrap_or(&Value::Null));
    let get_s = |k: &str| f.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    let people = f
        .get("people")
        .map(|v| v.as_i64().or_else(|| v.as_str().and_then(|t| t.parse().ok())).unwrap_or(0))
        .unwrap_or(0);
    let mut phone_key = get_s("phoneKey");
    if phone_key.is_empty() {
        // 경로 phones/{phoneKey}/reservations/{id} 에서 보정
        let parts: Vec<&str> = rel.split('/').collect();
        if parts.len() >= 2 && parts[0] == "phones" {
            phone_key = parts[1].to_string();
        }
    }
    Reservation {
        id,
        path: rel,
        date: get_s("date"),
        time: get_s("time"),
        people,
        name: get_s("name"),
        phone: get_s("phone"),
        phone_key,
        request: get_s("request"),
        status: get_s("status"),
        lock_id: get_s("lockId"),
        created_at: get_s("createdAt"),
    }
}

fn sort_by_datetime(list: &mut [Reservation]) {
    list.sort_by(|a, b| (&a.date, &a.time).cmp(&(&b.date, &b.time)));
}

// ---------------- 예약 (손님) ----------------

/// 선택한 날짜의 시간대별 예약된 테이블 수 { '12:00': 3 }
pub async fn load_availability(date: &str) -> Result<HashMap<String, usize>, FsError> {
    let url = format!("{}:runQuery?key={}", api_base(), API_KEY);
    let body = json!({
        "structuredQuery": {
            "from": [{ "collectionId": "slots" }],
            "where": { "fieldFilter": {
                "field": { "fieldPath": "date" },
                "op": "EQUAL",
                "value": { "stringValue": date }
            }}
        }
    });
    let res = post(&url, None, body).await?;
    let mut map: HashMap<String, usize> = HashMap::new();
    if let Some(rows) = res.as_array() {
        for row in rows {
            if let Some(doc) = row.get("document") {
                let f = fields_to_json(doc.get("fields").unwrap_or(&Value::Null));
                if let Some(t) = f.get("time").and_then(|t| t.as_str()) {
                    *map.entry(t.to_string()).or_insert(0) += 1;
                }
            }
        }
    }
    Ok(map)
}

pub fn remaining(taken: &HashMap<String, usize>, time: &str) -> usize {
    TABLES_PER_SLOT.saturating_sub(*taken.get(time).unwrap_or(&0))
}

#[derive(Clone, Debug, PartialEq)]
pub struct NewReservation {
    pub date: String,
    pub time: String,
    pub people: i64,
    pub name: String,
    pub phone: String,
    pub request: String,
}

/// 잠금 문서 존재 여부 (공개 읽기 가능)
async fn lock_exists(lock_id: &str) -> Result<bool, FsError> {
    let url = format!("{}/slots/{}?key={}", api_base(), lock_id, API_KEY);
    match get(&url, None).await {
        Ok(_) => Ok(true),
        Err(e) if e.code == "not-found" => Ok(false),
        Err(e) => Err(e),
    }
}

/// 날짜별 예약번호 순번 counters/{YYYYMMDD}
struct CounterState {
    /// 현재 저장된 seq (문서가 없으면 0)
    seq: i64,
    exists: bool,
    /// 문서가 있을 때의 updateTime (낙관적 동시성 사전조건)
    update_time: String,
}

async fn read_counter(date_key: &str) -> Result<CounterState, FsError> {
    let url = format!("{}/counters/{}?key={}", api_base(), date_key, API_KEY);
    match get(&url, None).await {
        Ok(doc) => {
            let seq = doc
                .get("fields")
                .and_then(|f| f.get("seq"))
                .and_then(|v| v.get("integerValue"))
                .and_then(|v| v.as_str().and_then(|t| t.parse::<i64>().ok()).or_else(|| v.as_i64()))
                .unwrap_or(0);
            let update_time = doc.get("updateTime").and_then(|t| t.as_str()).unwrap_or("").to_string();
            Ok(CounterState { seq, exists: true, update_time })
        }
        Err(e) if e.code == "not-found" => Ok(CounterState { seq: 0, exists: false, update_time: String::new() }),
        Err(e) => Err(e),
    }
}

/// 예약번호 형식: YYYYMMDD-NNNN (예: 20261220-0001). 10000 이상이면 자릿수가 자연스럽게 늘어남
pub fn reservation_id_of(date_key: &str, seq: i64) -> String {
    format!("{}-{:04}", date_key, seq)
}

enum BookAttempt {
    Ok(String),
    /// 이 테이블 번호는 이미 사용 중 → 다음 번호
    Taken,
    /// 동시에 다른 예약이 순번을 먼저 가져감 → 같은 번호로 다시 시도
    Conflict,
}

/// 한 테이블 번호에 대해: 잠금/순번 확인 → 순번 + 잠금 + 예약을 한 번의 원자적 배치 커밋
/// (Firestore REST 의 읽기/쓰기 트랜잭션 beginTransaction 은 이 프로젝트 규칙에서 비로그인 사용자에게
///  허용되지 않아, 같은 원자성을 보장하는 배치 커밋 + currentDocument 사전조건을 사용합니다.
///  규칙상 잠금 문서가 이미 있으면 커밋 전체가 거부되므로 같은 테이블이 중복 예약되지 않고,
///  순번 문서는 읽은 시점 이후 바뀌지 않았을 때만 쓰이므로 예약번호가 중복되지 않습니다.)
async fn try_book(data: &NewReservation, phone_key: &str, n: usize, date_key: &str) -> Result<BookAttempt, FsError> {
    let lock_id = lock_id_of(&data.date, &data.time, n);
    if lock_exists(&lock_id).await? {
        return Ok(BookAttempt::Taken);
    }
    let counter = read_counter(date_key).await?;
    let next_seq = counter.seq + 1;
    let res_id = reservation_id_of(date_key, next_seq);
    let counter_precondition = if counter.exists {
        if counter.update_time.is_empty() {
            json!({ "exists": true })
        } else {
            json!({ "updateTime": counter.update_time })
        }
    } else {
        json!({ "exists": false })
    };
    let url = format!("{}:commit?key={}", api_base(), API_KEY);
    let body = json!({
        "writes": [
            {
                "update": {
                    "name": format!("{}/counters/{}", docs_base(), date_key),
                    "fields": { "seq": { "integerValue": next_seq.to_string() } }
                },
                "currentDocument": counter_precondition
            },
            {
                "update": {
                    "name": format!("{}/slots/{}", docs_base(), lock_id),
                    "fields": {
                        "date": s(&data.date),
                        "time": s(&data.time),
                        "n": { "integerValue": n.to_string() }
                    }
                },
                "currentDocument": { "exists": false }
            },
            {
                "update": {
                    "name": format!("{}/phones/{}/reservations/{}", docs_base(), phone_key, res_id),
                    "fields": {
                        "date": s(&data.date),
                        "time": s(&data.time),
                        "people": { "integerValue": data.people.to_string() },
                        "name": s(&data.name),
                        "phone": s(&data.phone),
                        "phoneKey": s(phone_key),
                        "request": s(&data.request),
                        "status": s("confirmed"),
                        "lockId": s(&lock_id)
                    }
                },
                "currentDocument": { "exists": false },
                "updateTransforms": [
                    { "fieldPath": "createdAt", "setToServerValue": "REQUEST_TIME" }
                ]
            }
        ]
    });
    match post(&url, None, body).await {
        Ok(_) => Ok(BookAttempt::Ok(res_id)),
        Err(e) => {
            if !matches!(
                e.code.as_str(),
                "permission-denied" | "failed-precondition" | "already-exists" | "aborted"
            ) {
                return Err(e);
            }
            // 동시에 같은 테이블을 잡은 경우: 잠금이 생겼으면 다음 번호로
            if lock_exists(&lock_id).await.unwrap_or(false) {
                return Ok(BookAttempt::Taken);
            }
            // 잠금은 그대로인데 순번이 바뀌었으면 다른 예약과의 순번 충돌 → 다시 시도
            if let Ok(now) = read_counter(date_key).await {
                if now.exists != counter.exists || now.update_time != counter.update_time {
                    return Ok(BookAttempt::Conflict);
                }
            }
            Err(e)
        }
    }
}

const MAX_CONFLICT_RETRIES: usize = 8;

/// 예약 추가. 비어있는 테이블 번호를 순서대로 시도. 성공 시 예약번호(YYYYMMDD-NNNN) 반환
pub async fn add_reservation(data: &NewReservation) -> Result<String, FsError> {
    let phone_key = phone_key_of(&data.phone);
    let date_key = data.date.replace('-', "");
    let mut conflicts = 0usize;
    let mut n = 0usize;
    while n < TABLES_PER_SLOT {
        match try_book(data, &phone_key, n, &date_key).await? {
            BookAttempt::Ok(id) => return Ok(id),
            BookAttempt::Taken => n += 1,
            BookAttempt::Conflict => {
                conflicts += 1;
                if conflicts > MAX_CONFLICT_RETRIES {
                    return Err(FsError::new(
                        "aborted",
                        "동시에 처리 중인 예약이 많습니다. 잠시 후 다시 시도해 주세요.",
                    ));
                }
            }
        }
    }
    Err(FsError::new("full", "선택한 시간은 예약이 마감되었습니다."))
}

/// /^01\d{8,9}$/
pub fn is_valid_phone_key(k: &str) -> bool {
    k.starts_with("01") && (k.len() == 10 || k.len() == 11) && k.chars().all(|c| c.is_ascii_digit())
}

/// 휴대폰 번호로 예약 조회
pub async fn find_by_phone(phone: &str) -> Result<Vec<Reservation>, FsError> {
    let phone_key = phone_key_of(phone);
    if !is_valid_phone_key(&phone_key) {
        return Ok(vec![]);
    }
    let mut list = vec![];
    let mut page_token = String::new();
    loop {
        let mut url = format!(
            "{}/phones/{}/reservations?pageSize=300&key={}",
            api_base(),
            phone_key,
            API_KEY
        );
        if !page_token.is_empty() {
            url.push_str(&format!("&pageToken={}", page_token));
        }
        let res = get(&url, None).await?;
        if let Some(docs) = res.get("documents").and_then(|d| d.as_array()) {
            list.extend(docs.iter().map(doc_to_reservation));
        }
        match res.get("nextPageToken").and_then(|t| t.as_str()) {
            Some(t) if !t.is_empty() => page_token = t.to_string(),
            _ => break,
        }
    }
    sort_by_datetime(&mut list);
    Ok(list)
}

/// 예약 취소(손님): 상태를 cancelled 로 + 잠금 삭제 (한 번의 배치 커밋)
pub async fn cancel_reservation(r: &Reservation) -> Result<(), FsError> {
    let url = format!("{}:commit?key={}", api_base(), API_KEY);
    let body = json!({
        "writes": [
            {
                "update": {
                    "name": format!("{}/phones/{}/reservations/{}", docs_base(), r.phone_key, r.id),
                    "fields": { "status": s("cancelled") }
                },
                "updateMask": { "fieldPaths": ["status"] }
            },
            { "delete": format!("{}/slots/{}", docs_base(), r.lock_id) }
        ]
    });
    post(&url, None, body).await.map(|_| ())
}

// ---------------- 인증 (관리자) ----------------

#[derive(Clone, Debug, PartialEq)]
pub struct AdminUser {
    pub email: String,
    pub id_token: String,
    pub refresh_token: String,
    /// 만료 시각 (epoch ms)
    pub expires_at: f64,
}

const STORAGE_KEY: &str = "reservationRest_Rust.admin";

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

fn save_session(u: &AdminUser) {
    if let Some(st) = storage() {
        let v = json!({ "email": u.email, "refreshToken": u.refresh_token }).to_string();
        let _ = st.set_item(STORAGE_KEY, &v);
    }
}

pub fn clear_session() {
    if let Some(st) = storage() {
        let _ = st.remove_item(STORAGE_KEY);
    }
}

fn load_refresh_token() -> Option<(String, String)> {
    let st = storage()?;
    let raw = st.get_item(STORAGE_KEY).ok().flatten()?;
    let v: Value = serde_json::from_str(&raw).ok()?;
    let rt = v.get("refreshToken")?.as_str()?.to_string();
    let email = v.get("email").and_then(|e| e.as_str()).unwrap_or("").to_string();
    Some((rt, email))
}

async fn auth_post(url: &str, content_type: &str, body: String) -> Result<Value, FsError> {
    let resp = Request::post(url)
        .header("Content-Type", content_type)
        .body(body)
        .map_err(|e| FsError::new("unavailable", e.to_string()))?
        .send()
        .await
        .map_err(|e| FsError::new("unavailable", e.to_string()))?;
    let status = resp.status();
    let text = resp.text().await.unwrap_or_default();
    let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    if !(200..300).contains(&status) {
        let msg = v
            .get("error")
            .and_then(|e| e.get("message"))
            .and_then(|m| m.as_str())
            .unwrap_or("")
            .to_string();
        return Err(FsError::new(&format!("auth-{}", status), msg));
    }
    Ok(v)
}

fn expires_in_of(v: &Value, key: &str) -> f64 {
    v.get(key)
        .and_then(|e| e.as_str())
        .and_then(|e| e.parse().ok())
        .unwrap_or(3600.0)
}

pub async fn sign_in(email: &str, password: &str) -> Result<AdminUser, FsError> {
    let url = format!(
        "https://identitytoolkit.googleapis.com/v1/accounts:signInWithPassword?key={}",
        API_KEY
    );
    let v = auth_post(
        &url,
        "application/json",
        json!({ "email": email, "password": password, "returnSecureToken": true }).to_string(),
    )
    .await?;
    let user = AdminUser {
        email: v.get("email").and_then(|e| e.as_str()).unwrap_or(email).to_string(),
        id_token: v.get("idToken").and_then(|e| e.as_str()).unwrap_or("").to_string(),
        refresh_token: v.get("refreshToken").and_then(|e| e.as_str()).unwrap_or("").to_string(),
        expires_at: js_sys::Date::now() + expires_in_of(&v, "expiresIn") * 1000.0,
    };
    save_session(&user);
    Ok(user)
}

/// refresh token 으로 ID 토큰 갱신
pub async fn refresh_id_token(refresh_token: &str, email_hint: &str) -> Result<AdminUser, FsError> {
    let url = format!("https://securetoken.googleapis.com/v1/token?key={}", API_KEY);
    let body = format!(
        "grant_type=refresh_token&refresh_token={}",
        js_sys::encode_uri_component(refresh_token).as_string().unwrap_or_default()
    );
    let v = auth_post(&url, "application/x-www-form-urlencoded", body).await?;
    let id_token = v.get("id_token").and_then(|e| e.as_str()).unwrap_or("").to_string();
    // 이메일은 ID 토큰(JWT) payload 에서 읽음
    let email = jwt_email(&id_token).unwrap_or_else(|| email_hint.to_string());
    let user = AdminUser {
        email,
        id_token,
        refresh_token: v
            .get("refresh_token")
            .and_then(|e| e.as_str())
            .unwrap_or(refresh_token)
            .to_string(),
        expires_at: js_sys::Date::now() + expires_in_of(&v, "expires_in") * 1000.0,
    };
    save_session(&user);
    Ok(user)
}

fn jwt_email(token: &str) -> Option<String> {
    let payload = token.split('.').nth(1)?;
    let mut b64 = payload.replace('-', "+").replace('_', "/");
    while b64.len() % 4 != 0 {
        b64.push('=');
    }
    let decoded = web_sys::window()?.atob(&b64).ok()?;
    // atob 결과는 latin1 문자열 → UTF-8 로 복원
    let bytes: Vec<u8> = decoded.chars().map(|c| c as u8).collect();
    let text = String::from_utf8_lossy(&bytes);
    let v: Value = serde_json::from_str(&text).ok()?;
    v.get("email").and_then(|e| e.as_str()).map(|e| e.to_string())
}

/// 저장된 세션 복원 (없으면 None)
pub async fn restore_session() -> Option<AdminUser> {
    let (rt, email) = load_refresh_token()?;
    match refresh_id_token(&rt, &email).await {
        Ok(u) => Some(u),
        Err(e) if e.code == "unavailable" => None,
        Err(_) => {
            clear_session();
            None
        }
    }
}

/// 유효한 ID 토큰을 가진 사용자 (만료 1분 전이면 갱신)
pub async fn fresh_user(u: &AdminUser) -> Result<AdminUser, FsError> {
    if js_sys::Date::now() < u.expires_at - 60_000.0 {
        Ok(u.clone())
    } else {
        refresh_id_token(&u.refresh_token, &u.email).await
    }
}

// ---------------- 관리자 ----------------

/// 예약 목록 조회 (collectionGroup). date 가 '' 이면 전체 날짜.
pub async fn admin_load(id_token: &str, date: &str) -> Result<Vec<Reservation>, FsError> {
    let mut list = vec![];
    let mut offset = 0usize;
    loop {
        let url = format!("{}:runQuery?key={}", api_base(), API_KEY);
        let mut q = json!({
            "from": [{ "collectionId": "reservations", "allDescendants": true }],
            "orderBy": [{ "field": { "fieldPath": "__name__" }, "direction": "ASCENDING" }],
            "limit": 300,
            "offset": offset
        });
        if !date.is_empty() {
            q["where"] = json!({ "fieldFilter": {
                "field": { "fieldPath": "date" },
                "op": "EQUAL",
                "value": { "stringValue": date }
            }});
        }
        let res = post(&url, Some(id_token), json!({ "structuredQuery": q })).await?;
        let mut count = 0;
        if let Some(rows) = res.as_array() {
            for row in rows {
                if let Some(doc) = row.get("document") {
                    list.push(doc_to_reservation(doc));
                    count += 1;
                }
            }
        }
        if count < 300 {
            break;
        }
        offset += count;
    }
    sort_by_datetime(&mut list);
    Ok(list)
}

/// 관리자 상태 변경: 'cancelled' | 'done' | 'confirmed'
pub async fn admin_set_status(id_token: &str, r: &Reservation, status: &str) -> Result<(), FsError> {
    let url = format!("{}:commit?key={}", api_base(), API_KEY);
    let mut writes = vec![json!({
        "update": {
            "name": format!("{}/phones/{}/reservations/{}", docs_base(), r.phone_key, r.id),
            "fields": { "status": s(status) }
        },
        "updateMask": { "fieldPaths": ["status"] }
    })];
    if status == "cancelled" {
        writes.push(json!({ "delete": format!("{}/slots/{}", docs_base(), r.lock_id) }));
    }
    post(&url, Some(id_token), json!({ "writes": writes })).await.map(|_| ())
}

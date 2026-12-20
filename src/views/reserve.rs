use std::collections::HashMap;

use yew::prelude::*;
use yew_router::prelude::*;

use super::input_value;
use crate::app::Route;
use crate::firebase::{self, NewReservation, TIME_SLOTS};
use crate::seoul_date::{add_days, seoul_now_time, seoul_today};

/// /^01[0-9]-?\d{3,4}-?\d{4}$/ 와 동일하게 판정
fn valid_phone(p: &str) -> bool {
    let b = p.as_bytes();
    if b.len() < 3 || b[0] != b'0' || b[1] != b'1' || !b[2].is_ascii_digit() {
        return false;
    }
    let mut rest = &b[3..];
    if rest.first() == Some(&b'-') {
        rest = &rest[1..];
    }
    let digits = rest.iter().take_while(|c| c.is_ascii_digit()).count();
    for mid in [4usize, 3usize] {
        if digits < mid {
            continue;
        }
        let mut tail = &rest[mid..];
        if tail.first() == Some(&b'-') {
            tail = &tail[1..];
        }
        if tail.len() == 4 && tail.iter().all(|c| c.is_ascii_digit()) {
            return true;
        }
    }
    false
}

#[derive(Clone, PartialEq)]
struct Done {
    id: String,
    date: String,
    time: String,
    people: i64,
    name: String,
}

#[component]
pub fn ReserveView() -> Html {
    // 한국 시간(Asia/Seoul) 기준 오늘. 기기 시간대와 무관하게 동작
    let today = use_state(seoul_today);
    let max_date = add_days(&today, 60);

    let date = use_state(|| (*today).clone());
    let time = use_state(String::new);
    let people = use_state(|| 2i64);
    let name = use_state(String::new);
    let phone = use_state(String::new);
    let request = use_state(String::new);
    let error = use_state(String::new);
    let done = use_state(|| None::<Done>);
    let submitting = use_state(|| false);
    let load_error = use_state(String::new);
    let taken = use_state(HashMap::<String, usize>::new);

    // 날짜가 바뀔 때마다 예약 현황을 다시 불러옴 (처음 표시될 때 포함)
    {
        let taken = taken.clone();
        let load_error = load_error.clone();
        let d = (*date).clone();
        use_effect_with(d.clone(), move |d| {
            let d = d.clone();
            wasm_bindgen_futures::spawn_local(async move {
                match firebase::load_availability(&d).await {
                    Ok(map) => {
                        taken.set(map);
                        load_error.set(String::new());
                    }
                    Err(_) => {
                        load_error.set("예약 현황을 불러오지 못했습니다. 잠시 후 다시 시도해 주세요.".into());
                    }
                }
            });
            || ()
        });
    }

    let on_date = {
        let date = date.clone();
        let time = time.clone();
        Callback::from(move |e: Event| {
            date.set(input_value(&e));
            time.set(String::new());
        })
    };
    let on_people = {
        let people = people.clone();
        Callback::from(move |e: Event| {
            if let Ok(n) = input_value(&e).parse::<i64>() {
                people.set(n);
            }
        })
    };
    let bind = |state: UseStateHandle<String>| {
        Callback::from(move |e: InputEvent| state.set(input_value(&e)))
    };

    let on_submit = {
        let (date, time, people, name, phone, request) = (
            date.clone(),
            time.clone(),
            people.clone(),
            name.clone(),
            phone.clone(),
            request.clone(),
        );
        let (error, done, submitting, taken) =
            (error.clone(), done.clone(), submitting.clone(), taken.clone());
        Callback::from(move |e: SubmitEvent| {
            e.prevent_default();
            error.set(String::new());
            if time.is_empty() {
                error.set("시간을 선택해 주세요.".into());
                return;
            }
            if name.trim().is_empty() {
                error.set("예약자 이름을 입력해 주세요.".into());
                return;
            }
            if !valid_phone(phone.trim()) {
                error.set("휴대폰 번호를 정확히 입력해 주세요. (예: 010-1234-5678)".into());
                return;
            }
            let data = NewReservation {
                date: (*date).clone(),
                time: (*time).clone(),
                people: *people,
                name: name.trim().to_string(),
                phone: phone.trim().to_string(),
                request: (*request).clone(),
            };
            submitting.set(true);
            let (error, done, submitting, time, taken) =
                (error.clone(), done.clone(), submitting.clone(), time.clone(), taken.clone());
            wasm_bindgen_futures::spawn_local(async move {
                match firebase::add_reservation(&data).await {
                    Ok(id) => {
                        if let Ok(map) = firebase::load_availability(&data.date).await {
                            taken.set(map);
                        }
                        done.set(Some(Done {
                            id,
                            date: data.date,
                            time: data.time,
                            people: data.people,
                            name: data.name,
                        }));
                    }
                    Err(e) => {
                        if e.code == "full" || e.message.contains("마감") {
                            error.set("선택한 시간은 예약이 마감되었습니다.".into());
                        } else {
                            error.set("예약 처리 중 오류가 발생했습니다. 잠시 후 다시 시도해 주세요.".into());
                        }
                        time.set(String::new());
                        if let Ok(map) = firebase::load_availability(&data.date).await {
                            taken.set(map);
                        }
                    }
                }
                submitting.set(false);
            });
        })
    };

    let on_reset = {
        let (done, time, name, phone, request, people) = (
            done.clone(),
            time.clone(),
            name.clone(),
            phone.clone(),
            request.clone(),
            people.clone(),
        );
        Callback::from(move |_| {
            done.set(None);
            time.set(String::new());
            name.set(String::new());
            phone.set(String::new());
            request.set(String::new());
            people.set(2);
        })
    };

    let now_time = seoul_now_time();

    html! {
        <>
            <h1>{ "예약하기" }</h1>

            if let Some(d) = (*done).clone() {
                <div class="card success">
                    <h2>{ "✅ 예약이 완료되었습니다" }</h2>
                    <p>{ "예약번호 " }<strong>{ &d.id }</strong></p>
                    <p>{ format!("{} {} · {}명 · {}님", d.date, d.time, d.people, d.name) }</p>
                    <div class="row">
                        <Link<Route> to={Route::My} classes="btn">{ "예약 확인하기" }</Link<Route>>
                        <button class="btn ghost" onclick={on_reset}>{ "새 예약" }</button>
                    </div>
                </div>
            } else {
                <form class="card form" onsubmit={on_submit}>
                    <div class="row">
                        <label>{ "날짜" }
                            <input type="date" value={(*date).clone()} min={(*today).clone()} max={max_date} onchange={on_date} required=true />
                        </label>
                        <label>{ "인원" }
                            <select onchange={on_people}>
                                { for (1..=8).map(|n| html! {
                                    <option value={n.to_string()} selected={*people == n} key={n}>{ format!("{}명", n) }</option>
                                }) }
                            </select>
                        </label>
                    </div>

                    <div>
                        <span class="label">{ "시간" }</span>
                        <div class="slots">
                            { for TIME_SLOTS.iter().map(|t| {
                                let t = *t;
                                let past = *date == *today && t <= now_time.as_str();
                                let left = firebase::remaining(&taken, t);
                                let active = *time == t;
                                let time = time.clone();
                                let onclick = Callback::from(move |_| time.set(t.to_string()));
                                html! {
                                    <button
                                        type="button"
                                        class={classes!("slot", active.then_some("active"))}
                                        disabled={left == 0 || past}
                                        {onclick}
                                        key={t}
                                    >
                                        { t }<small>{ if past { "지남".to_string() } else if left > 0 { format!("{}석", left) } else { "마감".to_string() } }</small>
                                    </button>
                                }
                            }) }
                        </div>
                    </div>

                    <div class="row">
                        <label>{ "예약자 이름" }<input value={(*name).clone()} oninput={bind(name.clone())} placeholder="홍길동" /></label>
                        <label>{ "휴대폰 번호" }<input value={(*phone).clone()} oninput={bind(phone.clone())} placeholder="010-1234-5678" /></label>
                    </div>
                    <label>{ "요청사항 (선택)" }<textarea value={(*request).clone()} oninput={bind(request.clone())} rows="3" placeholder="기념일, 알레르기, 유아 의자 등" /></label>

                    if !load_error.is_empty() { <p class="error">{ &*load_error }</p> }
                    if !error.is_empty() { <p class="error">{ &*error }</p> }
                    <button class="btn" type="submit" disabled={*submitting}>{ if *submitting { "처리 중…" } else { "예약 확정" } }</button>
                </form>
            }
        </>
    }
}

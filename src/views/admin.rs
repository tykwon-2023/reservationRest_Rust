use std::cell::Cell;
use std::rc::Rc;

use yew::prelude::*;

use super::{confirm, input_value};
use crate::firebase::{self, AdminUser, FsError, Reservation};
use crate::seoul_date::seoul_today;

const LOAD_TIMEOUT_MS: u32 = 15000;

fn status_label(s: &str) -> String {
    match s {
        "confirmed" => "예약됨".into(),
        "done" => "방문 완료".into(),
        "cancelled" => "취소됨".into(),
        other => other.to_string(),
    }
}

fn error_message(e: &FsError) -> &'static str {
    match e.code.as_str() {
        "timeout" => "서버 응답이 지연되고 있습니다. 잠시 후 \"새로고침\"을 눌러 주세요.",
        "permission-denied" | "unauthenticated" => {
            "예약 목록을 볼 권한이 없습니다. 관리자 계정으로 로그인했는지 확인해 주세요."
        }
        "unavailable" => "서버에 연결할 수 없습니다. 네트워크 상태를 확인해 주세요.",
        _ => "예약 목록을 불러오지 못했습니다. 잠시 후 다시 시도해 주세요.",
    }
}

/// promise 가 ms 안에 끝나지 않으면 code 'timeout' 오류
async fn with_timeout<T>(
    fut: impl std::future::Future<Output = Result<T, FsError>>,
    ms: u32,
) -> Result<T, FsError> {
    let timeout = async {
        gloo_timers::future::TimeoutFuture::new(ms).await;
        Err(FsError::new("timeout", "timeout"))
    };
    futures::pin_mut!(fut);
    futures::pin_mut!(timeout);
    match futures::future::select(fut, timeout).await {
        futures::future::Either::Left((r, _)) => r,
        futures::future::Either::Right((r, _)) => r,
    }
}

type Ticket = Rc<Cell<u64>>;

#[component]
pub fn AdminView() -> Html {
    let user = use_state(|| None::<AdminUser>);
    let ready = use_state(|| false);
    let list = use_state(Vec::<Reservation>::new);
    let loading = use_state(|| false);

    let email = use_state(String::new);
    let password = use_state(String::new);
    let error = use_state(String::new);
    let busy = use_state(|| false);
    let date = use_state(seoul_today); // 기본값: 한국 시간 오늘
    let status_filter = use_state(|| "all".to_string());

    // 겹쳐 실행되는 조회 중 "가장 마지막에 시작한 조회" 의 결과만 반영하기 위한 순번
    let ticket: Ticket = use_mut_ref(|| Rc::new(Cell::new(0u64))).borrow().clone();

    // 세션 복원 (Firebase Auth 의 onAuthStateChanged 에 해당)
    {
        let user = user.clone();
        let ready = ready.clone();
        use_effect_with((), move |_| {
            wasm_bindgen_futures::spawn_local(async move {
                let u = firebase::restore_session().await;
                user.set(u);
                ready.set(true);
            });
            || ()
        });
    }

    // 예약 목록 조회. date 가 '' 이면 전체 날짜.
    // - 시작할 때 목록을 즉시 비우고 loading 을 켠다.
    // - 조회 도중 새 조회가 시작되면(날짜를 빠르게 바꿈) 이전 조회의 결과는 버린다.
    // - 15초 안에 응답이 없으면 timeout 오류.
    let reload: Rc<dyn Fn(AdminUser, String)> = {
        let (list, loading, error, ticket) = (list.clone(), loading.clone(), error.clone(), ticket.clone());
        Rc::new(move |u: AdminUser, d: String| {
            let t = ticket.get() + 1;
            ticket.set(t);
            list.set(vec![]);
            loading.set(true);
            error.set(String::new());
            let (list, loading, error, ticket) =
                (list.clone(), loading.clone(), error.clone(), ticket.clone());
            wasm_bindgen_futures::spawn_local(async move {
                let result = with_timeout(
                    async {
                        let fresh = firebase::fresh_user(&u).await?;
                        firebase::admin_load(&fresh.id_token, &d).await
                    },
                    LOAD_TIMEOUT_MS,
                )
                .await;
                if ticket.get() != t {
                    return;
                }
                match result {
                    Ok(rows) => list.set(rows),
                    Err(e) => {
                        list.set(vec![]);
                        error.set(error_message(&e).into());
                    }
                }
                loading.set(false);
            });
        })
    };

    // 로그인 상태가 되면(복원 포함) 조회
    {
        let reload = reload.clone();
        let date = date.clone();
        use_effect_with((*user).clone(), move |u| {
            if let Some(u) = u {
                reload(u.clone(), (*date).clone());
            }
            || ()
        });
    }
    // 날짜가 바뀌면 조회
    {
        let reload = reload.clone();
        let user = user.clone();
        use_effect_with((*date).clone(), move |d| {
            if let Some(u) = &*user {
                reload(u.clone(), d.clone());
            }
            || ()
        });
    }

    let on_login = {
        let (email, password, error, busy, user) =
            (email.clone(), password.clone(), error.clone(), busy.clone(), user.clone());
        Callback::from(move |e: SubmitEvent| {
            e.prevent_default();
            error.set(String::new());
            busy.set(true);
            let em = email.trim().to_string();
            let pw = (*password).clone();
            let (password, error, busy, user) =
                (password.clone(), error.clone(), busy.clone(), user.clone());
            wasm_bindgen_futures::spawn_local(async move {
                match firebase::sign_in(&em, &pw).await {
                    Ok(u) => {
                        password.set(String::new());
                        user.set(Some(u));
                    }
                    Err(_) => error.set("로그인에 실패했습니다. 이메일과 비밀번호를 확인해 주세요.".into()),
                }
                busy.set(false);
            });
        })
    };

    let on_logout = {
        let (user, list, ticket, error) = (user.clone(), list.clone(), ticket.clone(), error.clone());
        Callback::from(move |_| {
            firebase::clear_session();
            ticket.set(ticket.get() + 1);
            list.set(vec![]);
            error.set(String::new());
            user.set(None);
        })
    };

    let on_date = {
        let date = date.clone();
        Callback::from(move |e: Event| date.set(input_value(&e)))
    };
    let on_refresh = {
        let (reload, user, date, error) = (reload.clone(), user.clone(), date.clone(), error.clone());
        Callback::from(move |_| {
            error.set(String::new());
            if let Some(u) = &*user {
                reload(u.clone(), (*date).clone());
            }
        })
    };
    // 자정을 넘겨 페이지를 계속 열어둔 경우를 대비해 한국 시간 기준 오늘을 다시 계산
    let on_today = {
        let (date, on_refresh) = (date.clone(), on_refresh.clone());
        Callback::from(move |_| {
            let t = seoul_today();
            if *date == t {
                on_refresh.emit(());
            } else {
                date.set(t);
            }
        })
    };
    let on_all = {
        let date = date.clone();
        Callback::from(move |_| date.set(String::new()))
    };
    let on_status = {
        let status_filter = status_filter.clone();
        Callback::from(move |e: Event| status_filter.set(input_value(&e)))
    };
    let bind = |state: UseStateHandle<String>| {
        Callback::from(move |e: InputEvent| state.set(input_value(&e)))
    };

    let rows: Vec<Reservation> = list
        .iter()
        .filter(|r| *status_filter == "all" || r.status == *status_filter)
        .cloned()
        .collect();
    let count = |s: &str| list.iter().filter(|r| r.status == s).count();

    html! {
        <>
            <h1>{ "관리자" }</h1>

            if !*ready {
                <p class="muted">{ "확인 중…" }</p>
            } else if user.is_none() {
                <form class="card form" onsubmit={on_login}>
                    <label>{ "이메일" }<input value={(*email).clone()} oninput={bind(email.clone())} type="email" autocomplete="username" required=true /></label>
                    <label>{ "비밀번호" }<input value={(*password).clone()} oninput={bind(password.clone())} type="password" autocomplete="current-password" required=true /></label>
                    if !error.is_empty() { <p class="error">{ &*error }</p> }
                    <button class="btn" type="submit" disabled={*busy}>{ if *busy { "로그인 중…" } else { "로그인" } }</button>
                </form>
            } else {
                <div class="admin-bar">
                    <span class="muted">{ format!("{} 로 로그인됨", user.as_ref().map(|u| u.email.clone()).unwrap_or_default()) }</span>
                    <button class="btn ghost small" onclick={on_logout}>{ "로그아웃" }</button>
                </div>

                <div class="card">
                    <div class="admin-filter">
                        <label>{ "날짜 " }<input type="date" value={(*date).clone()} onchange={on_date} /></label>
                        <button class="btn ghost small" onclick={on_today}>{ "오늘" }</button>
                        if !date.is_empty() {
                            <button class="btn ghost small" onclick={on_all}>{ "전체 보기" }</button>
                        }
                        <label>{ "상태" }
                            <select onchange={on_status}>
                                { for [("all", "전체"), ("confirmed", "예약됨"), ("done", "방문 완료"), ("cancelled", "취소됨")].iter().map(|(v, l)| html! {
                                    <option value={*v} selected={*status_filter == *v} key={*v}>{ l }</option>
                                }) }
                            </select>
                        </label>
                        <button class="btn small" onclick={let cb = on_refresh.clone(); Callback::from(move |_| cb.emit(()))}>{ "새로고침" }</button>
                    </div>
                    <div class="muted">{ format!("예약됨 {} · 방문 완료 {} · 취소됨 {}", count("confirmed"), count("done"), count("cancelled")) }</div>
                </div>

                if !error.is_empty() { <p class="error">{ &*error }</p> }
                if *loading {
                    <p class="muted">{ "불러오는 중…" }</p>
                } else if rows.is_empty() {
                    <p class="muted">{ format!("{}{}예약이 없습니다.", if date.is_empty() { String::new() } else { format!("{} 에 ", *date) }, if *status_filter != "all" { "해당 상태의 " } else { "" }) }</p>
                }

                if !*loading {
                    { for rows.iter().map(|r| {
                        let r = r.clone();
                        let mk = |status: &'static str| {
                            let r = r.clone();
                            let (list, error) = (list.clone(), error.clone());
                            let user = user.clone();
                            Callback::from(move |_| {
                                let label = if status == "cancelled" { "취소" } else { "방문 완료로 변경" };
                                if !confirm(&format!("{} {} {}님 예약을 {}할까요?", r.date, r.time, r.name, label)) {
                                    return;
                                }
                                let (r, list, error, user) = (r.clone(), list.clone(), error.clone(), user.clone());
                                wasm_bindgen_futures::spawn_local(async move {
                                    let res = match &*user {
                                        Some(u) => match firebase::fresh_user(u).await {
                                            Ok(f) => firebase::admin_set_status(&f.id_token, &r, status).await,
                                            Err(e) => Err(e),
                                        },
                                        None => Err(FsError::new("unauthenticated", "")),
                                    };
                                    match res {
                                        Ok(_) => {
                                            let mut l = (*list).clone();
                                            for x in l.iter_mut() {
                                                if x.id == r.id && x.phone_key == r.phone_key {
                                                    x.status = status.to_string();
                                                }
                                            }
                                            list.set(l);
                                        }
                                        Err(_) => error.set("변경에 실패했습니다.".into()),
                                    }
                                });
                            })
                        };
                        html! {
                            <div class={classes!("card", "res", (r.status == "cancelled").then_some("cancelled"))} key={format!("{}{}", r.phone_key, r.id)}>
                                <div>
                                    <strong>{ format!("{} {}", r.date, r.time) }</strong>{ format!(" · {}명 · {}님 · {}", r.people, r.name, r.phone) }
                                    <div class="muted">{ format!("예약번호 {}", r.id) } if !r.request.is_empty() { { format!(" · {}", r.request) } }</div>
                                </div>
                                <div class="res-actions">
                                    <span class={classes!("badge", r.status.clone())}>{ status_label(&r.status) }</span>
                                    if r.status == "confirmed" {
                                        <button class="btn small" onclick={mk("done")}>{ "방문 완료" }</button>
                                        <button class="btn ghost small" onclick={mk("cancelled")}>{ "취소" }</button>
                                    }
                                </div>
                            </div>
                        }
                    }) }
                }
            }
        </>
    }
}

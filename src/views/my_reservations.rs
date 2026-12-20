use std::rc::Rc;

use yew::prelude::*;

use super::{confirm, input_value};
use crate::firebase::{self, Reservation};

#[component]
pub fn MyReservationsView() -> Html {
    let phone = use_state(String::new);
    let results = use_state(|| None::<Vec<Reservation>>);
    let error = use_state(String::new);
    let loading = use_state(|| false);

    let search: Rc<dyn Fn()> = {
        let (phone, results, error, loading) =
            (phone.clone(), results.clone(), error.clone(), loading.clone());
        Rc::new(move || {
            error.set(String::new());
            loading.set(true);
            let p = (*phone).clone();
            let (results, error, loading) = (results.clone(), error.clone(), loading.clone());
            wasm_bindgen_futures::spawn_local(async move {
                match firebase::find_by_phone(&p).await {
                    Ok(list) => results.set(Some(list)),
                    Err(_) => error.set("예약을 불러오지 못했습니다. 잠시 후 다시 시도해 주세요.".into()),
                }
                loading.set(false);
            });
        })
    };

    let on_submit = {
        let search = search.clone();
        Callback::from(move |e: SubmitEvent| {
            e.prevent_default();
            search();
        })
    };
    let on_phone = {
        let phone = phone.clone();
        Callback::from(move |e: InputEvent| phone.set(input_value(&e)))
    };

    let list = (*results).clone().unwrap_or_default();

    html! {
        <>
            <h1>{ "예약 확인" }</h1>
            <form class="card row" onsubmit={on_submit}>
                <input value={(*phone).clone()} oninput={on_phone} placeholder="예약 시 입력한 휴대폰 번호" />
                <button class="btn" type="submit" disabled={*loading}>{ if *loading { "조회 중…" } else { "조회" } }</button>
            </form>

            if !error.is_empty() { <p class="error">{ &*error }</p> }

            if results.is_some() && list.is_empty() {
                <p class="muted">{ "해당 번호로 된 예약이 없습니다." }</p>
            }

            { for list.iter().map(|r| {
                let r = r.clone();
                let onclick = {
                    let r = r.clone();
                    let search = search.clone();
                    let error = error.clone();
                    Callback::from(move |_| {
                        if !confirm(&format!("{} {} 예약을 취소할까요?", r.date, r.time)) {
                            return;
                        }
                        let r = r.clone();
                        let search = search.clone();
                        let error = error.clone();
                        wasm_bindgen_futures::spawn_local(async move {
                            match firebase::cancel_reservation(&r).await {
                                Ok(_) => search(),
                                Err(_) => error.set("취소 처리 중 오류가 발생했습니다.".into()),
                            }
                        });
                    })
                };
                html! {
                    <div class={classes!("card", "res", (r.status == "cancelled").then_some("cancelled"))} key={r.id.clone()}>
                        <div>
                            <strong>{ format!("{} {}", r.date, r.time) }</strong>{ format!(" · {}명 · {}님", r.people, r.name) }
                            <div class="muted">{ format!("예약번호 {}", r.id) } if !r.request.is_empty() { { format!(" · {}", r.request) } }</div>
                        </div>
                        if r.status == "cancelled" {
                            <span class="badge">{ "취소됨" }</span>
                        } else if r.status == "done" {
                            <span class="badge">{ "방문 완료" }</span>
                        } else {
                            <button class="btn ghost" {onclick}>{ "예약 취소" }</button>
                        }
                    </div>
                }
            }) }
        </>
    }
}

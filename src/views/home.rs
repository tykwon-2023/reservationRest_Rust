use yew::prelude::*;
use yew_router::prelude::*;

use crate::app::Route;

const MENU: [(&str, i64, &str); 4] = [
    ("트러플 크림 파스타", 24000, "블랙 트러플과 파르미지아노 크림 소스"),
    ("한우 안심 스테이크", 58000, "1++ 한우 안심 200g, 계절 채소"),
    ("부라타 샐러드", 19000, "방울토마토, 바질 페스토, 부라타 치즈"),
    ("티라미수", 11000, "마스카포네와 에스프레소의 클래식 디저트"),
];

/// n.toLocaleString('ko-KR') + '원'
pub fn won(n: i64) -> String {
    let s = n.abs().to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    format!("{}{}원", if n < 0 { "-" } else { "" }, out)
}

#[component]
pub fn HomeView() -> Html {
    html! {
        <>
            <section class="hero">
                <h1>{ "특별한 하루를 위한 한 끼" }</h1>
                <p>{ "제철 재료로 만드는 모던 이탈리안 레스토랑, 라 메종입니다." }</p>
                <Link<Route> to={Route::Reserve} classes="btn">{ "지금 예약하기" }</Link<Route>>
            </section>

            <section>
                <h2>{ "대표 메뉴" }</h2>
                <div class="grid">
                    { for MENU.iter().map(|(name, price, desc)| html! {
                        <div class="card" key={*name}>
                            <h3>{ name }</h3>
                            <p class="muted">{ desc }</p>
                            <strong>{ won(*price) }</strong>
                        </div>
                    }) }
                </div>
            </section>

            <section class="card info">
                <h2>{ "영업 안내" }</h2>
                <ul>
                    <li>{ "점심 11:30 ~ 14:30 (라스트오더 13:30)" }</li>
                    <li>{ "저녁 17:30 ~ 22:00 (라스트오더 20:30)" }</li>
                    <li>{ "예약은 최대 8명까지 온라인으로 가능하며, 그 이상은 전화로 문의해 주세요." }</li>
                </ul>
            </section>
        </>
    }
}

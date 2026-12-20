use yew::prelude::*;
use yew_router::prelude::*;

use crate::views::{AdminView, HomeView, MyReservationsView, ReserveView};

#[derive(Clone, Routable, PartialEq)]
pub enum Route {
    #[at("/")]
    Home,
    #[at("/reserve")]
    Reserve,
    #[at("/my")]
    My,
    #[at("/admin")]
    Admin,
    #[not_found]
    #[at("/404")]
    NotFound,
}

fn switch(route: Route) -> Html {
    match route {
        Route::Home => html! { <HomeView /> },
        Route::Reserve => html! { <ReserveView /> },
        Route::My => html! { <MyReservationsView /> },
        Route::Admin => html! { <AdminView /> },
        Route::NotFound => html! {},
    }
}

#[derive(Properties, PartialEq)]
struct NavLinkProps {
    to: Route,
    #[prop_or_default]
    class: Classes,
    children: Children,
}

/// Vue Router 의 RouterLink 처럼 현재 경로와 정확히 일치하면 router-link-exact-active 클래스를 붙입니다.
#[component]
fn NavLink(props: &NavLinkProps) -> Html {
    let current = use_route::<Route>();
    let active = current.as_ref() == Some(&props.to);
    let mut class = props.class.clone();
    if active {
        class.push("router-link-exact-active");
    }
    html! {
        <Link<Route> to={props.to.clone()} classes={class}>{ for props.children.iter() }</Link<Route>>
    }
}

#[component]
fn Layout() -> Html {
    let route = use_route::<Route>();
    // scrollBehavior: () => ({ top: 0 })
    use_effect_with(route.clone(), |_| {
        if let Some(w) = web_sys::window() {
            w.scroll_to_with_x_and_y(0.0, 0.0);
        }
        || ()
    });

    html! {
        <>
            <header class="nav">
                <NavLink to={Route::Home} class="brand">{ "🍽️ 라 메종" }</NavLink>
                <nav>
                    <NavLink to={Route::Home}>{ "소개" }</NavLink>
                    <NavLink to={Route::Reserve}>{ "예약하기" }</NavLink>
                    <NavLink to={Route::My}>{ "예약 확인" }</NavLink>
                </nav>
            </header>
            <main class="container">
                <Switch<Route> render={switch} />
            </main>
            <footer class="footer">{ "서울시 강남구 테헤란로 123 · 02-123-4567 · 매일 11:00 ~ 22:00 · " }<NavLink to={Route::Admin} class="admin-link">{ "관리자" }</NavLink></footer>
        </>
    }
}

#[component]
pub fn App() -> Html {
    html! {
        <BrowserRouter>
            <Layout />
        </BrowserRouter>
    }
}

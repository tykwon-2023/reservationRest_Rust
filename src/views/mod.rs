mod admin;
mod home;
mod my_reservations;
mod reserve;

pub use admin::AdminView;
pub use home::HomeView;
pub use my_reservations::MyReservationsView;
pub use reserve::ReserveView;

/// window.confirm
pub fn confirm(msg: &str) -> bool {
    web_sys::window()
        .and_then(|w| w.confirm_with_message(msg).ok())
        .unwrap_or(false)
}

/// 입력 요소의 현재 값
pub fn input_value(e: &web_sys::Event) -> String {
    use wasm_bindgen::JsCast;
    e.target()
        .and_then(|t| {
            t.dyn_ref::<web_sys::HtmlInputElement>()
                .map(|i| i.value())
                .or_else(|| t.dyn_ref::<web_sys::HtmlSelectElement>().map(|i| i.value()))
                .or_else(|| t.dyn_ref::<web_sys::HtmlTextAreaElement>().map(|i| i.value()))
        })
        .unwrap_or_default()
}

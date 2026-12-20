mod app;
mod firebase;
mod seoul_date;
mod views;

fn main() {
    let root = gloo_root();
    yew::Renderer::<app::App>::with_root(root).render();
}

fn gloo_root() -> web_sys::Element {
    web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id("app"))
        .expect("#app element")
}

// ui/misc.rs
// Stub pages and the 404 handler

use super::route::Route;
use dioxus::prelude::*;

#[component]
pub fn Iptv() -> Element {
    rsx! {
        div { class: "container",
            div { class: "top-bar",
                Link { to: Route::Home {}, class: "btn-nav", "🏠 Accueil" }
                div { class: "page-title", "IPTV" }
            }
        }
    }
}

#[component]
pub fn Series() -> Element {
    rsx! {
        div { class: "container",
            div { class: "top-bar",
                Link { to: Route::Home {}, class: "btn-nav", "🏠 Accueil" }
                div { class: "page-title", "Séries" }
            }
        }
    }
}

#[component]
pub fn PageNotFound(route: Vec<String>) -> Element {
    rsx! {
        div { class: "container",
            h1 { "404 - Page non trouvée" }
            Link { to: Route::Home {}, class: "btn-nav", "Retour Accueil" }
        }
    }
}
// ui/home.rs

use super::route::Route;
use dioxus::prelude::*;

#[component]
pub fn Home() -> Element {
    rsx! {
        div { class: "container",
            div {
                style: "display: flex; flex-direction: column; align-items: center; justify-content: center; padding-top: 50px;",

                h1 {
                    style: "font-size: 4rem; margin-bottom: 50px; color: #007acc; text-transform: uppercase; letter-spacing: 5px;",
                    "NeoKodi"
                }

                div { class: "media-grid", style: "width: 100%; max-width: 900px;",
                    Link { to: Route::Video {},  class: "media-card", div { class: "card-icon", "🎬" } div { class: "card-text", "Vidéos"     } }
                    Link { to: Route::Image {},  class: "media-card", div { class: "card-icon", "🖼️" } div { class: "card-text", "Images"     } }
                    Link { to: Route::Music {},   class: "media-card", div { class: "card-icon", "🎵" } div { class: "card-text", "Musique"    } }
                    Link { to: Route::Plugin {}, class: "media-card", div { class: "card-icon", "🧩" } div { class: "card-text", "Plugins"    } }
                    Link { to: Route::Settings {}, class: "media-card", div { class: "card-icon", "⚙️" } div { class: "card-text", "Paramètres" } }
                }
            }
        }
    }
}
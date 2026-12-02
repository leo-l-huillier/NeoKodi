// ui/images.rs

use super::route::Route;
use super::utils::make_url;
use crate::media::data::MediaType;
use crate::media::data::MediaInfo;
use crate::threading::command::Command;
use dioxus::prelude::*;

#[component]
pub fn Image() -> Element {
    let cmd_tx = use_context::<std::sync::mpsc::Sender<Command>>();
    let list_signal = use_context::<Signal<Vec<MediaInfo>>>();
    let root_path_signal = use_context::<Signal<String>>();
    let root_path = root_path_signal();

    let mut current_image = use_signal(|| Option::<String>::None);
    let mut search_text = use_signal(|| String::new());

    let tx_init = cmd_tx.clone();
    use_hook(move || {
        if list_signal().is_empty() {
            tx_init.send(Command::GetAllMedia()).unwrap();
        }
    });

    rsx! {
        div { class: "container",

            // ── FULLSCREEN IMAGE VIEW ─────────────────────────────────────────────────
            if let Some(url) = current_image() {
                div {
                    style: "position: fixed; top: 0; left: 0; width: 100vw; height: 100vh; background: rgba(0,0,0,0.95); z-index: 9999; display: flex; flex-direction: column;",

                    div { style: "height: 60px; padding: 10px; position: absolute; z-index: 10000;",
                        button {
                            class: "btn-nav",
                            style: "position: relative; top: 0; left: 0; transform: none;",
                            onclick: move |_| current_image.set(None),
                            "⬅ Retour"
                        }
                    }

                    div {
                        style: "flex: 1; min-height: 0; display: flex; align-items: center; justify-content: center; padding: 40px;",
                        img {
                            src: "{url}",
                            style: "max-width: 100%; max-height: 100%; object-fit: contain; box-shadow: 0 0 30px rgba(0,0,0,0.8);"
                        }
                    }
                }
            }

            // ── IMAGE GRID ────────────────────────────────────────────────────────────
            else {
                div {
                    class: "top-bar",
                    style: "display: flex; align-items: center; justify-content: space-between; position: relative; height: 60px; padding: 0 20px;",

                    div { style: "z-index: 2;", Link { to: Route::Home {}, class: "btn-nav", "🏠 Accueil" } }
                    div { class: "page-title-centered", "Images" }
                    div { style: "z-index: 2;",
                        input {
                            r#type: "text",
                            placeholder: "🔍 Rechercher...",
                            style: "padding: 8px; border-radius: 5px; border: none; background: #333; color: white; width: 250px;",
                            oninput: move |evt| search_text.set(evt.value()),
                        }
                    }
                }

                div { class: "media-grid",
                    for item in list_signal().iter()
                        .filter(|i| i.media_type == MediaType::Image)
                        .filter(|i| {
                            let query = search_text().to_lowercase();
                            query.is_empty()
                                || i.title.as_deref().unwrap_or(&i.path).to_lowercase().contains(&query)
                        })
                    {
                        {
                            let url = make_url(&item.path, &root_path);
                            rsx! {
                                div {
                                    class: "media-card",
                                    title: "{item.title.as_deref().unwrap_or(&item.path)}",
                                    style: "padding: 0; overflow: hidden; position: relative; min-height: 200px; border: none;",

                                    onclick: {
                                        let u = url.clone();
                                        let i = item.id;
                                        let tx = cmd_tx.clone();
                                        move |_| {
                                            current_image.set(Some(u.clone()));
                                            tx.send(Command::Play(i)).unwrap();
                                        }
                                    },

                                    // Thumbnail via CSS background (preserves aspect ratio with cover)
                                    div {
                                        style: "width: 100%; height: 100%; background-image: url('{url}'); background-size: cover; background-position: center; transition: transform 0.3s;"
                                    }

                                    // Glassmorphism caption
                                    div {
                                        class: "card-text",
                                        style: "position: absolute; bottom: 0; left: 0; width: 100%; background: rgba(0,0,0,0.7); padding: 10px; margin: 0; backdrop-filter: blur(5px); font-size: 0.85rem;",
                                        "{item.title.as_deref().unwrap_or(&item.path)}"
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
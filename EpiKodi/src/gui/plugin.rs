// ui/plugins.rs

use super::route::Route;
use super::types::PluginHistory;
use crate::threading::command::Command;
use dioxus::prelude::*;

#[component]
pub fn Plugin() -> Element {
    let cmd_tx = use_context::<std::sync::mpsc::Sender<Command>>();
    let plugin_history = use_context::<PluginHistory>().0;

    let mut search_text = use_signal(|| String::from("Inception"));
    let mut search_mode = use_signal(|| "music"); // "music" | "film"

    rsx! {
        div { class: "container",
            div { class: "top-bar",
                Link { to: Route::Home {}, class: "btn-nav", "🏠 Accueil" }
                div { class: "page-title", "PLUGINS" }
            }

            div {
                style: "display: flex; flex-direction: column; align-items: center; gap: 30px; margin-top: 50px; padding-bottom: 50px;",

                // ── Mode selector ─────────────────────────────────────────────────────
                div {
                    style: "display: flex; gap: 20px; background: #1e1e1e; padding: 5px; border-radius: 8px; border: 1px solid #333;",
                    button {
                        style: if search_mode() == "music" {
                            "background: #007acc; color: white; padding: 10px 20px; border: none; border-radius: 5px; cursor: pointer; font-weight: bold;"
                        } else {
                            "background: transparent; color: #aaa; padding: 10px 20px; border: none; cursor: pointer;"
                        },
                        onclick: move |_| {
                            search_mode.set("music");
                            search_text.set("Nirvana".to_string());
                        },
                        "🎵 Musique (MusicBrainz)"
                    }
                    button {
                        style: if search_mode() == "film" {
                            "background: #e50914; color: white; padding: 10px 20px; border: none; border-radius: 5px; cursor: pointer; font-weight: bold;"
                        } else {
                            "background: transparent; color: #aaa; padding: 10px 20px; border: none; cursor: pointer;"
                        },
                        onclick: move |_| {
                            search_mode.set("film");
                            search_text.set("Inception".to_string());
                        },
                        "🎬 Films (TMDB)"
                    }
                }

                // ── Search bar ────────────────────────────────────────────────────────
                div { style: "display: flex; gap: 10px;",
                    input {
                        style: "padding: 10px; border-radius: 4px; border: 1px solid #333; background: #1e1e1e; color: white; width: 300px;",
                        value: "{search_text}",
                        placeholder: if search_mode() == "music" { "Nom de l'artiste..." } else { "Titre du film..." },
                        oninput: move |evt| search_text.set(evt.value()),
                    }
                    button {
                        class: "btn-nav",
                        style: "position: relative; transform: none; top: auto; left: auto; background: #27ae60;",
                        onclick: move |_| {
                            if !search_text().is_empty() {
                                if search_mode() == "music" {
                                    cmd_tx.send(Command::GetArtistMetadataFromPlugin(search_text())).unwrap();
                                } else {
                                    cmd_tx.send(Command::GetfilmMetadataFromPlugin(search_text())).unwrap();
                                }
                            }
                        },
                        "🔍 Rechercher"
                    }
                }

                // ── Results ───────────────────────────────────────────────────────────
                div { style: "width: 80%; max-width: 800px; display: flex; flex-direction: column; gap: 20px;",
                    if plugin_history().is_empty() {
                        div {
                            style: "text-align: center; color: #666; font-style: italic; margin-top: 20px;",
                            "Aucune recherche pour le moment..."
                        }
                    }

                    for res in plugin_history().iter() {
                        div {
                            // Red left border for films, blue for music
                            style: if res.contains("Year:") {
                                "background: #1e1e1e; padding: 20px; border-radius: 8px; border: 1px solid #333; border-left: 5px solid #e50914;"
                            } else {
                                "background: #1e1e1e; padding: 20px; border-radius: 8px; border: 1px solid #333; border-left: 5px solid #007acc;"
                            },
                            h3 { style: "margin-top: 0; color: #aaa; font-size: 0.9rem; text-transform: uppercase;", "Résultat :" }
                            pre {
                                style: "color: #eee; white-space: pre-wrap; font-family: 'Segoe UI', sans-serif; font-size: 1rem; margin: 0;",
                                "{res}"
                            }
                        }
                    }
                }
            }
        }
    }
}
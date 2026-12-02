// ui/settings.rs

use super::route::Route;
use crate::constants::SOURCE_FILE;
use crate::gui::types::LibraryScanStatus;
use crate::library::sources::LibraryConfig;
use crate::media::data::MediaType;
use crate::threading::command::Command;
use dioxus::prelude::*;
use std::path::PathBuf;

#[component]
pub fn Settings() -> Element {
    let cmd_tx = use_context::<std::sync::mpsc::Sender<Command>>();

    let mut scan_message = use_context::<LibraryScanStatus>().0;

    let mut sources_signal = use_signal(|| {
        let config = LibraryConfig::load(SOURCE_FILE);
        let mut paths = Vec::new();
        for s in config.video_sources { paths.push(s.path.to_string_lossy().to_string()); }
        for s in config.music_sources { paths.push(s.path.to_string_lossy().to_string()); }
        for s in config.image_sources { paths.push(s.path.to_string_lossy().to_string()); }
        paths.sort();
        paths.dedup();
        paths
    });

    rsx! {
        div { class: "container",
            div { class: "top-bar",
                Link { to: Route::Home {}, class: "btn-nav", "🏠 Accueil" }
                div { class: "page-title", "Paramètres" }
            }

            div {
                style: "display: flex; flex-direction: column; align-items: center; gap: 30px; margin-top: 50px; max-width: 800px; margin-left: auto; margin-right: auto; padding-bottom: 50px;",

                // ── Sources section ───────────────────────────────────────────────────
                div { style: "text-align: center; width: 100%;",
                    h2 { "Gestion des Sources" }
                    p { style: "color: #aaa; margin-bottom: 20px;", "Gérez ici les dossiers que NeoKodi doit scanner." }
                }

                div { style: "width: 100%; display: flex; flex-direction: column; gap: 10px;",
                    if sources_signal().is_empty() {
                        div {
                            style: "text-align: center; font-style: italic; color: #666; padding: 20px;",
                            "Aucune source configurée."
                        }
                    }

                    for path in sources_signal().iter() {
                        div {
                            style: "background: #1e1e1e; padding: 15px; border-radius: 8px; border: 1px solid #333; display: flex; justify-content: space-between; align-items: center;",

                            div { style: "font-family: monospace; color: #007acc; font-size: 1.1rem;", "📂 {path}" }

                            button {
                                class: "btn-nav",
                                style: "position: relative; transform: none; top: auto; left: auto; background: #c0392b; padding: 8px 15px; font-size: 0.9rem;",
                                onclick: {
                                    let p = path.clone();
                                    let tx = cmd_tx.clone();
                                    move |_| {
                                        let path_buf = PathBuf::from(&p);
                                        tx.send(Command::RemoveSource(path_buf.clone(), MediaType::Video)).unwrap();
                                        tx.send(Command::RemoveSource(path_buf.clone(), MediaType::Audio)).unwrap();
                                        tx.send(Command::RemoveSource(path_buf.clone(), MediaType::Image)).unwrap();
                                        scan_message.set("⏳ Mise à jour de la bibliothèque...".to_string());
                                        tx.send(Command::Reload()).unwrap();
                                        sources_signal.write().retain(|x| x != &p);
                                    }
                                },
                                "🗑️"
                            }
                        }
                    }
                }

                button {
                    class: "btn-nav",
                    style: "position: relative; transform: none; top: auto; left: auto; font-size: 1.1rem; padding: 15px 30px; background-color: #27ae60;",
                    onclick: {
                        let tx = cmd_tx.clone();
                        move |_| {
                            if let Some(path) = rfd::FileDialog::new().pick_folder() {
                                let path_str = path.to_string_lossy().to_string();
                                if !sources_signal().contains(&path_str) {
                                    tx.send(Command::AddSource(path.clone(), MediaType::Video)).unwrap();
                                    tx.send(Command::AddSource(path.clone(), MediaType::Audio)).unwrap();
                                    tx.send(Command::AddSource(path.clone(), MediaType::Image)).unwrap();
                                    scan_message.set("⏳ Analyse des fichiers en cours...".to_string());
                                    tx.send(Command::Reload()).unwrap();
                                    sources_signal.write().push(path_str);
                                }
                            }
                        }
                    },
                    "➕ Ajouter un dossier"
                }

                // ── Divider ───────────────────────────────────────────────────────────
                div { style: "width: 100%; height: 1px; background: #333; margin: 20px 0;" }

                // ── Maintenance section ───────────────────────────────────────────────
                div { style: "text-align: center; width: 100%;",
                    h2 { "Maintenance" }
                    p {
                        style: "color: #aaa; margin-bottom: 20px;",
                        "L'analyse des dossiers est lancée uniquement à votre demande."
                    }
                    div { style: "display: flex; flex-direction: column; align-items: center; gap: 10px;",
                        button {
                            class: "btn-nav",
                            style: "position: relative; transform: none; top: auto; left: auto; font-size: 1.1rem; padding: 15px 30px; background-color: #2980b9;",
                            onclick: {
                                let tx = cmd_tx.clone();
                                move |_| {
                                    scan_message.set("⏳ Analyse des fichiers en cours...".to_string());
                                    tx.send(Command::Reload()).unwrap();
                                }
                            },
                            "🔄 Scanner la bibliothèque"
                        }
                        if !scan_message().is_empty() {
                            div { style: "color: #2ecc71; font-weight: bold; margin-top: 10px;", "{scan_message}" }
                        }
                    }
                }
            }
        }
    }
}
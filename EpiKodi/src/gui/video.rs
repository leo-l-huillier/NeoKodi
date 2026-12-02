// ui/videos.rs

use super::route::Route;
use super::types::PluginHistory;
use super::utils::make_url;
use crate::media::data::{MediaInfo, MediaType};
use crate::threading::command::Command;
use dioxus::prelude::*;

const CSS_VIDEOS: &str = "
    .modal-backdrop { position: fixed; top: 0; left: 0; width: 100%; height: 100%; background: rgba(0, 0, 0, 0.85); z-index: 2000; display: flex; align-items: center; justify-content: center; opacity: 0; animation: fadeIn 0.3s forwards; backdrop-filter: blur(5px); }
    .modal-content { background: #181818; width: 80%; max-width: 900px; border-radius: 10px; overflow: hidden; box-shadow: 0 0 50px rgba(0,0,0,0.5); display: flex; flex-direction: column; transform: scale(0.9); animation: popIn 0.3s forwards; border: 1px solid #333; }
    @keyframes fadeIn { to { opacity: 1; } }
    @keyframes popIn { to { transform: scale(1); } }
    .modal-header { height: 300px; background-size: cover; background-position: center; position: relative; }
    .modal-gradient { position: absolute; bottom: 0; left: 0; width: 100%; height: 100%; background: linear-gradient(to top, #181818, transparent); }
    .modal-body { padding: 40px; color: white; margin-top: -50px; position: relative; z-index: 10; }
    .btn-play { background: white; color: black; padding: 12px 30px; font-size: 1.2rem; font-weight: bold; border-radius: 4px; border: none; cursor: pointer; display: flex; align-items: center; gap: 10px; transition: transform 0.2s; }
    .btn-play:hover { transform: scale(1.05); background: #ddd; }
    .close-btn { position: absolute; top: 20px; right: 20px; background: rgba(0,0,0,0.5); color: white; border-radius: 50%; width: 40px; height: 40px; border: 2px solid white; display: flex; align-items: center; justify-content: center; cursor: pointer; z-index: 3000; font-size: 20px; }
    .close-btn:hover { background: white; color: black; }
    .card-text { width: 100%; padding: 0 10px 10px 10px; font-size: 0.9rem; text-align: center; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; box-sizing: border-box; }
    .page-title-centered { position: absolute; left: 50%; transform: translateX(-50%); font-size: 1.5rem; font-weight: bold; text-transform: uppercase; letter-spacing: 2px; pointer-events: none; }
    .player-ui { position: absolute; top: 0; left: 0; width: 100%; height: 100px; z-index: 10000; display: flex; align-items: center; padding-left: 20px; background: linear-gradient(to bottom, rgba(0,0,0,0.8), transparent); transition: opacity 0.5s ease-in-out; pointer-events: none; }
    .player-ui.visible { opacity: 1; pointer-events: auto; }
    .player-ui.hidden { opacity: 0; }
";

#[component]
pub fn Video() -> Element {
    let cmd_tx = use_context::<std::sync::mpsc::Sender<Command>>();
    let mut list_signal = use_context::<Signal<Vec<MediaInfo>>>();
    let root_path_signal = use_context::<Signal<String>>();
    let root_path = root_path_signal();
    let plugin_history = use_context::<PluginHistory>().0;

    let mut playing_video = use_signal(|| Option::<MediaInfo>::None);
    let mut selected_media = use_signal(|| Option::<MediaInfo>::None);
    let mut search_text = use_signal(|| String::new());

    let mut ui_visible = use_signal(|| true);
    let mut activity_id = use_signal(|| 0u32);

    // Live playback position (bridged from JS via a hidden input)
    let mut current_time = use_signal(|| 0.0f32);
    let mut current_duration = use_signal(|| 0.0f32);

    // Hide UI controls after 3 s of inactivity
    let on_mouse_move = move |_| {
        if !ui_visible() {
            ui_visible.set(true);
        }
        let new_id = activity_id() + 1;
        activity_id.set(new_id);
        spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(3000)).await;
            if activity_id() == new_id {
                ui_visible.set(false);
            }
        });
    };

    use_hook(move || {
        let new_id = activity_id() + 1;
        activity_id.set(new_id);
        spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(3000)).await;
            if activity_id() == new_id {
                ui_visible.set(false);
            }
        });
    });

    let tx_init = cmd_tx.clone();
    use_hook(move || {
        if list_signal().is_empty() {
            tx_init.send(Command::GetAllMedia()).unwrap();
        }
    });

    rsx! {
        style { "{CSS_VIDEOS}" }

        div { class: "container",

            // ── FULLSCREEN VIDEO PLAYER ───────────────────────────────────────────────
            if let Some(media) = playing_video() {
                div {
                    style: "position: fixed; top: 0; left: 0; width: 100vw; height: 100vh; background: black; z-index: 9999; display: flex; flex-direction: column; overflow: hidden; box-sizing: border-box;",
                    onmousemove: on_mouse_move,

                    // Back button (fades with UI)
                    div {
                        class: if ui_visible() { "player-ui visible" } else { "player-ui hidden" },
                        button {
                            class: "btn-nav",
                            onclick: {
                                let tx = cmd_tx.clone();
                                let mut list_sig = list_signal.clone();
                                move |_| {
                                    let time = current_time();
                                    let dur  = current_duration();

                                    // Persist progress to backend
                                    tx.send(Command::UpdateProgress(media.id, time, dur)).unwrap();

                                    // Update in-memory list so the progress bar updates immediately
                                    if let Some(m) = list_sig.write().iter_mut().find(|i| i.id == media.id) {
                                        m.last_position = time;
                                        if dur > 0.0 { m.duration = Some(dur); }
                                    }

                                    playing_video.set(None);
                                    current_time.set(0.0);
                                    current_duration.set(0.0);
                                }
                            },
                            "⬅ Retour"
                        }
                    }

                    // Hidden input: JS → Rust bridge for currentTime / duration
                    input {
                        id: "neokodi-time-tracker",
                        r#type: "hidden",
                        oninput: move |evt| {
                            if let Some((t, d)) = evt.value().split_once(',') {
                                if let (Ok(time), Ok(dur)) = (t.parse::<f32>(), d.parse::<f32>()) {
                                    current_time.set(time);
                                    current_duration.set(dur);
                                }
                            }
                        }
                    }

                    // Video element
                    div {
                        style: "flex: 1; display: flex; align-items: center; justify-content: center; background: black; width: 100%; height: 100%; padding-bottom: 5px;",
                        {
                            let mut url = make_url(&media.path, &root_path);
                            // Resume from last saved position
                            if media.last_position > 2.0 {
                                url = format!("{}#t={}", url, media.last_position);
                            }
                            rsx! {
                                video {
                                    id: "neokodi-player",
                                    src: "{url}",
                                    controls: true,
                                    autoplay: true,
                                    style: "width: 100%; height: 100%; object-fit: contain;"
                                }
                                script {
                                    "
                                    setTimeout(function() {{
                                        var v = document.getElementById('neokodi-player');
                                        var i = document.getElementById('neokodi-time-tracker');
                                        if(v && i) {{
                                            v.ontimeupdate = function() {{
                                                if(!isNaN(v.duration)) {{
                                                    i.value = v.currentTime + ',' + v.duration;
                                                    i.dispatchEvent(new Event('input', {{ bubbles: true }}));
                                                }}
                                            }};
                                        }}
                                    }}, 500);
                                    "
                                }
                            }
                        }
                    }
                }
            }

            // ── VIDEO GRID ────────────────────────────────────────────────────────────
            else {
                div {
                    class: "top-bar",
                    style: "display: flex; align-items: center; justify-content: space-between; height: 60px; padding: 0 20px; position: relative;",

                    div { style: "z-index: 2;", Link { to: Route::Home {}, class: "btn-nav", "🏠 Accueil" } }
                    div { class: "page-title-centered", "Vidéos" }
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
                        .filter(|i| i.media_type == MediaType::Video)
                        .filter(|i| {
                            let q = search_text().to_lowercase();
                            q.is_empty()
                                || i.title.as_deref().unwrap_or(&i.path).to_lowercase().contains(&q)
                        })
                    {
                        {
                            let last_pos = item.last_position;
                            let dur      = item.duration.unwrap_or(0.0);
                            let progress = if dur > 0.0 { (last_pos / dur) * 100.0 } else { 0.0 };
                            let is_started = last_pos > 5.0;

                            rsx! {
                                div {
                                    class: "media-card",
                                    title: "{item.title.as_deref().unwrap_or(&item.path)}",
                                    style: "position: relative; overflow: hidden; display: flex; flex-direction: column;",

                                    onclick: {
                                        let selected = item.clone();
                                        let tx = cmd_tx.clone();
                                        let raw_title = item.title.as_deref().unwrap_or(&item.path);
                                        let clean_title = std::path::Path::new(raw_title)
                                            .file_stem()
                                            .and_then(|s| s.to_str())
                                            .unwrap_or(raw_title)
                                            .to_string();
                                        let mut history = plugin_history.clone();
                                        move |_| {
                                            history.write().insert(0, "Chargement des infos...".to_string());
                                            selected_media.set(Some(selected.clone()));
                                            tx.send(Command::GetfilmMetadataFromPlugin(clean_title.clone())).unwrap();
                                        }
                                    },

                                    div { class: "card-icon", "🎬" }
                                    div { class: "card-text", "{item.title.as_deref().unwrap_or(&item.path)}" }

                                    // Progress bar
                                    if progress > 0.0 {
                                        div {
                                            style: "position: absolute; bottom: 0; left: 0; width: 100%; height: 8px; background: rgba(0,0,0,0.8); z-index: 50;",
                                            div { style: "height: 100%; background: #e50914; width: {progress.max(2.0):.1}%;" }
                                        }
                                    } else if is_started {
                                        div {
                                            style: "position: absolute; bottom: 0; left: 0; width: 100%; height: 8px; background: rgba(0,0,0,0.8); z-index: 50;",
                                            div { style: "height: 100%; background: #3498db; width: 100%;" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // ── NETFLIX-STYLE DETAIL POPUP ────────────────────────────────────────────
            if let Some(media) = selected_media() {
                div {
                    class: "modal-backdrop",
                    onclick: move |_| selected_media.set(None),
                    div {
                        class: "modal-content",
                        onclick: move |evt| evt.stop_propagation(),
                        {
                            let thumb_url = make_url(&media.path, &root_path)
                                .replace("/drives/", "/thumbnail/");
                            rsx! {
                                div {
                                    class: "modal-header",
                                    style: "background-image: linear-gradient(to bottom, rgba(0,0,0,0.1), #181818), url('{thumb_url}'); background-size: cover; background-position: center; position: relative;",
                                    div { class: "close-btn", onclick: move |_| selected_media.set(None), "✕" }
                                }
                            }
                        }
                        div { class: "modal-body",
                            h1 {
                                style: "font-size: 3rem; margin-bottom: 10px; text-shadow: 2px 2px 4px black;",
                                "{media.title.as_deref().unwrap_or(&media.path)}"
                            }
                            div { style: "display: flex; gap: 15px; margin-bottom: 20px;",
                                button {
                                    class: "btn-play",
                                    onclick: move |_| {
                                        let id = media.id;
                                        playing_video.set(Some(media.clone()));
                                        selected_media.set(None);
                                        cmd_tx.send(Command::Play(id)).unwrap();
                                    },
                                    "▶ Lecture"
                                }
                            }
                            div {
                                style: "background: #222; padding: 20px; border-radius: 8px; min-height: 100px;",
                                if let Some(info) = plugin_history().first() {
                                    pre {
                                        style: "white-space: pre-wrap; font-family: 'Segoe UI', sans-serif; color: #ccc; line-height: 1.6;",
                                        "{info}"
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
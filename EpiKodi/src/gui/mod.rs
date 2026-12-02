// pub mod init;
// pub mod layout;
// pub mod pages;
// pub mod route;
// pub mod style;


// ui/mod.rs
// Re-exports every public component and type from the ui module.
// Other modules only need `use crate::ui::*;` (or explicit paths).

mod home;
mod image;
mod misc;
mod music;
mod player;
mod plugin;
mod settings;
mod types;
mod utils;
mod video;
mod route;
pub mod init;
pub mod style;
pub mod download_history;

// Components
pub use home::Home;
pub use image::Image;
pub use misc::{Iptv, PageNotFound, Series};
pub use music::Music;

pub use plugin::Plugin;
pub use settings::Settings;
pub use video::Video;

// Shared types exposed to the rest of the app if needed
pub use types::{PlayMode, PluginSearchResult};

// route module lives next to ui/ (not inside it), but each component
// references it via `super::route::Route` — no re-export needed here.
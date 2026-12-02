use dioxus::prelude::*;
use crate::gui::home::Home;
use crate::gui::video::Video;
use crate::gui::image::Image;
use crate::gui::music::Music;
use crate::gui::music::Artists;
use crate::gui::plugin::Plugin;
use crate::gui::settings::Settings;
use crate::gui::misc::{Series, Iptv, PageNotFound};
use crate::gui::download_history::DownloadHistory;

#[derive(Routable, Clone)]
#[rustfmt::skip]
pub enum Route {
    #[route("/")]
    Home {},

    #[route("/videos")]
    Video {},

    #[route("/images")]
    Image {},

    #[route("/music")]
    Music {},
    #[route("/music/artists")]
    Artists {},
    #[route("/music/downloads")]
    DownloadHistory {},

    #[route("/series")]
    Series {},

    #[route("/iptv")]
    Iptv {},

    #[route("/plugins")]
    Plugin {},

    #[route("/settings")]
    Settings {},



    #[route("/:..route")]
    
    PageNotFound { route: Vec<String> },
}
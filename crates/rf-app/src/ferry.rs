//! Ferry is disabled in the offline build: no LAN discovery, no QUIC listener, no file transfer
//! to other devices. The Settings page reports that nearby sharing is off.

use std::path::PathBuf;

use gpui::*;
use rf_ui::{h_flex, v_flex};

use crate::fluent_menu::{Item, MenuIcon};
use crate::settings::Settings;
use crate::t;
use crate::theme::Palette;
use rf_ui::IconName as L;

/// A device that would have been seen nearby. The offline build never finds any.
#[derive(Clone, Debug)]
pub struct Peer {
    pub id: String,
    pub name: String,
    pub trusted: bool,
}

#[derive(Default)]
pub struct Ferry;

impl Global for Ferry {}

/// At start: Ferry stays off.
pub fn init(cx: &mut App) {
    cx.set_global(Ferry);
}

/// Settings changes do not start a listener.
pub fn apply(cx: &mut App) {
    if cx.try_global::<Ferry>().is_none() {
        cx.set_global(Ferry);
    }
}

pub(crate) fn running(_cx: &App) -> bool {
    false
}

pub(crate) fn menu_items(_paths: &[PathBuf], _cx: &App) -> Vec<Item> {
    vec![Item::action(t!("Yakında cihaz yok"), MenuIcon::Lucide(L::Wifi), |_, _| {}).enabled(false)]
}

pub(crate) fn open_settings(cx: &mut App) {
    crate::settings_view::open_page(crate::settings_view::Page::Ferry, cx);
    crate::workspace::show_settings(cx);
}

pub(crate) fn peers(_cx: &App) -> Vec<Peer> {
    Vec::new()
}

pub(crate) fn send(_peer: &Peer, _paths: Vec<PathBuf>, _cx: &mut App) {}

pub(crate) fn page(_p: &Palette, _s: &Settings, _cx: &mut App) -> Vec<AnyElement> {
    vec![
        v_flex()
            .gap_2()
            .child(h_flex().gap_2().child(t!("Ferry")))
            .child(crate::settings_spec::note_line(_p, t!("Bu çevrimdışı kopyada Ferry kapalıdır: yerel ağda cihaz aranmaz ve dosya gönderilmez."), false))
            .into_any_element(),
    ]
}

pub(crate) fn page_seen(_window: AnyWindowHandle, _cx: &mut App) {}

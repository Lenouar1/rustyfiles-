//! Offline build: updates are disabled. This copy never asks GitHub, Velopack or the Microsoft
//! Store for a newer version, and never downloads one. The About page reports that updates are
//! off. First-start questions, start counts and the donate/star strips stay local.

use std::sync::Mutex;
use std::time::Duration;

pub const REPO: &str = "https://github.com/gelenmedya/rustyfiles";
/// AppUserModelID of the installed app (Velopack names shortcuts "velopack.<pack id>").
pub const APP_ID: &str = "velopack.rustyfiles";

/// The id this copy's windows have on the taskbar: the portable copy's own, so that its windows neither group under the installed
/// copy's pinned button nor start the installed copy from it (discussion 1208). Notifications keep [`APP_ID`], which is the one
/// a shortcut is registered for.
pub fn window_app_id() -> &'static str {
    if rf_win::portable::data_dir().is_some() { "velopack.rustyfiles.portable" } else { APP_ID }
}

/// Offline copies never apply an update at start.
pub fn applies_update_at_start(_first_arg: Option<&str>, _packaged: bool, _pending: Option<&str>, _dismissed: Option<&str>) -> bool {
    false
}

fn ticks_dialogs(already_on: bool, turned_off_by_hand: bool) -> bool {
    !already_on && !turned_off_by_hand
}

/// First thing in `main`. The offline build has no Velopack hooks.
pub fn startup() {}

fn after_install_or_update() {}

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    /// Not installed by Velopack: no updates.
    NotInstalled,
    /// The Microsoft Store edition (an MSIX package): the Store updates it, Velopack never looks. Nothing waiting there, or the
    /// Store could not be asked.
    Store,
    /// The Store edition: the Store has a newer version; the About page and the Status Center lead to its page.
    StoreUpdate,
    Idle,
    Checking,
    UpToDate,
    /// Found by a check that was not to download it (auto-download is off): the About page offers to download it.
    Available(String),
    /// Version and percent downloaded.
    Downloading(String, u8),
    /// The delta packages have arrived and the full package is being built from them: no percent
    /// of its own, and it can take a minute (issue 3319: the card said "Downloading · 70%" for
    /// that whole time, so the update looked stuck).
    Preparing(String),
    /// Downloaded: applied on restart (or at the next start anyway).
    Ready(String),
    Failed(String),
}

/// Shown on About when a check is asked for: this build never looks.
pub const OFFLINE_UPDATES: &str = "Updates are disabled in this offline build.";

static STATE: Mutex<Option<State>> = Mutex::new(None);

/// The mark that makes a release an important one: a line in its release notes on GitHub, an HTML comment, so nobody reading the
/// notes sees it. WHY (0.8.6 left the dock empty): an update was always
/// announced the same quiet way, "ready, restart", which a fix for a broken dock should not be.
pub const IMPORTANT_MARK: &str = "<!-- rustyfiles: important -->";

/// Whether the downloaded `version` brings an important fix.
pub fn is_important(_version: &str) -> bool {
    false
}

pub fn state() -> State {
    STATE.lock().unwrap().clone().unwrap_or(State::Failed(OFFLINE_UPDATES.into()))
}

fn set(s: State) {
    *STATE.lock().unwrap() = Some(s);
}

/// When the downloaded update became ready (the Status Center button pulses for a few seconds).
pub fn ready_since() -> Option<std::time::Instant> {
    None
}

/// A check or download is running (the About page redraws while this is true).
pub fn busy() -> bool {
    false
}

/// The update channel of the settings (About page), as the update checks read it: they run off the UI thread and cannot ask
/// the settings themselves. Set at start and before every check. Stored as a number: 0 Stable, 1 Canary, 2 Nightly.
static CHANNEL: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

pub fn set_update_channel(channel: crate::settings::UpdateChannel) {
    use crate::settings::UpdateChannel;
    let n = match channel { UpdateChannel::Stable => 0, UpdateChannel::Canary => 1, UpdateChannel::Nightly => 2 };
    CHANNEL.store(n, std::sync::atomic::Ordering::Relaxed);
}

/// Whether a version is a beta: it has a pre-release part ("0.7.0-beta.1"; build metadata after a plus does not count). Pure.
pub fn is_beta(version: &str) -> bool {
    version.split('+').next().unwrap_or("").contains('-')
}

/// This build's version. "0.1.0 · b241ace · 2026.11.08 02:40": the version, the commit and when it was built. The year stands first so the day and the
/// month cannot be swapped when the stamp is read (issue 1943).
pub fn version_full() -> String {
    let built = env!("RUSTYFILES_BUILT").parse::<i64>().ok().and_then(|s| chrono::DateTime::from_timestamp(s, 0));
    let when = built.map(|t| build_stamp(&t.with_timezone(&chrono::Local))).unwrap_or_default();
    format!("{} · {} · {when}", version(), env!("RUSTYFILES_COMMIT"))
}

fn build_stamp<Tz: chrono::TimeZone>(when: &chrono::DateTime<Tz>) -> String
where
    Tz::Offset: std::fmt::Display,
{
    when.format("%Y.%m.%d %H:%M").to_string()
}

pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// Whether the difference packages between the installed version and the newest one are less to download than the full package.
/// Pure.
pub fn deltas_are_the_smaller_download(deltas: &[u64], full: u64) -> bool {
    let sum = deltas.iter().fold(0u64, |all, one| all.saturating_add(*one));
    !deltas.is_empty() && sum < full
}

/// Looks for an update. The offline build never contacts a server: the About page is told that updates are disabled.
pub fn check(_download: bool) {
    set(State::Failed(OFFLINE_UPDATES.into()));
}

/// [`check`] from the background checks.
pub fn check_quietly(download: bool) {
    check(download);
}

/// Whether the feed's newest version `target` is newer than the update `waiting` for the restart, using SemVer precedence.
pub fn newer_than_waiting(target: &str, waiting: &str) -> bool {
    use std::cmp::Ordering;

    fn split(v: &str) -> Option<([&str; 3], Option<&str>)> {
        let v = v.trim().trim_start_matches('v');
        let v = v.split_once('+').map_or(v, |(version, _)| version);
        let (core, prerelease) = v.split_once('-').map_or((v, None), |(core, pre)| (core, Some(pre)));
        let mut parts = core.split('.');
        let nums = [parts.next()?, parts.next()?, parts.next()?];
        if parts.next().is_some() {
            return None;
        }
        Some((nums, prerelease))
    }

    let (Some((t, tp)), Some((w, wp))) = (split(target), split(waiting)) else { return false };
    for (a, b) in t.iter().zip(w.iter()) {
        match a.parse::<u64>().ok().cmp(&b.parse::<u64>().ok()) {
            Ordering::Greater => return true,
            Ordering::Less => return false,
            Ordering::Equal => {}
        }
    }
    match (tp, wp) {
        (None, Some(_)) => true,
        (Some(_), None) => false,
        (Some(a), Some(b)) => a > b,
        (None, None) => false,
    }
}

/// Downloads the update a check found. Offline: nothing is downloaded.
pub fn download_available() {
    set(State::Failed(OFFLINE_UPDATES.into()));
}

/// Starts the background checks. The offline build never starts them.
pub fn spawn_checks(_cx: &mut gpui::App, _changed: impl Fn(&mut gpui::App) + 'static) {
    set(State::Failed(OFFLINE_UPDATES.into()));
}

/// Redraws the windows a few times a second while a check or download runs (progress on About).
pub async fn redraw_while_busy(cx: &mut gpui::AsyncApp) {
    cx.background_executor().timer(Duration::from_millis(50)).await;
    cx.update(|cx| cx.refresh_windows());
}

/// [`restart_to_update`] as the interface asks for it: every window's open tabs are written first.
pub fn restart_to_update_saving(cx: &mut gpui::App) {
    let _ = cx;
}

/// Restarts into the downloaded update. Offline: there is never one waiting.
pub fn restart_to_update() {}

/// The one-time "star it on GitHub" strip: after a week and 30 starts, until answered.
pub fn star_due(s: &crate::settings::Settings) -> bool {
    let now = chrono::Utc::now().timestamp_millis();
    !s.star_asked && s.first_start_ms > 0 && s.starts >= 30 && now - s.first_start_ms >= 7 * 24 * 3600 * 1000
}

/// Where a coffee is bought (the README's button).
pub const DONATE: &str = "https://www.buymeacoffee.com/ozerguzel";

const DAY_MS: i64 = 24 * 3600 * 1000;

/// The "buy me a coffee" strip: after two weeks and 40 starts, then again some weeks after each
/// answer, until turned off. Never on the same day as the star strip.
pub fn donate_due(s: &crate::settings::Settings) -> bool {
    donate_due_at(s, chrono::Utc::now().timestamp_millis())
}

fn donate_due_at(s: &crate::settings::Settings, now: i64) -> bool {
    if s.donate_never || star_due(s) || s.first_start_ms == 0 {
        return false;
    }
    if s.starts < 40 {
        return stuck_count_due(s, now);
    }
    let first = s.first_start_ms + 14 * DAY_MS;
    now >= first.max(s.donate_next_ms)
}

/// An install from before this had a count of starts that stood still while it ran in the background (`count_window_from_none`
/// has the reason): 2026-12-20, about when that was fixed.
const COUNT_FIXED_MS: i64 = 1_797_724_800_000;

/// The coffee strip for an install whose count stood still: it runs in the background, is two weeks old, was never shown the strip
/// and could not reach the 40 starts. It gets the strip once without them (the user, 2026-12-19); after its answer the usual rule
/// holds, with a count that moves again. An install made after the fix is not one of these.
fn stuck_count_due(s: &crate::settings::Settings, now: i64) -> bool {
    s.donate_seen == 0 && s.run_in_background && s.first_start_ms < COUNT_FIXED_MS && now >= s.first_start_ms + 14 * DAY_MS
}

/// How long the strip stays away after an answer: longer after a coffee than after "later".
pub fn donate_answered(s: &mut crate::settings::Settings, donated: bool) {
    let now = chrono::Utc::now().timestamp_millis();
    s.donate_next_ms = now + if donated { 120 } else { 30 } * DAY_MS;
    s.donate_seen = s.donate_seen.saturating_add(1);
}

/// Counted at each start of the app that opens a window (not for test copies or a dialog-only start). The very first start of a
/// new install also asks whether folders open in rustyfiles (`ask_first_start`).
pub fn count_start(cx: &mut gpui::App) {
    if std::env::var_os("RUSTYFILES_CONFIG_DIR").is_some() {
        return;
    }
    START_COUNTED.store(true, std::sync::atomic::Ordering::Relaxed);
    let now = chrono::Utc::now().timestamp_millis();
    let first = cx.global::<crate::settings::Settings>().first_start_ms == 0;
    crate::settings::update(cx, |s| {
        if s.first_start_ms == 0 {
            s.first_start_ms = now;
        }
        s.starts = s.starts.saturating_add(1);
    });
    if first {
        FIRST_START_ASK.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

/// The window of a start that [`count_start`] counted is about to open: its opening is not counted a second time.
static START_COUNTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether a main window that opens while none is open is one more start. Pure.
fn window_counts_as_a_start(test_copy: bool, start_just_counted: bool) -> bool {
    !test_copy && !start_just_counted
}

/// A main window opens while none was open: one more start, for a copy that waits in the notification area or started at sign-in
/// with no window. There a window opens with no new process, so `starts` stood still, and the star and coffee strips, which wait
/// for 30 and 40 starts ([`star_due`], [`donate_due`]), never came. That is nearly everyone since running in the background became
/// the default (1.2.2): the strips were seen by far fewer people from then on. A window opening beside an open one is not a start,
/// as a second tab never was.
pub fn count_window_from_none(cx: &mut gpui::App) {
    let test_copy = std::env::var_os("RUSTYFILES_CONFIG_DIR").is_some();
    if !window_counts_as_a_start(test_copy, START_COUNTED.swap(false, std::sync::atomic::Ordering::Relaxed)) {
        return;
    }
    crate::settings::update(cx, |s| s.starts = s.starts.saturating_add(1));
}

/// Whether the first start asks to take over folders: not for a portable copy (it leaves the registry alone), not when another
/// file manager already opens folders for this user (taking that over would be a surprise; Quick setup offers it instead), and not
/// for the Microsoft Store edition (there the user turns it on in Settings or Quick setup).
fn asks_at_first_start(portable: bool, other_handler: bool, packaged: bool) -> bool {
    !portable && !other_handler && !packaged
}

/// Set by the first start of a new install ([`count_start`]) and taken when its first window is up ([`ask_first_start`]).
static FIRST_START_ASK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A new install asks once, in its first window, whether folders open in rustyfiles: the default file manager (Win+E, folders on
/// the desktop, the Recycle Bin, other programs' "Show in folder"), the catch of the Explorer windows other programs open, and, as
/// a tick in the question, rustyfiles in other programs' Open / Save dialogs. "Not now" leaves all of it to Quick setup on Home
/// and to Settings. Existing installs are not asked and keep what they have.
pub fn ask_first_start(cx: &mut gpui::App) {
    if !FIRST_START_ASK.swap(false, std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    let portable = rf_win::portable::data_dir().is_some();
    let asks = cx.background_executor().spawn(async move {
        // let the window settle first, as the question about an interrupted copy does
        std::thread::sleep(Duration::from_millis(700));
        let classes = rf_win::default_fm::CLASSES;
        let other = rf_win::default_fm::other_folder_handler(classes).is_some_and(|o| o.program_exists);
        if !asks_at_first_start(portable, other, rf_win::package::is_packaged()) || rf_win::default_fm::is_enabled(classes) {
            return None;
        }
        Some(ticks_dialogs(rf_win::dialog_reg::is_enabled(rf_win::dialog_reg::CLASSES), crate::file_dialogs_turned_off_by_hand()))
    });
    cx.spawn(async move |cx| {
        let Some(dialogs) = asks.await else { return };
        let _ = cx.update(|cx| {
            let Some(w) = cx.active_window().or_else(|| cx.windows().first().copied()) else { return };
            let _ = w.update(cx, |_, window, cx| first_start_question(dialogs, window, cx));
        });
    })
    .detach();
}

/// The first question's text. While Smart App Control is on it ends with a line about the Open / Save dialogs: it blocks their
/// unsigned DLL inside browsers (issue 4165). The tick is left as it is; the user decides.
fn first_start_message() -> String {
    let base = crate::t!("Evet derseniz rustyfiles varsayılan dosya yöneticiniz olur: masaüstündeki klasörler, Win+E, Geri Dönüşüm Kutusu ve başka programların \"Klasörde göster\" komutu rustyfiles'ta açılır. İstediğiniz zaman Ayarlar'dan ya da Ana Sayfa'daki Hızlı kurulum'dan değiştirebilirsiniz.").to_string();
    if rf_win::smart_app_control::is_on() {
        format!("{base}\n\n{}", crate::t!("Akıllı Uygulama Denetimi açık: \"Aç / Kaydet pencerelerinde rustyfiles\" işaretliyken tarayıcılarda indirmeler engellenebilir (rustyfiles imzalanana kadar)."))
    } else {
        base
    }
}
fn first_start_question(dialogs: bool, window: &mut gpui::Window, cx: &mut gpui::App) {
    use crate::prompt::{Button, Check, Kind};
    let tick = std::rc::Rc::new(std::cell::Cell::new(dialogs));
    let picked = tick.clone();
    let yes = Button::new(crate::t!("Evet"), Kind::Primary, move |_, window, cx| {
        log::warn!("first start: the user chose rustyfiles as the file manager (Open / Save dialogs: {})", picked.get());
        crate::suggest::open_folders_in_rustyfiles(picked.get(), window, cx);
        Ok(())
    });
    let later = Button::new(crate::t!("Şimdi değil"), Kind::Normal, |_, _, _| Ok(()));
    let check = Check { label: crate::t!("Aç / Kaydet pencerelerinde rustyfiles").into(), note: "".into(), on: tick };
    crate::prompt::show_with_checks(
        crate::t!("Klasörler rustyfiles'ta açılsın mı?"),
        Some(first_start_message()),
        Vec::new(),
        vec![check],
        vec![yes, later],
        None,
        window,
        cx,
    );
}

#[cfg(test)]
mod tests {
    /// The restart into an update ends the process without closing a window, so the open tabs are saved by the one way in the
    /// interface has (issue 3684). No button may start the restart by itself again.
    #[test]
    fn every_restart_button_saves_the_open_tabs_first() {
        for (name, src) in [
            ("settings_view.rs", include_str!("settings_view.rs")),
            ("status_center.rs", include_str!("status_center.rs")),
            ("workspace.rs", include_str!("workspace.rs")),
        ] {
            assert!(!src.contains("spawn(crate::installer::restart_to_update)"), "{name} restarts without saving the session");
            assert!(src.contains("restart_to_update_saving(cx)"), "{name}");
        }
    }

    use super::{State, build_stamp, donate_answered, donate_due, is_beta, star_due, newer_than_waiting, asks_at_first_start, ticks_dialogs, window_counts_as_a_start, OFFLINE_UPDATES};

    #[test]
    fn the_first_question_ticks_the_open_save_dialogs_unless_the_user_turned_them_off() {
        assert!(ticks_dialogs(false, false), "a first install");
        assert!(!ticks_dialogs(false, true), "someone who turned them off (issue 3007)");
        assert!(!ticks_dialogs(true, false));
        assert!(!ticks_dialogs(true, true));
    }

    /// Nothing registers rustyfiles in the shell's or COM's classes without a click: not the install hook and not the first start
    /// (issue 3698: done silently by an unsigned installer, that is what antivirus programs call a trojan).
    #[test]
    fn an_install_and_a_first_start_register_nothing_by_themselves() {
        let src = include_str!("installer.rs");
        let part = |from: &str, to: &str| {
            let a = src.find(from).unwrap_or_else(|| panic!("{from}"));
            &src[a..a + src[a..].find(to).unwrap_or_else(|| panic!("{to}"))]
        };
        let hooks = part("pub fn startup()", "fn after_install_or_update()");
        assert!(!hooks.contains("DialogReg::Enable") && !hooks.contains("default_fm::enable"), "the install hook");
        let first = part("pub fn count_start(", "fn first_start_question(");
        assert!(!first.contains("default_fm::enable") && !first.contains("set_file_dialogs") && !first.contains("DialogReg::Enable"), "the first start");
    }

    #[test]
    fn the_build_stamp_reads_year_first() {
        let when = chrono::DateTime::from_timestamp(1_793_000_000, 0).unwrap();
        assert_eq!(build_stamp(&when), "2026.10.26 07:33");
    }

    #[test]
    fn a_check_reports_that_updates_are_disabled() {
        super::check(true);
        assert_eq!(super::state(), State::Failed(OFFLINE_UPDATES.into()));
        assert!(!super::busy());
        assert!(!super::applies_update_at_start(None, false, None, None));
    }

    #[test]
    fn versions_and_first_start_rules_stay() {
        assert!(is_beta("1.3.5-beta.2"));
        assert!(!is_beta("1.3.5"));
        assert!(newer_than_waiting("1.3.6", "1.3.5"));
        assert!(asks_at_first_start(false, false, false));
        assert!(!asks_at_first_start(true, false, false));
        assert!(!window_counts_as_a_start(true, false));
        let _ = (star_due, donate_due, donate_answered);
    }
}

//! What the F1 menu saves, read again at every start.
//!
//! The menu (`victory_gpu::host::menu`) writes its changes to the file
//! `VICTORY_MENU_FILE` names. Here that is `configuracoes-f1.txt` beside this
//! program, and its lines are put into the start's settings: the menu's own
//! choices (`VICTORY_MENU_DLSS`, `_FRAMEGEN`, `_FPS`, `_CONSOLE`, `_RES`,
//! `_S_RES`) over the command line's options, the layer's switches over the
//! profile and over what the `.cmd` set (an empty value: left out). The
//! choices in effect are then given back to the menu to show, and the menu is
//! told how to start this program again (`VICTORY_MENU_PLAY`, `_ARGS`).
//!
//! A start the menu restarts inherits this process's environment, profile
//! included. So the `VICTORY_...` variables the first start found are kept in
//! `VICTORY_COMPAT_ORIGINAL`, and a restart goes back to exactly those before
//! reading the file again: a setting reset in the menu is reset there too.

use std::path::{Path, PathBuf};

const ORIGINAL: &str = "VICTORY_COMPAT_ORIGINAL";
const SEP: char = '\u{1f}';
const FILE: &str = "configuracoes-f1.txt";
const DLSS_MODES: [&str; 5] = ["off", "dlaa", "quality", "balanced", "performance"];
/// The Series S picture heights the menu offers, and the DLSS mode of each.
const S_SIZES: [(&str, &str); 4] = [("1080", "dlaa"), ("720", "quality"), ("626", "balanced"), ("540", "performance")];
const RESOLUTIONS: [&str; 3] = ["1440", "1080to1440", "4k"];

/// The launcher's choices, from the command line and then the menu's file.
pub struct Escolhas {
    pub dlss: String,
    /// Frames shown for each one rendered; `None`: no frame generation.
    pub framegen: Option<u32>,
    pub fps: u32,
    pub series_x: bool,
    /// Series X picture: `1440`, `1080to1440` or `4k`.
    pub res: String,
}

// SAFETY (every set_var / remove_var here): called first thing in `main`,
// before any thread exists.
fn set(k: &str, v: &str) {
    unsafe { std::env::set_var(k, v) }
}
fn unset(k: &str) {
    unsafe { std::env::remove_var(k) }
}

fn victory_vars() -> Vec<(String, String)> {
    std::env::vars_os()
        .filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?)))
        .filter(|(k, _)| k.starts_with("VICTORY_") && k != ORIGINAL)
        .collect()
}

/// The `VICTORY_...` variables back to the first start's (see the module's note).
fn first_start_environment() {
    match std::env::var(ORIGINAL) {
        Ok(kept) => {
            for (k, _) in victory_vars() {
                unset(&k);
            }
            for (k, v) in kept.split(SEP).filter_map(|kv| kv.split_once('=')) {
                set(k, v);
            }
        }
        Err(_) => {
            let kept: Vec<String> = victory_vars().iter().map(|(k, v)| format!("{k}={v}")).collect();
            set(ORIGINAL, &kept.join(&SEP.to_string()));
        }
    }
}

/// The lines `NAME=value` of the menu's file.
fn parse(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.trim().to_owned(), v.trim().to_owned()))
        .filter(|(k, _)| k.starts_with("VICTORY_") && k.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_'))
        .collect()
}

fn menu_file(here: &Path) -> PathBuf {
    std::env::var_os("VICTORY_MENU_FILE").filter(|v| !v.is_empty()).map_or_else(|| here.join(FILE), PathBuf::from)
}

/// Before the profile: the environment of the first start, then the menu's file over
/// `escolhas` and the environment. Must run before any thread is started.
pub fn before_profile(escolhas: &mut Escolhas) {
    first_start_environment();
    let here = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_default();
    let file = menu_file(&here);
    set("VICTORY_MENU_FILE", &file.to_string_lossy());
    let menu = parse(&std::fs::read_to_string(&file).unwrap_or_default());
    apply(escolhas, &menu);
}

fn apply(e: &mut Escolhas, menu: &[(String, String)]) {
    let saved = |k: &str| menu.iter().rev().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
    if let Some(c) = saved("VICTORY_MENU_CONSOLE") {
        e.series_x = c == "series-x";
    }
    if let Some(r) = saved("VICTORY_MENU_RES").filter(|r| RESOLUTIONS.contains(r)) {
        r.clone_into(&mut e.res);
    }
    if let Some(d) = saved("VICTORY_MENU_DLSS").filter(|d| DLSS_MODES.contains(d)) {
        d.clone_into(&mut e.dlss);
    }
    // On Series S the picture is the DLSS mode (the menu keeps the two matched).
    if !e.series_x
        && e.dlss != "off"
        && let Some((_, mode)) = saved("VICTORY_MENU_S_RES").and_then(|r| S_SIZES.iter().find(|(h, _)| *h == r))
    {
        (*mode).clone_into(&mut e.dlss);
    }
    // 0: off; 2 to 6: that many frames shown for each one rendered (1, from an older file: 2).
    if let Some(n) = saved("VICTORY_MENU_FRAMEGEN") {
        e.framegen = n.parse::<u32>().ok().filter(|n| (1..=6).contains(n)).map(|n| n.max(2));
    }
    if let Some(f) = saved("VICTORY_MENU_FPS").and_then(|f| f.parse::<u32>().ok()).filter(|f| (1..=1000).contains(f)) {
        e.fps = f;
    }
    // The layer's switches: over the profile and the `.cmd`. Empty: left out (the profile
    // takes an empty variable as "leave out"; `after_profile` removes the rest).
    for (k, v) in menu.iter().filter(|(k, _)| !k.starts_with("VICTORY_MENU_")) {
        set(k, v);
    }
}

/// After the profile: empty variables removed, and what the menu shows and restarts with.
pub fn after_profile(e: &Escolhas) {
    for (k, v) in victory_vars() {
        if v.is_empty() {
            unset(&k);
        }
    }
    let dlss_on = std::env::var_os("VICTORY_DLSS").is_some_and(|v| v == "1");
    let framegen_on = dlss_on && std::env::var_os("VICTORY_FRAMEGEN").is_some_and(|v| v == "1");
    set("VICTORY_MENU_CONSOLE", if e.series_x { "series-x" } else { "series-s" });
    set("VICTORY_MENU_RES", &e.res);
    let s_res = S_SIZES.iter().find(|(_, m)| *m == e.dlss).map_or("720", |(h, _)| *h);
    set("VICTORY_MENU_S_RES", if dlss_on { s_res } else { "720" });
    set("VICTORY_MENU_DLSS", if dlss_on { &e.dlss } else { "off" });
    set("VICTORY_MENU_FRAMEGEN", &if framegen_on { e.framegen.unwrap_or(0) } else { 0 }.to_string());
    set("VICTORY_MENU_FPS", &e.fps.to_string());
    // SAVE AND RESTART: this program with this start's arguments, from PowerShell.
    if let Ok(me) = std::env::current_exe() {
        set("VICTORY_MENU_PLAY", &me.to_string_lossy());
        let args: Vec<String> = std::env::args().skip(1).map(|a| format!("'{}'", a.replace('\'', "''"))).collect();
        set("VICTORY_MENU_ARGS", &args.join(" "));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain() -> Escolhas {
        Escolhas { dlss: "quality".into(), framegen: Some(2), fps: 60, series_x: false, res: "1440".into() }
    }

    #[test]
    fn the_menus_choices_go_over_the_options() {
        let mut e = plain();
        let menu = parse("# x\r\nVICTORY_MENU_DLSS=balanced\r\nVICTORY_MENU_FRAMEGEN=0\r\nVICTORY_MENU_FPS=120\r\nVICTORY_MENU_CONSOLE=series-x\r\nVICTORY_MENU_RES=4k\r\n");
        apply(&mut e, &menu);
        assert_eq!((e.dlss.as_str(), e.framegen, e.fps, e.series_x, e.res.as_str()), ("balanced", None, 120, true, "4k"));
    }

    #[test]
    fn series_s_picture_is_the_dlss_mode() {
        let mut e = plain();
        apply(&mut e, &parse("VICTORY_MENU_S_RES=540\nVICTORY_MENU_FRAMEGEN=3\n"));
        assert_eq!((e.dlss.as_str(), e.framegen), ("performance", Some(3)));
        let mut e = plain();
        e.dlss = "off".into();
        apply(&mut e, &parse("VICTORY_MENU_S_RES=540\n"));
        assert_eq!(e.dlss, "off");
    }
}

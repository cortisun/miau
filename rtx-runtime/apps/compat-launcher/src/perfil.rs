//! The renderer settings the RTX variant is tuned with. Without them its
//! fixes stay off. A `VICTORY_...` variable already set by the user wins, and
//! one set to an empty value leaves that setting out.

use std::path::PathBuf;

const SETTINGS: &[(&str, &str)] = &[
    // Submission and copy machinery
    ("VICTORY_THIN", "1"),
    ("VICTORY_JOIN_PARTS", "8"),
    ("VICTORY_RELAY", "2"),
    ("VICTORY_RELAY_COPY", "1"),
    ("VICTORY_WIDE_BACK", "1"),
    ("VICTORY_CARD_REHASH_RUNS", "1"),
    ("VICTORY_JOIN_COPIES", "1"),
    ("VICTORY_CARD_STEPS", "2"),
    ("VICTORY_CARD_AWAKE", "1"),
    ("VICTORY_CARD_BUFFERS_MIN_KB", "64"),
    ("VICTORY_INDIRECT_WINDOW", "1"),
    ("VICTORY_INDIRECT_BATCH", "2"),
    ("VICTORY_UPLOAD_AHEAD", "1"),
    ("VICTORY_SHOW_AFTER", "1"),
    ("VICTORY_MAP_THREADS", "1"),
    // A frame's texture passes within 8 ms together; helpers woken at each submission's start
    // (foxhound 0.2.0-pre.4, from its PR #13; its launcher sets 8 and 1)
    ("VICTORY_TEXSPK_PASS_MS", "8"),
    ("VICTORY_PASSES_HOT", "1"),
    // The layer's threads a frame waits for, above normal priority (foxhound: cutscene worst second 74.8 -> 63.8 ms)
    ("VICTORY_HELPER_PRIORITY", "1"),
    // Shader writes into big write-combined copies stay on the card
    ("VICTORY_WC_NO_BACK", "1"),
    ("VICTORY_WC_NO_BACK_MIN_KB", "1024"),
    // The title's page-mapping copies kept without Windows views
    ("VICTORY_SOFT_VIEWS", "copies"),
    // Textures
    ("VICTORY_TEXTURE_POOL", "1"),
    ("VICTORY_RIPE_BLOCKS", "0"),
    ("VICTORY_TEXTURE_NO_WAIT", "1"),
    ("VICTORY_TEXTURE_CATCHUP", "0"),
    ("VICTORY_TEXTURE_STAGE_MS", "16"),
    ("VICTORY_LEVELS_ON_DEMAND", "0"),
    ("VICTORY_PRELUDE_UPLOADS", "1"),
    ("VICTORY_SHOW_NEW_LATER", "1"),
    ("VICTORY_POOL_SMALL", "0"),
    ("VICTORY_TABLED_REREAD", "1"),
    ("VICTORY_QUEUE_HOST_TEXTURES", "0"),
    // Descriptor heaps' records
    ("VICTORY_HEAP_SYNC_FIRST", "1"),
    ("VICTORY_SYNC_IN_PLACE", "1"),
    ("VICTORY_SPANS_QUICK", "1"),
    ("VICTORY_SYNC_FINE", "1"),
    ("VICTORY_HEAP_SYNC_AT_SUBMIT", "1"),
    // Light without the title's ray tracing
    ("VICTORY_AMBIENT", "0.8"),
    ("VICTORY_AMBIENT_AIR", "1"),
    ("VICTORY_AMBIENT_SPECULAR", "1"),
    // Pixel programs keep the console's early depth test
    ("VICTORY_EARLY_DEPTH", "1"),
    // Left out: the decal heap's defragmentation and the heat-haze pass
    ("VICTORY_LEAVE_OUT", "02384a60fda6f2d0,731a39171b568298"),
    // Pipelines the title makes are written down, for `victory warm`
    ("VICTORY_PIPELINE_BOOK", "1"),
    // Memory stack (skornuta): texture slots left unused are given back, old command allocators
    // are taken anew, small buffers share card memory (off since .8; on again 2026-11-28)
    ("VICTORY_SLOT_EVICT", "1"),
    ("VICTORY_ALLOCATOR_TRIM", "1"),
    ("VICTORY_BUDGET_PACK", "1"),
];

/// Must run before any thread is started.
/// `series_x`: the Series X picture (`1440`, `1080to1440`, `4k`); `framegen`: frames shown
/// for each one rendered.
pub fn apply(dlss: Option<&str>, series_x: Option<&str>, fps: u32, framegen: Option<u32>) {
    let set = |k: &str, v: &str| match std::env::var_os(k) {
        // SAFETY: called first thing in `main`, before any thread exists.
        None => unsafe { std::env::set_var(k, v) },
        // SAFETY: as above.
        Some(v) if v.is_empty() => unsafe { std::env::remove_var(k) },
        Some(_) => {}
    };
    for (k, v) in SETTINGS {
        set(k, v);
    }
    // Measured in the open world on an i5-10400F and RTX 4070 SUPER: 94 -> 84 ms a frame.
    set("VICTORY_PORT_CONSTANTS", "1");
    set("VICTORY_FRAME_INTERVAL_US", &(1_000_000 / fps).to_string());
    match series_x {
        Some("1440") => set("VICTORY_NATIVE_1440P", "1"),
        Some("1080to1440") => set("VICTORY_RENDER_1080P", "1"),
        _ => {}
    }
    if let Some(mode) = dlss
        && let Some(dir) = streamline()
    {
        set("VICTORY_DLSS", "1");
        set("VICTORY_DLSS_MODE", mode);
        set("VICTORY_STREAMLINE_DIR", &dir.to_string_lossy());
        if let Some(x) = framegen {
            set("VICTORY_FRAMEGEN", "1");
            set("VICTORY_FRAMEGEN_X", &x.to_string());
            set("VICTORY_TEXTURE_ROOM_PERCENT", "80");
        }
    }
}

/// NVIDIA's files, if they are on this PC already. Nothing is downloaded.
fn streamline() -> Option<PathBuf> {
    let named = std::env::var_os("VICTORY_STREAMLINE_DIR").map(PathBuf::from);
    let fetched = std::env::var_os("LOCALAPPDATA").map(|d| {
        ["victory", "nvidia-sdk", "Streamline", "bin", "x64"]
            .iter()
            .fold(PathBuf::from(d), |p, part| p.join(part))
    });
    [named, fetched]
        .into_iter()
        .flatten()
        .find(|d| d.join("sl.interposer.dll").is_file())
}

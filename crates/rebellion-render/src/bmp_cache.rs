//! BMP texture cache for DLL-extracted UI assets.
//!
//! Provides `BmpCache`, a lazy-loading egui texture registry keyed by
//! `(DllSource, resource_id)`.  Callers request a texture by DLL source and
//! numeric resource ID; on first access the cache locates the BMP on disk,
//! decodes it via the `image` crate, and registers it as an egui texture.
//! Subsequent calls return the cached `TextureHandle` immediately.
//!
//! # Path convention
//!
//! Original BMPs are staged as:
//! ```text
//! {base_path}/{dll-name}-dll/BMP/{resource_id}.bmp
//! ```
//! e.g. `data/base/ui/strategy-dll/BMP/10553.bmp` on native and
//! `web/data/ui/strategy-dll/BMP/10553.bmp` on WASM (staged by `build-wasm.sh`)
//!
//! Approved HD PNGs (optional) live at:
//! ```text
//! {hd_path}/{dll-name}/{resource_id}.png
//! ```
//! They are considered only when [`AssetRenderProfile::FaithfulHd`] is selected.
//! The default [`AssetRenderProfile::OriginalParity`] always renders the
//! original staged bytes with nearest-neighbor sampling.
//!
//! # WASM
//!
//! On `wasm32` targets, BMP bytes are loaded from the single-request runtime
//! asset pack (or the loose-file development fallback) into a static
//! `WASM_BMP_CACHE`. The WASM `load_texture()` reads from this cache, decodes
//! only requested images via `image::load_from_memory()`, and registers the
//! result as an egui texture — identical to the native path minus filesystem
//! I/O.
//!
//! Call [`set_bmp_cache()`] from the app's WASM loading screen after unpacking
//! the runtime asset bytes, before the game loop starts.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use egui_macroquad::egui::{self, TextureHandle, TextureOptions};
use macroquad::prelude::{FilterMode, Texture2D};
#[cfg(not(target_arch = "wasm32"))]
use serde::Deserialize;
#[cfg(not(target_arch = "wasm32"))]
use sha2::{Digest, Sha256};

#[cfg(target_arch = "wasm32")]
const DATA_PREFIX: &str = "web/data/base";
#[cfg(not(target_arch = "wasm32"))]
const DATA_PREFIX: &str = "data/base";

#[cfg(target_arch = "wasm32")]
const HD_PREFIX: &str = "web/data/hd";
#[cfg(not(target_arch = "wasm32"))]
const HD_PREFIX: &str = "data/hd";

// ---------------------------------------------------------------------------
// WASM BMP byte cache (mirrors WASM_FILE_CACHE in rebellion-data/src/lib.rs)
// ---------------------------------------------------------------------------

/// Static cache of pre-fetched BMP/PNG bytes for WASM builds.
///
/// Keys are `"{dll-dir-name}/{resource_id}"` — e.g. `"strategy-dll/10553"`.
/// Values are the raw file bytes (BMP or PNG).
#[cfg(target_arch = "wasm32")]
static WASM_BMP_CACHE: std::sync::LazyLock<std::sync::Mutex<HashMap<String, Vec<u8>>>> =
    std::sync::LazyLock::new(|| std::sync::Mutex::new(HashMap::new()));

/// Pre-load BMP/PNG bytes for WASM.  Call from the loading screen after
/// fetching UI assets via HTTP, before the game loop starts.
///
/// The map key format is `"{dll-dir-name}/{resource_id}"` — e.g.
/// `"strategy-dll/10553"` for a BMP, or `"hd/strategy-dll/10553"` for an
/// HD PNG override.
#[cfg(target_arch = "wasm32")]
pub fn set_bmp_cache(cache: HashMap<String, Vec<u8>>) {
    *WASM_BMP_CACHE.lock().unwrap() = cache;
}

/// Look up pre-fetched bytes for a single BMP/PNG resource on WASM.
#[cfg(target_arch = "wasm32")]
fn get_bmp_bytes(dll_dir: &str, resource_id: u32) -> Option<Vec<u8>> {
    let key = format!("{}/{}", dll_dir, resource_id);
    WASM_BMP_CACHE.lock().unwrap().get(&key).cloned()
}

/// Look up pre-fetched HD PNG override bytes on WASM.
#[cfg(target_arch = "wasm32")]
fn get_hd_bytes(dll_dir: &str, resource_id: u32) -> Option<Vec<u8>> {
    let key = format!("hd/{}/{}", dll_dir, resource_id);
    WASM_BMP_CACHE.lock().unwrap().get(&key).cloned()
}

// ---------------------------------------------------------------------------
// Render profile
// ---------------------------------------------------------------------------

/// Selects whether the renderer may substitute reviewed HD assets.
///
/// Original parity is intentionally the default. Merely placing a PNG in
/// `data/hd` must never change parity screenshots or release acceptance.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum AssetRenderProfile {
    /// Decode the original resources and sample them without interpolation.
    #[default]
    OriginalParity,
    /// Prefer manifest-approved HD resources, falling back to the originals.
    FaithfulHd,
}

impl AssetRenderProfile {
    /// Stable configuration value used by the native environment variable and
    /// future browser-pack manifest.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::OriginalParity => "original-parity",
            Self::FaithfulHd => "faithful-hd",
        }
    }

    /// Parse a stable profile value. Unknown values fail closed at the caller.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "original" | "original-parity" | "parity" => Some(Self::OriginalParity),
            "faithful-hd" | "hd" => Some(Self::FaithfulHd),
            _ => None,
        }
    }

    const fn allows_hd(self) -> bool {
        matches!(self, Self::FaithfulHd)
    }

    /// The other profile: the switch between the original pictures and the
    /// reviewed HD ones (owner, 2026-12-22).
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            Self::OriginalParity => Self::FaithfulHd,
            Self::FaithfulHd => Self::OriginalParity,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AssetVariant {
    Original,
    FaithfulHd,
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Deserialize)]
struct HdApprovalManifest {
    schema_version: u32,
    profile: String,
    assets: HashMap<String, HdApprovalRecord>,
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Deserialize)]
struct HdApprovalRecord {
    approved: bool,
    review: Option<HdApprovalReview>,
    gates: Option<HdApprovalGates>,
    source: Option<HdApprovalSource>,
    output: Option<HdApprovalOutput>,
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Deserialize)]
struct HdApprovalReview {
    reviewer: String,
    evidence: String,
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Deserialize)]
struct HdApprovalGates {
    human_review: String,
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Deserialize)]
struct HdApprovalSource {
    sha256: String,
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Deserialize)]
struct HdApprovalOutput {
    sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ApprovedHdAsset {
    source_sha256: String,
    output_sha256: String,
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn approved_hd_assets_from_bytes(
    bytes: &[u8],
) -> Result<HashMap<String, ApprovedHdAsset>, String> {
    let manifest: HdApprovalManifest =
        serde_json::from_slice(bytes).map_err(|error| format!("invalid HD manifest: {error}"))?;
    if manifest.schema_version != 1 {
        return Err(format!(
            "unsupported HD manifest schema {}",
            manifest.schema_version
        ));
    }
    if manifest.profile != AssetRenderProfile::FaithfulHd.as_str() {
        return Err(format!(
            "HD manifest profile {:?} is not faithful-hd",
            manifest.profile
        ));
    }

    let mut approved = HashMap::new();
    for (key, record) in manifest.assets {
        if !record.approved {
            continue;
        }
        let review = record
            .review
            .ok_or_else(|| format!("approved HD asset {key:?} has no review record"))?;
        if review.reviewer.trim().is_empty() || review.evidence.trim().is_empty() {
            return Err(format!(
                "approved HD asset {key:?} has incomplete review metadata"
            ));
        }
        let gates = record
            .gates
            .ok_or_else(|| format!("approved HD asset {key:?} has no gate record"))?;
        if gates.human_review != "pass" {
            return Err(format!(
                "approved HD asset {key:?} has not passed human review"
            ));
        }
        let source = record
            .source
            .ok_or_else(|| format!("approved HD asset {key:?} has no source record"))?;
        let source_digest = source.sha256.to_ascii_lowercase();
        if !is_sha256(&source_digest) {
            return Err(format!(
                "approved HD asset {key:?} has an invalid source SHA-256"
            ));
        }
        let output = record
            .output
            .ok_or_else(|| format!("approved HD asset {key:?} has no output record"))?;
        let output_digest = output.sha256.to_ascii_lowercase();
        if !is_sha256(&output_digest) {
            return Err(format!(
                "approved HD asset {key:?} has an invalid output SHA-256"
            ));
        }
        approved.insert(
            key,
            ApprovedHdAsset {
                source_sha256: source_digest,
                output_sha256: output_digest,
            },
        );
    }
    Ok(approved)
}

#[cfg(not(target_arch = "wasm32"))]
fn is_sha256(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn load_approved_hd_assets(hd_root: &Path) -> HashMap<String, ApprovedHdAsset> {
    let manifest_path = hd_root.join("manifest.json");
    match std::fs::read(&manifest_path) {
        Ok(bytes) => match approved_hd_assets_from_bytes(&bytes) {
            Ok(assets) => assets,
            Err(error) => {
                eprintln!(
                    "[bmp_cache] ignoring HD manifest path={} error={}",
                    manifest_path.display(),
                    error
                );
                HashMap::new()
            }
        },
        Err(_) => HashMap::new(),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn read_verified_file(path: &Path, expected_sha256: &str) -> Option<Vec<u8>> {
    let Ok(bytes) = std::fs::read(path) else {
        return None;
    };
    let actual = format!("{:x}", Sha256::digest(&bytes));
    (actual == expected_sha256).then_some(bytes)
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn validated_hd_bytes(
    source_path: &Path,
    output_path: &Path,
    approval: &ApprovedHdAsset,
) -> Option<Vec<u8>> {
    read_verified_file(source_path, &approval.source_sha256)?;
    read_verified_file(output_path, &approval.output_sha256)
}

impl AssetVariant {
    const fn texture_options(self) -> TextureOptions {
        match self {
            Self::Original => TextureOptions::NEAREST,
            Self::FaithfulHd => TextureOptions::LINEAR,
        }
    }
}

// ---------------------------------------------------------------------------
// DllSource
// ---------------------------------------------------------------------------

/// Which DLL a UI resource comes from.
///
/// Maps directly to the `{dll-name}-dll/` staging directory name used by
/// `scripts/stage-ui-assets.py`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DllSource {
    /// `STRATEGY.DLL` — galaxy map chrome, character panels, event screens
    Strategy,
    /// `COMMON.DLL` — global buttons, sliders, main-menu backgrounds
    Common,
    /// `TACTICAL.DLL` — combat HUD, ship sprites, squadron controls
    Tactical,
    /// `GOKRES.DLL` — entity status sprites, character portraits, ship icons
    Gokres,
    /// `REBDLOG.DLL` — in-game alert and dialog frames
    Rebdlog,
    /// `REBEXE.EXE` — cursors, staged by `extract-dll-resources.py --cursors`
    Rebexe,
}

impl DllSource {
    /// Lowercase DLL name used as the staging directory prefix.
    ///
    /// Staging layout: `{base_path}/{dll_dir_name}/BMP/{id}.bmp`
    #[must_use]
    pub fn dll_dir_name(self) -> &'static str {
        match self {
            DllSource::Strategy => "strategy-dll",
            DllSource::Common => "common-dll",
            DllSource::Tactical => "tactical-dll",
            DllSource::Gokres => "gokres-dll",
            DllSource::Rebdlog => "rebdlog-dll",
            DllSource::Rebexe => "rebexe-exe",
        }
    }

    /// Egui texture name prefix (for debug labels).
    #[must_use]
    pub fn texture_prefix(self) -> &'static str {
        match self {
            DllSource::Strategy => "strategy",
            DllSource::Common => "common",
            DllSource::Tactical => "tactical",
            DllSource::Gokres => "gokres",
            DllSource::Rebdlog => "rebdlog",
            DllSource::Rebexe => "rebexe",
        }
    }
}

// ---------------------------------------------------------------------------
// Named resource IDs
// ---------------------------------------------------------------------------

/// Named BMP resource IDs for frequently used DLL assets.
///
/// Names are derived from the extracted DLL inventories in
/// `agent_docs/dll-resource-catalog.md`, the full per-DLL indexes under
/// `assets/references/ref-ui-full/`, and the curated reference filenames under
/// `assets/references/ref-ui/`.
pub mod resources {
    /// Resource IDs for `COMMON.DLL` BMPs.
    ///
    /// Covers the global main-menu background and shared interface resources.
    pub mod common {
        /// Main title-screen background.
        pub const MAIN_MENU_BG: u32 = 20001;
        /// Unified in-game Game Options screen.
        pub const GAME_OPTIONS_BG: u32 = 20002;

        /// Game Options Play Music switch (FUN_00407180): off, pressed or
        /// on (state 4), and disabled (state 2).
        pub const OPTIONS_MUSIC_NORMAL: u32 = 10040;
        pub const OPTIONS_MUSIC_PRESSED: u32 = 10041;
        pub const OPTIONS_MUSIC_DISABLED: u32 = 10042;
        /// Game Options display switch (FUN_00407180): off, pressed or on
        /// (state 4), and disabled during a battle (state 2).
        pub const OPTIONS_TOGGLE_NORMAL: u32 = 10043;
        pub const OPTIONS_TOGGLE_PRESSED: u32 = 10044;
        pub const OPTIONS_TOGGLE_DISABLED: u32 = 10045;
        /// Per-slot save control: normal, pressed, and disabled.
        pub const OPTIONS_SAVE_NORMAL: u32 = 10046;
        pub const OPTIONS_SAVE_PRESSED: u32 = 10047;
        pub const OPTIONS_SAVE_DISABLED: u32 = 10048;
        /// Per-slot load control: normal, pressed, and disabled.
        pub const OPTIONS_LOAD_NORMAL: u32 = 10049;
        pub const OPTIONS_LOAD_PRESSED: u32 = 10050;
        pub const OPTIONS_LOAD_DISABLED: u32 = 10051;
        /// Music and sound slider rails plus their shared handle.
        pub const OPTIONS_VOLUME_RAIL: u32 = 10052;
        pub const OPTIONS_VOLUME_RAIL_ALT: u32 = 10053;
        pub const OPTIONS_VOLUME_HANDLE: u32 = 10054;
        /// Saved-game faction emblems.
        pub const OPTIONS_EMPIRE_MARKER: u32 = 10055;
        pub const OPTIONS_ALLIANCE_MARKER: u32 = 10056;

        /// Return to the current command center: normal, pressed, and disabled.
        pub const BTN_RETURN_COMMAND_CENTER_NORMAL: u32 = 10020;
        pub const BTN_RETURN_COMMAND_CENTER_PRESSED: u32 = 10021;
        pub const BTN_RETURN_COMMAND_CENTER_DISABLED: u32 = 10022;

        /// First animated shuttle-cockpit control frame.
        pub const MAIN_MENU_ANIMATION_FIRST: u32 = 11001;
        /// Last shuttle-cockpit control/selection frame.
        pub const MAIN_MENU_ANIMATION_LAST: u32 = 11275;

        /// Main-menu button: restart the game.
        pub const BTN_RESTART_GAME_NORMAL: u32 = 10035;
        /// Main-menu button: restart the game (pressed).
        pub const BTN_RESTART_GAME_PRESSED: u32 = 10036;
        /// Main-menu button: restart the game (disabled).
        pub const BTN_RESTART_GAME_DISABLED: u32 = 10037;
        /// Exit the game: normal and pressed.
        pub const BTN_EXIT_GAME_NORMAL: u32 = 10038;
        pub const BTN_EXIT_GAME_PRESSED: u32 = 10039;
    }

    /// Resource IDs for `STRATEGY.DLL` BMPs.
    ///
    /// Covers galaxy-map backgrounds, panel chrome, and the most common event
    /// screens surfaced by the current render layer and curated reference set.
    pub mod strategy {
        /// Alliance strategic command-center shell.
        pub const ALLIANCE_COMMAND_CENTER_SHELL: u32 = 900;
        /// Imperial strategic command-center shell.
        pub const EMPIRE_COMMAND_CENTER_SHELL: u32 = 901;
        /// Bright authored galaxy starfield used only when GID display is off.
        pub const GALAXY_STARFIELD_BRIGHT: u32 = 902;
        /// Dim authored galaxy starfield used by every active GID mode.
        pub const GALAXY_STARFIELD_DIM: u32 = 903;

        /// Alliance System Finder, pressed.
        pub const ALLIANCE_SYSTEM_FINDER_PRESSED: u32 = 10001;
        /// Alliance System Finder, normal.
        pub const ALLIANCE_SYSTEM_FINDER_NORMAL: u32 = 10002;
        /// Alliance Fleet Finder, pressed.
        pub const ALLIANCE_FLEET_FINDER_PRESSED: u32 = 10003;
        /// Alliance Fleet Finder, normal.
        pub const ALLIANCE_FLEET_FINDER_NORMAL: u32 = 10004;
        /// Alliance Personnel Finder, pressed.
        pub const ALLIANCE_PERSONNEL_FINDER_PRESSED: u32 = 10005;
        /// Alliance Personnel Finder, normal.
        pub const ALLIANCE_PERSONNEL_FINDER_NORMAL: u32 = 10006;
        /// Alliance Troop Finder, pressed.
        pub const ALLIANCE_TROOP_FINDER_PRESSED: u32 = 10007;
        /// Alliance Troop Finder, normal.
        pub const ALLIANCE_TROOP_FINDER_NORMAL: u32 = 10008;
        /// Alliance Encyclopedia, pressed.
        pub const ALLIANCE_ENCYCLOPEDIA_PRESSED: u32 = 10009;
        /// Alliance Encyclopedia, normal.
        pub const ALLIANCE_ENCYCLOPEDIA_NORMAL: u32 = 10010;
        /// Alliance Galactic Information Display, pressed.
        pub const ALLIANCE_GID_PRESSED: u32 = 10011;
        /// Alliance Galactic Information Display, normal.
        pub const ALLIANCE_GID_NORMAL: u32 = 10012;
        /// Alliance Game Options globe, normal (`FUN_00427270` passes it
        /// first; A0 shows it at rest).
        pub const ALLIANCE_GAME_OPTIONS_NORMAL: u32 = 10014;
        /// Alliance Game Options globe, pressed.
        pub const ALLIANCE_GAME_OPTIONS_PRESSED: u32 = 10013;

        /// Imperial System Finder, pressed.
        pub const EMPIRE_SYSTEM_FINDER_PRESSED: u32 = 10015;
        /// Imperial System Finder, normal.
        pub const EMPIRE_SYSTEM_FINDER_NORMAL: u32 = 10016;
        /// Imperial Fleet Finder, pressed.
        pub const EMPIRE_FLEET_FINDER_PRESSED: u32 = 10017;
        /// Imperial Fleet Finder, normal.
        pub const EMPIRE_FLEET_FINDER_NORMAL: u32 = 10018;
        /// Imperial Personnel Finder, pressed.
        pub const EMPIRE_PERSONNEL_FINDER_PRESSED: u32 = 10019;
        /// Imperial Personnel Finder, normal.
        pub const EMPIRE_PERSONNEL_FINDER_NORMAL: u32 = 10020;
        /// Imperial Troop Finder, pressed.
        pub const EMPIRE_TROOP_FINDER_PRESSED: u32 = 10021;
        /// Imperial Troop Finder, normal.
        pub const EMPIRE_TROOP_FINDER_NORMAL: u32 = 10022;
        /// Imperial Encyclopedia, pressed.
        pub const EMPIRE_ENCYCLOPEDIA_PRESSED: u32 = 10023;
        /// Imperial Encyclopedia, normal.
        pub const EMPIRE_ENCYCLOPEDIA_NORMAL: u32 = 10024;
        /// Imperial Galactic Information Display, pressed.
        pub const EMPIRE_GID_PRESSED: u32 = 10025;
        /// Imperial Galactic Information Display, normal.
        pub const EMPIRE_GID_NORMAL: u32 = 10026;
        /// Imperial Game Options globe, normal (`FUN_00427270` passes it
        /// first; A0 shows it at rest).
        pub const EMPIRE_GAME_OPTIONS_NORMAL: u32 = 10028;
        /// Imperial Game Options globe, pressed.
        pub const EMPIRE_GAME_OPTIONS_PRESSED: u32 = 10027;

        /// Code-built GID menu frame tiles, checkmarks, category icons, and arrows.
        pub const GID_FRAME_FIRST: u32 = 10100;
        pub const GID_FRAME_LAST: u32 = 10107;
        pub const GID_CHECK_ALLIANCE: u32 = 10108;
        pub const GID_CHECK_EMPIRE: u32 = 10109;
        pub const GID_ALLIANCE_CATEGORY_FIRST: u32 = 10110;
        pub const GID_ALLIANCE_CATEGORY_LAST: u32 = 10115;
        pub const GID_ALLIANCE_ARROW: u32 = 10117;
        pub const GID_EMPIRE_CATEGORY_FIRST: u32 = 10119;
        pub const GID_EMPIRE_CATEGORY_LAST: u32 = 10124;
        pub const GID_EMPIRE_ARROW: u32 = 10128;
        pub const GID_SHIPYARDS: u32 = 10131;
        pub const GID_TRAINING_FACILITIES: u32 = 10132;
        pub const GID_CONSTRUCTION_YARDS: u32 = 10133;
        pub const GID_AVAILABLE_ENERGY: u32 = 10134;
        pub const GID_AVAILABLE_RAW_MATERIAL: u32 = 10135;
        pub const GID_MINES: u32 = 10136;
        pub const GID_REFINERIES: u32 = 10137;
        pub const GID_IDLE_PERSONNEL_ALLIANCE: u32 = 10138;
        pub const GID_ACTIVE_PERSONNEL_ALLIANCE: u32 = 10140;
        pub const GID_FIGHTER_SQUADRONS_ALLIANCE: u32 = 10141;
        pub const GID_DEATH_STAR_SHIELDS: u32 = 10142;
        pub const GID_PLANETARY_SHIELDS_ALLIANCE: u32 = 10143;

        /// Alliance GID system markers, largest through smallest.
        pub const GID_ALLIANCE_LARGEST: u32 = 10146;
        pub const GID_ALLIANCE_LARGE: u32 = 10147;
        pub const GID_ALLIANCE_MEDIUM: u32 = 10148;
        pub const GID_ALLIANCE_SMALLEST: u32 = 10149;
        /// Imperial GID system markers, smallest through largest.
        pub const GID_EMPIRE_SMALLEST: u32 = 10150;
        pub const GID_EMPIRE_MEDIUM: u32 = 10151;
        pub const GID_EMPIRE_LARGE: u32 = 10152;
        pub const GID_EMPIRE_LARGEST: u32 = 10153;
        /// Neutral GID system markers, smallest through largest.
        pub const GID_NEUTRAL_SMALLEST: u32 = 10154;
        pub const GID_NEUTRAL_MEDIUM: u32 = 10155;
        pub const GID_NEUTRAL_LARGE: u32 = 10156;
        pub const GID_NEUTRAL_LARGEST: u32 = 10157;
        /// The unexplored system mark (`FUN_00426ee0` loads `0x27ae` at the
        /// view's `+0x2c4`; `FUN_0042cde0` draws it for item flag `0x80`).
        pub const GID_UNEXPLORED: u32 = 10158;
        /// The GID fleet displays' mark when both sides have fleets there
        /// (`FUN_0042b330`, `0x27b0`).
        pub const GID_BOTH_SIDES: u32 = 10160;
        /// The burst under a headquarters system's GID mark (`FUN_00426ee0`
        /// loads `0x27b6` at the view's `+0x2c8`; `FUN_0042cde0` draws it
        /// for item flag 8).
        pub const GID_HEADQUARTERS: u32 = 10166;
        /// Compact strategic-map legend control.
        pub const GID_COMPACT_LEGEND: u32 = 10168;
        pub const GID_MULTI_FACTION_FLEET: u32 = 10160;
        pub const GID_HOVER: u32 = 10167;
        pub const GID_SPECIAL_ALLIANCE: u32 = 10169;
        pub const GID_SPECIAL_EMPIRE: u32 = 10170;
        pub const GID_UPRISING_ALLIANCE: u32 = 11608;
        pub const GID_UPRISING_EMPIRE: u32 = 11609;
        pub const GID_PLANETARY_BATTERIES: u32 = 11610;
        pub const GID_FLEETS_EN_ROUTE_ALLIANCE: u32 = 11613;
        pub const GID_FLEETS_EN_ROUTE_EMPIRE: u32 = 11614;

        /// Original sector-window planet pictures 1 through 23.
        pub const SECTOR_PLANET_FIRST: u32 = 10212;
        pub const SECTOR_PLANET_LAST: u32 = 10234;
        /// Non-contiguous sector-window planet pictures 25, 26, and 24.
        pub const SECTOR_PLANET_SPECIAL_FIRST: u32 = 10237;
        pub const SECTOR_PLANET_SPECIAL_LAST: u32 = 10239;

        /// Generic strategy UI frame variant A.
        pub const UI_PANEL_FRAME_A: u32 = 10553;
        /// Generic strategy UI frame variant B.
        pub const UI_PANEL_FRAME_B: u32 = 10554;
        /// Generic strategy UI frame variant C.
        pub const UI_PANEL_FRAME_C: u32 = 10555;

        /// Event screen: informants provide information.
        pub const EVENT_INFORMANTS_PROVIDE_INFORMATION: u32 = 1000;
        /// Event screen: natural disaster.
        pub const EVENT_NATURAL_DISASTER: u32 = 1003;
        /// Event screen: smuggling losses or benefits.
        pub const EVENT_SMUGGLING_LOSSES_OR_BENEFITS: u32 = 1004;
        /// Event screen: planet allegiance evolves (Alliance).
        pub const EVENT_PLANET_ALLEGIANCE_EVOLVES_ALLIANCE: u32 = 1005;
        /// Event screen: planet near uprising (Empire).
        pub const EVENT_PLANET_NEAR_UPRISING_EMPIRE: u32 = 1009;
        /// Event screen: uprising begins on planet.
        pub const EVENT_UPRISING_BEGINS_ON_PLANET: u32 = 1010;
        /// Event screen: uprising ends on planet (Empire).
        pub const EVENT_UPRISING_ENDS_ON_PLANET_EMPIRE: u32 = 1012;
        /// Event screen: maintenance shortfall / saboteurs strike (Alliance).
        pub const EVENT_MAINTENANCE_SHORTFALL_ALLIANCE: u32 = 1013;
        /// Event screen: maintenance shortfall / saboteurs strike (Empire).
        pub const EVENT_MAINTENANCE_SHORTFALL_EMPIRE: u32 = 1014;
        /// Event screen: fleet arrives at planet (Alliance).
        pub const EVENT_FLEET_ARRIVES_AT_PLANET_ALLIANCE: u32 = 1018;
        /// Event screen: fleet arrives at planet (Empire).
        pub const EVENT_FLEET_ARRIVES_AT_PLANET_EMPIRE: u32 = 1019;
        /// Event screen: units arrive (Alliance).
        pub const EVENT_UNITS_ARRIVE_ALLIANCE: u32 = 1020;
        /// Event screen: units arrive (Empire).
        pub const EVENT_UNITS_ARRIVE_EMPIRE: u32 = 1021;
        /// Event screen: headquarters arrive (Alliance).
        pub const EVENT_HEADQUARTERS_ARRIVE_ALLIANCE: u32 = 1022;
        /// Event screen: fleet initiates blockade of planet (Alliance).
        pub const EVENT_BLOCKADE_INITIATED_ALLIANCE: u32 = 1027;
        /// Event screen: fleet initiates blockade of planet (Empire).
        pub const EVENT_BLOCKADE_INITIATED_EMPIRE: u32 = 1028;
        /// Event screen: blockade breach fails (Empire).
        pub const EVENT_BLOCKADE_BREACH_FAILS_EMPIRE: u32 = 1030;
        /// Event screen: blockade breach fails (Alliance).
        pub const EVENT_BLOCKADE_BREACH_FAILS_ALLIANCE: u32 = 1031;
        /// Event screen: unit or facility decommissioned (Alliance).
        pub const EVENT_UNIT_FACILITY_DECOMMISSION_ALLIANCE: u32 = 1032;
        /// Event screen: unit or facility decommissioned (Empire).
        pub const EVENT_UNIT_FACILITY_DECOMMISSION_EMPIRE: u32 = 1033;
        /// Event screen: character retirement (Alliance).
        pub const EVENT_CHARACTER_RETIREMENT_ALLIANCE: u32 = 1034;
        /// Event screen: character retirement (Empire).
        pub const EVENT_CHARACTER_RETIREMENT_EMPIRE: u32 = 1035;
        /// Event screen: multiplayer chat (Alliance).
        pub const EVENT_MULTIPLAYER_CHAT_ALLIANCE: u32 = 1040;
        /// Event screen: multiplayer chat (Empire).
        pub const EVENT_MULTIPLAYER_CHAT_EMPIRE: u32 = 1041;
        /// Event screen: recruitment mission report / Jedi discovered (Alliance).
        pub const EVENT_RECRUITMENT_REPORT_ALLIANCE: u32 = 1042;
        /// Event screen: recruitment mission report (Empire).
        pub const EVENT_RECRUITMENT_REPORT_EMPIRE: u32 = 1043;
        /// Event screen: diplomacy mission report.
        pub const EVENT_DIPLOMACY_REPORT: u32 = 1044;
        /// Event screen: espionage mission report.
        pub const EVENT_ESPIONAGE_REPORT: u32 = 1045;
        /// Event screen: incite uprising foiled (Alliance).
        pub const EVENT_INCITE_UPRISING_FOILED_ALLIANCE: u32 = 1046;
        /// Event screen: incite uprising foiled (Empire).
        pub const EVENT_INCITE_UPRISING_FOILED_EMPIRE: u32 = 1047;
        /// Event screen: Rebel character captured.
        pub const EVENT_REBEL_CHARACTER_CAPTURED: u32 = 1048;
        /// Event screen: Empire character captured.
        pub const EVENT_EMPIRE_CHARACTER_CAPTURED: u32 = 1049;
        /// Event screen: character injured.
        pub const EVENT_CHARACTER_INJURED: u32 = 1050;
        /// Event screen: character recovered.
        pub const EVENT_CHARACTER_RECOVERED: u32 = 1051;
        /// Event screen: bounty hunters defeated.
        pub const EVENT_BOUNTY_HUNTERS_DEFEATED: u32 = 1052;
        /// Event screen: Jabba captures Solo.
        pub const EVENT_JABBA_CAPTURES_SOLO: u32 = 1053;
        /// Event screen: bounty hunters locate Solo.
        pub const EVENT_BOUNTY_HUNTERS_LOCATE_SOLO: u32 = 1054;
        /// Event screen: Vader vs Leia.
        pub const EVENT_VADER_VS_LEIA: u32 = 1055;
        /// Event screen: Emperor vs Leia.
        pub const EVENT_EMPEROR_VS_LEIA: u32 = 1056;
        /// Event screen: Luke travels to Dagobah.
        pub const EVENT_LUKE_TRAVELS_DAGOBAH: u32 = 1057;
        /// Event screen: Luke discovers his heritage.
        pub const EVENT_LUKE_DISCOVERS_HERITAGE: u32 = 1058;
        /// Event screen: Vader vs student Luke.
        pub const EVENT_VADER_VS_STUDENT_LUKE: u32 = 1059;
        /// Event screen: Vader vs Jedi Knight Luke.
        pub const EVENT_VADER_VS_KNIGHT_LUKE: u32 = 1060;
        /// Event screen: Emperor vs student Luke.
        pub const EVENT_EMPEROR_VS_STUDENT_LUKE: u32 = 1061;
        /// Event screen: Emperor vs Jedi Knight Luke.
        pub const EVENT_EMPEROR_VS_KNIGHT_LUKE: u32 = 1062;
        /// Event screen: Emperor and Vader vs Jedi Knight Luke.
        pub const EVENT_EMPEROR_AND_VADER_VS_KNIGHT_LUKE: u32 = 1064;
        /// Event screen: Jabba vs Luke.
        pub const EVENT_JABBA_VS_LUKE: u32 = 1065;
        /// Event screen: Emperor arrives on Coruscant.
        pub const EVENT_EMPEROR_ARRIVES_CORUSCANT: u32 = 1068;
        /// Event screen: character killed (Alliance).
        pub const EVENT_CHARACTER_KILLED_ALLIANCE: u32 = 1070;
        /// Event screen: enemy mission foiled (Alliance).
        pub const EVENT_ENEMY_MISSION_FOILED_ALLIANCE: u32 = 1073;
        /// Event screen: enemy mission foiled (Empire).
        pub const EVENT_ENEMY_MISSION_FOILED_EMPIRE: u32 = 1074;
        /// Event screen: character killed (Empire).
        pub const EVENT_CHARACTER_KILLED_EMPIRE: u32 = 1075;

        /// Event screen: battle at planet, Alliance fleet defeated.
        pub const EVENT_BATTLE_ALLIANCE_DEFEATED: u32 = 10757;
        /// Event screen: battle at planet, Empire fleet defeated.
        pub const EVENT_BATTLE_EMPIRE_DEFEATED: u32 = 10758;
        /// Event screen: battle at planet, Alliance fleet victorious.
        pub const EVENT_BATTLE_ALLIANCE_VICTORY: u32 = 10759;
        /// Event screen: battle at planet, Empire fleet victorious.
        pub const EVENT_BATTLE_EMPIRE_VICTORY: u32 = 10760;

        /// Alliance Battle Alert / Battle Results window frame.
        pub const BATTLE_WINDOW_ALLIANCE: u32 = 10335;
        /// Imperial Battle Alert / Battle Results window frame.
        pub const BATTLE_WINDOW_EMPIRE: u32 = 10336;
        /// Alliance right-hand rail for the battle window.
        pub const BATTLE_RAIL_ALLIANCE: u32 = 10820;
        /// Imperial right-hand rail for the battle window.
        pub const BATTLE_RAIL_EMPIRE: u32 = 10821;
        /// Alliance and Imperial Battle Alert frames. These are distinct from
        /// the post-battle result frames above and use a blue keyed aperture.
        pub const BATTLE_ALERT_WINDOW_ALLIANCE: u32 = 10710;
        pub const BATTLE_ALERT_WINDOW_EMPIRE: u32 = 10711;
        /// Faction-authored Battle Alert summary scenes.
        pub const BATTLE_ALERT_SCENE_ALLIANCE: u32 = 10712;
        pub const BATTLE_ALERT_SCENE_EMPIRE: u32 = 10713;
        /// Paler Battle Alert scenes under the list tabs (`FUN_0044f860`
        /// surface `0x33`).
        pub const BATTLE_ALERT_SCENE_ALLIANCE_DISABLED: u32 = 10714;
        pub const BATTLE_ALERT_SCENE_EMPIRE_DISABLED: u32 = 10715;
        /// Simulate Battle controls: normal, pressed, and disabled.
        /// `FUN_0044f860` gives side 1 (the Alliance) `0x29e2..0x29e4`,
        /// otherwise `0x29dc..0x29de`; A0 TAC-01-C010 and battle-clean/
        /// (Alliance) show 10722, battle-alert-empire/ (Empire) 10716.
        pub const BATTLE_ALERT_SIMULATE_ALLIANCE_NORMAL: u32 = 10722;
        pub const BATTLE_ALERT_SIMULATE_ALLIANCE_PRESSED: u32 = 10723;
        pub const BATTLE_ALERT_SIMULATE_ALLIANCE_DISABLED: u32 = 10724;
        pub const BATTLE_ALERT_SIMULATE_EMPIRE_NORMAL: u32 = 10716;
        pub const BATTLE_ALERT_SIMULATE_EMPIRE_PRESSED: u32 = 10717;
        pub const BATTLE_ALERT_SIMULATE_EMPIRE_DISABLED: u32 = 10718;
        /// Take Command controls: normal, pressed, and disabled
        /// (`FUN_0044f860`: side 1 `0x29e5..0x29e7`, otherwise
        /// `0x29df..0x29e1`).
        pub const BATTLE_ALERT_COMMAND_ALLIANCE_NORMAL: u32 = 10725;
        pub const BATTLE_ALERT_COMMAND_ALLIANCE_PRESSED: u32 = 10726;
        pub const BATTLE_ALERT_COMMAND_ALLIANCE_DISABLED: u32 = 10727;
        pub const BATTLE_ALERT_COMMAND_EMPIRE_NORMAL: u32 = 10719;
        pub const BATTLE_ALERT_COMMAND_EMPIRE_PRESSED: u32 = 10720;
        pub const BATTLE_ALERT_COMMAND_EMPIRE_DISABLED: u32 = 10721;
        /// Retreat controls: normal, pressed, and disabled
        /// (`FUN_0044f860`: side 1 `0x2ade..0x2ae0`, otherwise
        /// `0x2adb..0x2add`).
        pub const BATTLE_ALERT_RETREAT_ALLIANCE_NORMAL: u32 = 10974;
        pub const BATTLE_ALERT_RETREAT_ALLIANCE_PRESSED: u32 = 10975;
        pub const BATTLE_ALERT_RETREAT_ALLIANCE_DISABLED: u32 = 10976;
        pub const BATTLE_ALERT_RETREAT_EMPIRE_NORMAL: u32 = 10971;
        pub const BATTLE_ALERT_RETREAT_EMPIRE_PRESSED: u32 = 10972;
        pub const BATTLE_ALERT_RETREAT_EMPIRE_DISABLED: u32 = 10973;
        /// Two-column force-detail mask used by the battle window.
        pub const BATTLE_FORCE_DETAIL_TWO_COLUMN: u32 = 10761;
        /// Three-column operational/damaged/destroyed force-detail mask.
        pub const BATTLE_FORCE_DETAIL_THREE_COLUMN: u32 = 10762;
        /// Go Directly To starfield used by the battle window.
        pub const BATTLE_DESTINATION_BACKGROUND: u32 = 10763;
        /// Go Directly To system tile.
        pub const BATTLE_DESTINATION_SYSTEM: u32 = 10764;
        /// Go Directly To Alliance fleet tile.
        pub const BATTLE_DESTINATION_ALLIANCE_FLEET: u32 = 10765;
        /// Go Directly To Imperial fleet tile.
        pub const BATTLE_DESTINATION_EMPIRE_FLEET: u32 = 10766;
        /// Alliance selection frame for a Go Directly To tile.
        pub const BATTLE_DESTINATION_ALLIANCE_SELECTED: u32 = 10767;
        /// Imperial selection frame for a Go Directly To tile.
        pub const BATTLE_DESTINATION_EMPIRE_SELECTED: u32 = 10768;

        /// Alliance battle-window close button, normal and pressed.
        pub const BATTLE_CLOSE_ALLIANCE_NORMAL: u32 = 10370;
        pub const BATTLE_CLOSE_ALLIANCE_PRESSED: u32 = 10371;
        /// Imperial battle-window close button, normal and pressed.
        pub const BATTLE_CLOSE_EMPIRE_NORMAL: u32 = 10376;
        pub const BATTLE_CLOSE_EMPIRE_PRESSED: u32 = 10377;

        /// Alliance battle-window summary tab, normal and pressed.
        pub const BATTLE_SUMMARY_ALLIANCE_NORMAL: u32 = 10728;
        pub const BATTLE_SUMMARY_ALLIANCE_PRESSED: u32 = 10729;
        /// Alliance battle-window Alliance-forces tab, normal and pressed.
        pub const BATTLE_ALLIANCE_FORCES_ALLIANCE_NORMAL: u32 = 10730;
        pub const BATTLE_ALLIANCE_FORCES_ALLIANCE_PRESSED: u32 = 10731;
        /// Alliance battle-window Imperial-forces tab, normal and pressed.
        pub const BATTLE_EMPIRE_FORCES_ALLIANCE_NORMAL: u32 = 10732;
        pub const BATTLE_EMPIRE_FORCES_ALLIANCE_PRESSED: u32 = 10733;
        /// Alliance Battle Alert system-summary tab, normal and pressed.
        pub const BATTLE_SYSTEM_ALLIANCE_NORMAL: u32 = 10734;
        pub const BATTLE_SYSTEM_ALLIANCE_PRESSED: u32 = 10735;
        /// Alliance battle-window destination tab, normal and pressed.
        pub const BATTLE_DESTINATION_ALLIANCE_NORMAL: u32 = 10791;
        pub const BATTLE_DESTINATION_ALLIANCE_PRESSED: u32 = 10792;

        /// Imperial battle-window summary tab, normal and pressed.
        pub const BATTLE_SUMMARY_EMPIRE_NORMAL: u32 = 10738;
        pub const BATTLE_SUMMARY_EMPIRE_PRESSED: u32 = 10739;
        /// Imperial battle-window Alliance-forces tab, normal and pressed.
        pub const BATTLE_ALLIANCE_FORCES_EMPIRE_NORMAL: u32 = 10740;
        pub const BATTLE_ALLIANCE_FORCES_EMPIRE_PRESSED: u32 = 10741;
        /// Imperial battle-window Imperial-forces tab, normal and pressed.
        pub const BATTLE_EMPIRE_FORCES_EMPIRE_NORMAL: u32 = 10742;
        pub const BATTLE_EMPIRE_FORCES_EMPIRE_PRESSED: u32 = 10743;
        /// Imperial Battle Alert system-summary tab, normal and pressed.
        pub const BATTLE_SYSTEM_EMPIRE_NORMAL: u32 = 10744;
        pub const BATTLE_SYSTEM_EMPIRE_PRESSED: u32 = 10745;
        /// Imperial battle-window destination tab, normal and pressed.
        pub const BATTLE_DESTINATION_EMPIRE_NORMAL: u32 = 10520;
        pub const BATTLE_DESTINATION_EMPIRE_PRESSED: u32 = 10521;

        /// Mutual-destruction / no-winner battle result scene.
        pub const EVENT_BATTLE_MUTUAL_DESTRUCTION: u32 = 11619;

        /// Event screen: assault on planet (Alliance).
        pub const EVENT_ASSAULT_ON_PLANET_ALLIANCE: u32 = 11160;
        /// Event screen: assault on planet (Empire).
        pub const EVENT_ASSAULT_ON_PLANET_EMPIRE: u32 = 11161;
        /// Event screen: orbital bombardment of planet, variant A.
        pub const EVENT_ORBITAL_BOMBARDMENT_A: u32 = 11162;
        /// Event screen: orbital bombardment of planet, variant B.
        pub const EVENT_ORBITAL_BOMBARDMENT_B: u32 = 11163;
    }

    /// Resource IDs for `TACTICAL.DLL` BMPs.
    ///
    /// Covers tactical HUD panels, command buttons, Death Star controls, and
    /// weapon recharge gauges.
    pub mod tactical {
        /// Full tactical background.
        pub const BACKGROUND: u32 = 1000;

        /// Task forces HUD panel (Alliance).
        pub const TASK_FORCES_ALLIANCE: u32 = 1001;
        /// Task forces HUD panel (Empire).
        pub const TASK_FORCES_EMPIRE: u32 = 1004;

        /// Task-force button, normal state.
        pub const BTN_TASK_FORCE_NORMAL: u32 = 1005;
        /// Task-force button, pressed state.
        pub const BTN_TASK_FORCE_PRESSED: u32 = 1006;
        /// Task-force button, unassigned state.
        pub const BTN_TASK_FORCE_UNASSIGNED: u32 = 1007;

        /// Fighter squadrons HUD panel (Alliance).
        pub const FIGHTER_SQUADRONS_ALLIANCE: u32 = 1008;
        /// Fighter squadrons HUD panel (Empire).
        pub const FIGHTER_SQUADRONS_EMPIRE: u32 = 1010;

        /// Squadron button: red, normal state.
        pub const BTN_RED_SQUADRON_NORMAL: u32 = 1012;
        /// Squadron button: blue, normal state.
        pub const BTN_BLUE_SQUADRON_NORMAL: u32 = 1013;
        /// Squadron button: green, normal state.
        pub const BTN_GREEN_SQUADRON_NORMAL: u32 = 1014;
        /// Squadron button: gold, normal state.
        pub const BTN_GOLD_SQUADRON_NORMAL: u32 = 1015;
        /// Squadron button: red, pressed state.
        pub const BTN_RED_SQUADRON_PRESSED: u32 = 1016;
        /// Squadron button: blue, pressed state.
        pub const BTN_BLUE_SQUADRON_PRESSED: u32 = 1017;
        /// Squadron button: green, pressed state.
        pub const BTN_GREEN_SQUADRON_PRESSED: u32 = 1018;
        /// Squadron button: gold, pressed state.
        pub const BTN_GOLD_SQUADRON_PRESSED: u32 = 1019;
        /// Squadron HUD marker: unassigned.
        pub const SQUADRON_UNASSIGNED: u32 = 1020;

        /// Death Star laser control: ready.
        pub const DEATH_STAR_LASER_READY: u32 = 1021;
        /// Death Star laser control: fired.
        pub const DEATH_STAR_LASER_FIRED: u32 = 1022;
        /// Death Star laser control: loading.
        pub const DEATH_STAR_LASER_LOADING: u32 = 1023;
        /// Death Star laser control: gauge.
        pub const DEATH_STAR_LASER_GAUGE: u32 = 1024;

        /// Highlight Alliance ships (red Alliance glyph).
        pub const HIGHLIGHT_ALLIANCE_SHIPS: u32 = 1035;
        /// Dim Alliance ships (gray Alliance glyph).
        pub const DIM_ALLIANCE_SHIPS: u32 = 1034;
        /// Highlight Empire ships (green Imperial glyph).
        pub const HIGHLIGHT_EMPIRE_SHIPS: u32 = 1037;
        /// Dim Empire ships (gray Imperial glyph).
        pub const DIM_EMPIRE_SHIPS: u32 = 1036;

        /// Battle Options HUD control, normal state.
        pub const BTN_BATTLE_OPTIONS_NORMAL: u32 = 1038;
        /// Battle Options HUD control, pressed state.
        pub const BTN_BATTLE_OPTIONS_PRESSED: u32 = 1039;

        /// Navigation-point set 1 through 4, normal states.
        pub const BTN_NAVIGATION_SET_NORMAL: [u32; 4] = [1026, 1027, 1028, 1029];
        /// Navigation-point set 1 through 4, selected/pressed states.
        pub const BTN_NAVIGATION_SET_SELECTED: [u32; 4] = [1030, 1031, 1032, 1033];

        /// Return to the memorized camera position, normal state. A0
        /// TAC-04-C005 shows this art at the bottom left, where the
        /// button recalls the memorized view (TAC-04-C013).
        pub const BTN_CAMERA_RECALL_NORMAL: u32 = 1042;
        /// Return to the memorized camera position, pressed state.
        pub const BTN_CAMERA_RECALL_PRESSED: u32 = 1043;
        /// Memorize the current camera position, normal state. A0
        /// TAC-04-C005 shows this art at the bottom right, tooltip
        /// "Remember Camera Position".
        pub const BTN_CAMERA_MEMORIZE_NORMAL: u32 = 1040;
        /// Memorize the current camera position, pressed state.
        pub const BTN_CAMERA_MEMORIZE_PRESSED: u32 = 1041;

        /// Tactical combat is running; clicking pauses it.
        pub const BTN_PAUSE_RUNNING: u32 = 1060;
        /// Tactical combat is paused; clicking resumes it.
        pub const BTN_PAUSE_PAUSED: u32 = 1061;

        /// Camera zoom-in control, normal state.
        pub const BTN_CAMERA_ZOOM_IN_NORMAL: u32 = 1044;
        /// Camera zoom-in control, pressed state.
        pub const BTN_CAMERA_ZOOM_IN_PRESSED: u32 = 1045;
        /// Camera zoom-out control, normal state.
        pub const BTN_CAMERA_ZOOM_OUT_NORMAL: u32 = 1046;
        /// Camera zoom-out control, pressed state.
        pub const BTN_CAMERA_ZOOM_OUT_PRESSED: u32 = 1047;
        /// Camera orbit-left control, normal state.
        pub const BTN_CAMERA_LEFT_NORMAL: u32 = 1048;
        /// Camera orbit-left control, pressed state.
        pub const BTN_CAMERA_LEFT_PRESSED: u32 = 1049;
        /// Camera orbit-right control, normal state.
        pub const BTN_CAMERA_RIGHT_NORMAL: u32 = 1050;
        /// Camera orbit-right control, pressed state.
        pub const BTN_CAMERA_RIGHT_PRESSED: u32 = 1051;
        /// Camera pitch-up control, normal state.
        pub const BTN_CAMERA_UP_NORMAL: u32 = 1052;
        /// Camera pitch-up control, pressed state.
        pub const BTN_CAMERA_UP_PRESSED: u32 = 1053;
        /// Camera pitch-down control, normal state.
        pub const BTN_CAMERA_DOWN_NORMAL: u32 = 1055;
        /// Camera pitch-down control, pressed state.
        pub const BTN_CAMERA_DOWN_PRESSED: u32 = 1056;
        /// Camera target control, normal state.
        pub const BTN_CAMERA_TARGET_NORMAL: u32 = 1058;
        /// Camera target control, pressed state.
        pub const BTN_CAMERA_TARGET_PRESSED: u32 = 1059;

        /// Selected-capital navigator: previous ship in task force, normal state.
        pub const BTN_PREVIOUS_CAPITAL_NORMAL: u32 = 1101;
        /// Selected-capital navigator: previous ship in task force, pressed state.
        pub const BTN_PREVIOUS_CAPITAL_PRESSED: u32 = 1102;
        /// Selected-capital navigator: next ship in task force, normal state.
        pub const BTN_NEXT_CAPITAL_NORMAL: u32 = 1103;
        /// Selected-capital navigator: next ship in task force, pressed state.
        pub const BTN_NEXT_CAPITAL_PRESSED: u32 = 1104;
        /// Tactical command button: Missions, normal state (a ship firing;
        /// A0 TAC-05-C015 shows it on the right, tooltip "Missions").
        pub const BTN_MISSIONS_NORMAL: u32 = 1105;
        /// Tactical command button: Missions, pressed state.
        pub const BTN_MISSIONS_PRESSED: u32 = 1106;
        /// Tactical command button: Maneuvers/Tactics, normal state (ships
        /// circling; A0 TAC-05-C012 shows it on the left).
        pub const BTN_MANEUVERS_TACTICS_NORMAL: u32 = 1107;
        /// Tactical command button: Maneuvers/Tactics, pressed state.
        pub const BTN_MANEUVERS_TACTICS_PRESSED: u32 = 1108;

        /// Tactical assignment: confirm, normal state.
        pub const BTN_ASSIGN_CONFIRM_NORMAL: u32 = 1113;
        /// Tactical assignment: confirm, pressed state.
        pub const BTN_ASSIGN_CONFIRM_PRESSED: u32 = 1114;
        /// Tactical assignment: cancel, normal state.
        pub const BTN_ASSIGN_CANCEL_NORMAL: u32 = 1115;
        /// Tactical assignment: cancel, pressed state.
        pub const BTN_ASSIGN_CANCEL_PRESSED: u32 = 1116;
        /// Tactical tactic toggle: Stand Off selected.
        pub const BTN_TACTIC_STAND_OFF: u32 = 1117;
        /// Tactical tactic toggle: Surround selected.
        pub const BTN_TACTIC_SURROUND: u32 = 1118;

        /// Tactical maneuver: left hook, normal state.
        pub const BTN_LEFT_HOOK_NORMAL: u32 = 1133;
        /// Tactical maneuver: left hook, pressed state.
        pub const BTN_LEFT_HOOK_PRESSED: u32 = 1134;
        /// Tactical maneuver: right hook, normal state.
        pub const BTN_RIGHT_HOOK_NORMAL: u32 = 1135;
        /// Tactical maneuver: right hook, pressed state.
        pub const BTN_RIGHT_HOOK_PRESSED: u32 = 1136;
        /// Tactical maneuver: hammer, normal state.
        pub const BTN_HAMMER_NORMAL: u32 = 1137;
        /// Tactical maneuver: hammer, pressed state.
        pub const BTN_HAMMER_PRESSED: u32 = 1138;
        /// Tactical maneuver: anvil, normal state.
        pub const BTN_ANVIL_NORMAL: u32 = 1139;
        /// Tactical maneuver: anvil, pressed state.
        pub const BTN_ANVIL_PRESSED: u32 = 1140;
        /// Tactical maneuver: hold position, normal state.
        pub const BTN_HOLD_POSITION_NORMAL: u32 = 1141;
        /// Tactical maneuver: hold position, pressed state.
        pub const BTN_HOLD_POSITION_PRESSED: u32 = 1142;

        /// Tactical command button: withdraw from battle, normal state.
        pub const BTN_WITHDRAW_FROM_BATTLE_NORMAL: u32 = 1149;
        /// Tactical command button: withdraw from battle, pressed state.
        pub const BTN_WITHDRAW_FROM_BATTLE_PRESSED: u32 = 1150;
        /// Tactical command button: simulate the remainder, normal state.
        pub const BTN_SIMULATE_REMAINDER_NORMAL: u32 = 1151;
        /// Tactical command button: simulate the remainder, pressed state.
        pub const BTN_SIMULATE_REMAINDER_PRESSED: u32 = 1152;
        /// Tactical command button: observe or take command, normal state.
        pub const BTN_OBSERVE_TOGGLE_NORMAL: u32 = 1153;
        /// Tactical command button: observe or take command, pressed state.
        pub const BTN_OBSERVE_TOGGLE_PRESSED: u32 = 1154;
        /// Tactical command button: open Game Options, normal state.
        pub const BTN_GAME_OPTIONS_NORMAL: u32 = 1155;
        /// Tactical command button: open Game Options, pressed state.
        pub const BTN_GAME_OPTIONS_PRESSED: u32 = 1156;
        /// Tactical command button: close Battle Options, normal state.
        pub const BTN_BATTLE_OPTIONS_CLOSE_NORMAL: u32 = 1157;
        /// Tactical command button: close Battle Options, pressed state.
        pub const BTN_BATTLE_OPTIONS_CLOSE_PRESSED: u32 = 1158;

        /// Tactical command button: recover, Alliance normal state. Its art
        /// is an X-wing; A0 TAC-05-C021 (an Alliance battle) shows it at
        /// (568, 157), TAC-05-C010 the pressed 1171 and TAC-05-C007 and
        /// TAC-05-C015 the disabled 1172.
        pub const BTN_RECOVER_ALLIANCE_NORMAL: u32 = 1170;
        /// Tactical command button: recover, Alliance pressed state.
        pub const BTN_RECOVER_ALLIANCE_PRESSED: u32 = 1171;
        /// Tactical command button: recover, Alliance disabled state.
        pub const BTN_RECOVER_ALLIANCE_DISABLED: u32 = 1172;
        /// Tactical command button: recover, Empire normal state (a TIE).
        pub const BTN_RECOVER_EMPIRE_NORMAL: u32 = 1173;
        /// Tactical command button: recover, Empire pressed state.
        pub const BTN_RECOVER_EMPIRE_PRESSED: u32 = 1174;
        /// Tactical command button: recover, Empire disabled state.
        pub const BTN_RECOVER_EMPIRE_DISABLED: u32 = 1175;

        /// Tactical command button: attack Death Star, normal state.
        pub const BTN_ATTACK_DEATH_STAR_NORMAL: u32 = 1176;
        /// Tactical command button: attack Death Star, pressed state.
        pub const BTN_ATTACK_DEATH_STAR_PRESSED: u32 = 1177;
        /// Tactical command button: attack Death Star, disabled state.
        pub const BTN_ATTACK_DEATH_STAR_DISABLED: u32 = 1178;

        /// Tactical command button: attack capital ships, Alliance normal state.
        pub const BTN_ATTACK_CAPITAL_SHIPS_ALLIANCE_NORMAL: u32 = 1179;
        /// Tactical command button: attack capital ships, Alliance pressed state.
        pub const BTN_ATTACK_CAPITAL_SHIPS_ALLIANCE_PRESSED: u32 = 1180;
        /// Tactical command button: attack capital ships, Empire normal state.
        pub const BTN_ATTACK_CAPITAL_SHIPS_EMPIRE_NORMAL: u32 = 1182;
        /// Tactical command button: attack capital ships, Empire pressed state.
        pub const BTN_ATTACK_CAPITAL_SHIPS_EMPIRE_PRESSED: u32 = 1183;

        /// Tactical command button: attack fighters, Alliance normal state.
        pub const BTN_ATTACK_FIGHTERS_ALLIANCE_NORMAL: u32 = 1191;
        /// Tactical command button: attack fighters, Alliance pressed state.
        pub const BTN_ATTACK_FIGHTERS_ALLIANCE_PRESSED: u32 = 1192;
        /// Tactical command button: attack fighters, Empire normal state.
        pub const BTN_ATTACK_FIGHTERS_EMPIRE_NORMAL: u32 = 1194;
        /// Tactical command button: attack fighters, Empire pressed state.
        pub const BTN_ATTACK_FIGHTERS_EMPIRE_PRESSED: u32 = 1195;

        /// Weapon recharge gauge: 0%.
        pub const WEAPON_RECHARGE_0_PCT: u32 = 1206;
        /// Weapon recharge gauge: 25%.
        pub const WEAPON_RECHARGE_25_PCT: u32 = 1207;
        /// Weapon recharge gauge: 50%.
        pub const WEAPON_RECHARGE_50_PCT: u32 = 1208;
        /// Weapon recharge gauge: 75%.
        pub const WEAPON_RECHARGE_75_PCT: u32 = 1209;
        /// Weapon recharge gauge: 100%.
        pub const WEAPON_RECHARGE_100_PCT: u32 = 1210;

        /// Right-side hull integrity and shield strength panel.
        pub const RIGHT_PANEL_HULL_AND_SHIELD: u32 = 1302;
        /// Alliance emblem panel, shown while nothing is selected
        /// (A0 TAC-04-C005).
        pub const ALLIANCE_EMBLEM_PANEL: u32 = 1303;
        /// Empire emblem panel, shown while nothing is selected
        /// (A0 TAC-01-C002).
        pub const EMPIRE_EMBLEM_PANEL: u32 = 1304;
        /// Battle Options panel, the same circuit-board art for both
        /// factions (A0 TAC-06-C001; TACTICAL.DLL has no second one).
        pub const BATTLE_OPTIONS_PANEL: u32 = 1306;
        /// Tactical missions assignment panel.
        pub const MISSIONS_PANEL: u32 = 1308;
        /// Tactical maneuvers and tactics assignment panel.
        pub const MANEUVERS_PANEL: u32 = 1309;
        /// Tactical withdrawal confirmation panel.
        pub const WITHDRAW_CONFIRMATION_PANEL: u32 = 1310;

        /// Maneuver confirmation graphic: left hook.
        pub const MANEUVER_HUD_LEFT_HOOK: u32 = 2101;
        /// Maneuver confirmation graphic: right hook.
        pub const MANEUVER_HUD_RIGHT_HOOK: u32 = 2102;
        /// Maneuver confirmation graphic: hammer.
        pub const MANEUVER_HUD_HAMMER: u32 = 2103;
        /// Maneuver confirmation graphic: anvil.
        pub const MANEUVER_HUD_ANVIL: u32 = 2104;
        /// Maneuver confirmation graphic: hold position.
        pub const MANEUVER_HUD_HOLD_POSITION: u32 = 2105;

        /// Mission HUD: attack capital ships (Alliance).
        pub const MISSIONS_HUD_ATTACK_CAPITAL_SHIPS_ALLIANCE: u32 = 2151;
        /// Mission HUD: attack fighters (Alliance).
        pub const MISSIONS_HUD_ATTACK_FIGHTERS_ALLIANCE: u32 = 2152;
        /// Mission HUD: recover (Alliance).
        pub const MISSIONS_HUD_RECOVER_ALLIANCE: u32 = 2153;
        /// Mission HUD: attack Death Star (Alliance).
        pub const MISSIONS_HUD_ATTACK_DEATH_STAR_ALLIANCE: u32 = 2154;
        /// Mission HUD: attack capital ships (Empire).
        pub const MISSIONS_HUD_ATTACK_CAPITAL_SHIPS_EMPIRE: u32 = 2155;
        /// Mission HUD: attack fighters (Empire).
        pub const MISSIONS_HUD_ATTACK_FIGHTERS_EMPIRE: u32 = 2156;
        /// Mission HUD: recover (Empire).
        pub const MISSIONS_HUD_RECOVER_EMPIRE: u32 = 2157;
        /// Mission HUD: empty state.
        pub const MISSIONS_HUD_EMPTY: u32 = 2158;

        /// Start of the tactical ship sprite block.
        pub const SHIP_SPRITE_START: u32 = 2001;
        /// End of the tactical ship sprite block.
        pub const SHIP_SPRITE_END: u32 = 2130;
    }

    /// Resource IDs for `GOKRES.DLL` BMPs.
    ///
    /// Covers high-value facility icons, officer portraits, and commonly used
    /// mini-icons for ships and fighter squadrons.
    pub mod gokres {
        /// Facility status: mine.
        pub const FACILITY_MINE: u32 = 1;
        /// Facility status: refinery.
        pub const FACILITY_REFINERY: u32 = 2;
        /// Facility status: orbital shipyard.
        pub const FACILITY_ORBITAL_SHIPYARD: u32 = 256;
        /// Facility status: advanced shipyard.
        pub const FACILITY_ADVANCED_SHIPYARD: u32 = 259;
        /// Facility status: KDY-150 shipyard.
        pub const FACILITY_KDY_150: u32 = 512;
        /// Facility status: LNR Series 1.
        pub const FACILITY_LNR_SERIES_1: u32 = 513;
        /// Facility status: Gencore level 1.
        pub const FACILITY_GENCORE_LEVEL_1: u32 = 514;
        /// Facility status: LNR Series 2.
        pub const FACILITY_LNR_SERIES_2: u32 = 515;
        /// Facility status: Gencore level 2.
        pub const FACILITY_GENCORE_LEVEL_2: u32 = 516;
        /// Facility status: Death Star shield.
        pub const FACILITY_DEATH_STAR_SHIELD: u32 = 640;
        /// Facility status: Alliance Headquarters.
        pub const FACILITY_ALLIANCE_HEADQUARTERS: u32 = 832;

        /// Portrait: Admiral Ackbar.
        pub const PORTRAIT_ACKBAR: u32 = 19008;
        /// Portrait: Wedge Antilles.
        pub const PORTRAIT_WEDGE_ANTILLES: u32 = 19009;
        /// Portrait: Lando Calrissian.
        pub const PORTRAIT_LANDO_CALRISSIAN: u32 = 19010;
        /// Portrait: Chewbacca.
        pub const PORTRAIT_CHEWBACCA: u32 = 19011;
        /// Portrait: Jan Dodonna.
        pub const PORTRAIT_JAN_DODONNA: u32 = 19012;
        /// Portrait: Crix Madine.
        pub const PORTRAIT_CRIX_MADINE: u32 = 19013;
        /// Portrait: Carlist Rieekan.
        pub const PORTRAIT_CARLIST_RIEEKAN: u32 = 19014;
        /// Portrait: Afyon.
        pub const PORTRAIT_AFYON: u32 = 19015;
        /// Portrait: Drayson.
        pub const PORTRAIT_DRAYSON: u32 = 19016;
        /// Portrait: Borsk Fey'lya.
        pub const PORTRAIT_BORSK_FEYLYA: u32 = 19017;
        /// Portrait: Tura Raftican.
        pub const PORTRAIT_TURA_RAFTICAN: u32 = 19018;
        /// Portrait: Bren Derlin.
        pub const PORTRAIT_BREN_DERLIN: u32 = 19019;
        /// Portrait: Garm Bel Iblis.
        pub const PORTRAIT_GARM_BEL_IBLIS: u32 = 19020;
        /// Portrait: Talon Karrde.
        pub const PORTRAIT_TALON_KARRDE: u32 = 19021;
        /// Portrait: Narra.
        pub const PORTRAIT_NARRA: u32 = 19022;
        /// Portrait: Huoba Neva.
        pub const PORTRAIT_HUOBA_NEVA: u32 = 19023;
        /// Portrait: Page.
        pub const PORTRAIT_PAGE: u32 = 19024;
        /// Portrait: Syub Snunb.
        pub const PORTRAIT_SYUB_SNUNB: u32 = 19025;
        /// Portrait: Adar Tallon.
        pub const PORTRAIT_ADAR_TALLON: u32 = 19026;
        /// Portrait: Sarin Virgilio.
        pub const PORTRAIT_SARIN_VIRGILIO: u32 = 19027;
        /// Portrait: Vanden Willard.
        pub const PORTRAIT_VANDEN_WILLARD: u32 = 19028;
        /// Portrait: Roget Jiriss.
        pub const PORTRAIT_ROGET_JIRISS: u32 = 19029;
        /// Portrait: Kaiya Andrimetrum.
        pub const PORTRAIT_KAIYA_ANDRIMETRUM: u32 = 19030;
        /// Portrait: Mazer Rackus.
        pub const PORTRAIT_MAZER_RACKUS: u32 = 19031;
        /// Portrait: Orrimaarko.
        pub const PORTRAIT_ORRIMAARKO: u32 = 19032;
        /// Portrait: Ma'w'shiye.
        pub const PORTRAIT_MAWSHIYE: u32 = 19033;

        /// Portrait: Governor Jerjerrod.
        pub const PORTRAIT_JERJERROD: u32 = 19072;
        /// Portrait: Admiral Ozzel.
        pub const PORTRAIT_OZZEL: u32 = 19073;
        /// Portrait: Admiral Piett.
        pub const PORTRAIT_PIETT: u32 = 19074;
        /// Portrait: General Veers.
        pub const PORTRAIT_VEERS: u32 = 19075;
        /// Portrait: Brandei.
        pub const PORTRAIT_BRANDEI: u32 = 19076;
        /// Portrait: Covell.
        pub const PORTRAIT_COVELL: u32 = 19077;
        /// Portrait: Dorja.
        pub const PORTRAIT_DORJA: u32 = 19078;
        /// Portrait: Bin Essada.
        pub const PORTRAIT_BIN_ESSADA: u32 = 19079;
        /// Portrait: Niles Ferrier.
        pub const PORTRAIT_NILES_FERRIER: u32 = 19080;
        /// Portrait: Grammel.
        pub const PORTRAIT_GRAMMEL: u32 = 19081;
        /// Portrait: Griff.
        pub const PORTRAIT_GRIFF: u32 = 19082;
        /// Portrait: Klev.
        pub const PORTRAIT_KLEV: u32 = 19083;
        /// Portrait: Needa.
        pub const PORTRAIT_NEEDA: u32 = 19084;
        /// Portrait: Bane Nothos.
        pub const PORTRAIT_BANE_NOTHOS: u32 = 19085;
        /// Portrait: Orlok.
        pub const PORTRAIT_ORLOK: u32 = 19086;
        /// Portrait: Pellaeon.
        pub const PORTRAIT_PELLAEON: u32 = 19087;
        /// Portrait: Screed.
        pub const PORTRAIT_SCREED: u32 = 19088;
        /// Portrait: Thrawn.
        pub const PORTRAIT_THRAWN: u32 = 19089;
        /// Portrait: Zuggs.
        pub const PORTRAIT_ZUGGS: u32 = 19090;
        /// Portrait: Daala.
        pub const PORTRAIT_DAALA: u32 = 19091;
        /// Portrait: Pter Thanas.
        pub const PORTRAIT_PTER_THANAS: u32 = 19092;
        /// Portrait: Bevel Lemelisk.
        pub const PORTRAIT_BEVEL_LEMELISK: u32 = 19093;
        /// Portrait: Shenir Rix.
        pub const PORTRAIT_SHENIR_RIX: u32 = 19094;
        /// Portrait: Noval Garaint.
        pub const PORTRAIT_NOVAL_GARAINT: u32 = 19095;
        /// Portrait: Garindan.
        pub const PORTRAIT_GARINDAN: u32 = 19096;
        /// Portrait: Menndo.
        pub const PORTRAIT_MENNDO: u32 = 19097;
        /// Portrait: Labansat.
        pub const PORTRAIT_LABANSAT: u32 = 19098;
        /// Portrait: Villar.
        pub const PORTRAIT_VILLAR: u32 = 19099;

        /// Portrait: Mon Mothma.
        pub const PORTRAIT_MON_MOTHMA: u32 = 18496;
        /// Portrait: Leia Organa.
        pub const PORTRAIT_LEIA_ORGANA: u32 = 18497;
        /// Portrait: Luke Skywalker.
        pub const PORTRAIT_LUKE_SKYWALKER: u32 = 18498;
        /// Portrait: Han Solo.
        pub const PORTRAIT_HAN_SOLO: u32 = 18499;
        /// Portrait: Luke Skywalker as Jedi Knight.
        pub const PORTRAIT_LUKE_SKYWALKER_JEDI_KNIGHT: u32 = 18512;
        /// Portrait: Emperor Palpatine.
        pub const PORTRAIT_EMPEROR_PALPATINE: u32 = 18560;
        /// Portrait: Darth Vader.
        pub const PORTRAIT_DARTH_VADER: u32 = 18561;

        /// Fighter mini-icon: A-wing.
        pub const MINI_FIGHTER_A_WING: u32 = 17984;
        /// Fighter mini-icon: B-wing.
        pub const MINI_FIGHTER_B_WING: u32 = 17985;
        /// Fighter mini-icon: X-wing.
        pub const MINI_FIGHTER_X_WING: u32 = 17986;
        /// Fighter mini-icon: Y-wing.
        pub const MINI_FIGHTER_Y_WING: u32 = 17987;
        /// Fighter mini-icon: TIE Fighter.
        pub const MINI_FIGHTER_TIE_FIGHTER: u32 = 18048;
        /// Fighter mini-icon: TIE Interceptor.
        pub const MINI_FIGHTER_TIE_INTERCEPTOR: u32 = 18049;
        /// Fighter mini-icon: TIE Bomber.
        pub const MINI_FIGHTER_TIE_BOMBER: u32 = 18050;
        /// Fighter mini-icon: TIE Defender.
        pub const MINI_FIGHTER_TIE_DEFENDER: u32 = 18051;

        /// Ship mini-icon: MC80 Liberty type cruiser.
        pub const MINI_SHIP_MC80_LIBERTY_CRUISER: u32 = 18240;
        /// Ship mini-icon: bulk cruiser.
        pub const MINI_SHIP_BULK_CRUISER: u32 = 18241;
        /// Ship mini-icon: assault frigate.
        pub const MINI_SHIP_ASSAULT_FRIGATE: u32 = 18242;
        /// Ship mini-icon: Nebulon-B frigate.
        pub const MINI_SHIP_NEBULON_B_FRIGATE: u32 = 18243;
        /// Ship mini-icon: Alliance escort carrier.
        pub const MINI_SHIP_ALLIANCE_ESCORT_CARRIER: u32 = 18244;
        /// Ship mini-icon: Corellian corvette.
        pub const MINI_SHIP_CORELLIAN_CORVETTE: u32 = 18245;
        /// Ship mini-icon: medium transport.
        pub const MINI_SHIP_MEDIUM_TRANSPORT: u32 = 18246;
        /// Ship mini-icon: bulk transport.
        pub const MINI_SHIP_BULK_TRANSPORT: u32 = 18247;
        /// Ship mini-icon: Corellian gunship.
        pub const MINI_SHIP_CORELLIAN_GUNSHIP: u32 = 18248;
        /// Ship mini-icon: Alliance dreadnaught / MC40A light cruiser.
        pub const MINI_SHIP_ALLIANCE_DREADNAUGHT: u32 = 18249;
        /// Ship mini-icon: CC-7700 frigate.
        pub const MINI_SHIP_CC_7700_FRIGATE: u32 = 18250;
        /// Ship mini-icon: Bulwark battlecruiser / Viscount Star Defender.
        pub const MINI_SHIP_VISCOUNT_STAR_DEFENDER: u32 = 18251;
        /// Ship mini-icon: Liberator cruiser.
        pub const MINI_SHIP_LIBERATOR_CRUISER: u32 = 18252;
        /// Ship mini-icon: CC-9600 frigate / `MC30c` frigate.
        pub const MINI_SHIP_MC30C_FRIGATE: u32 = 18253;
        /// Ship mini-icon: Dauntless cruiser / MC80A Home One type.
        pub const MINI_SHIP_MC80A_HOME_ONE_CRUISER: u32 = 18254;

        /// Ship mini-icon: Strike cruiser / Vindicator heavy cruiser.
        pub const MINI_SHIP_STRIKE_CRUISER: u32 = 18304;
        /// Ship mini-icon: Lancer frigate.
        pub const MINI_SHIP_LANCER_FRIGATE: u32 = 18305;
        /// Ship mini-icon: Interdictor cruiser / Immobilizer cruiser.
        pub const MINI_SHIP_INTERDICTOR_CRUISER: u32 = 18306;
        /// Ship mini-icon: Carrack light cruiser / Arquitens light cruiser.
        pub const MINI_SHIP_CARRACK_LIGHT_CRUISER: u32 = 18307;
        /// Ship mini-icon: Victory I Star Destroyer.
        pub const MINI_SHIP_VICTORY_I_STAR_DESTROYER: u32 = 18308;
        /// Ship mini-icon: Imperial I Star Destroyer.
        pub const MINI_SHIP_IMPERIAL_I_STAR_DESTROYER: u32 = 18309;
        /// Ship mini-icon: Super Star Destroyer.
        pub const MINI_SHIP_SUPER_STAR_DESTROYER: u32 = 18310;
        /// Ship mini-icon: assault transport / Gladiator Star Destroyer.
        pub const MINI_SHIP_GLADIATOR_STAR_DESTROYER: u32 = 18311;
        /// Ship mini-icon: Death Star.
        pub const MINI_SHIP_DEATH_STAR: u32 = 18312;
        /// Ship mini-icon: galleon / Acclamator drop ship.
        pub const MINI_SHIP_ACCLAMATOR_DROP_SHIP: u32 = 18313;
        /// Ship mini-icon: Victory II Star Destroyer.
        pub const MINI_SHIP_VICTORY_II_STAR_DESTROYER: u32 = 18314;
        /// Ship mini-icon: Imperial II Star Destroyer.
        pub const MINI_SHIP_IMPERIAL_II_STAR_DESTROYER: u32 = 18315;
        /// Ship mini-icon: Star Galleon frigate.
        pub const MINI_SHIP_STAR_GALLEON_FRIGATE: u32 = 18316;
        /// Ship mini-icon: Imperial escort carrier.
        pub const MINI_SHIP_IMPERIAL_ESCORT_CARRIER: u32 = 18317;
        /// Ship mini-icon: Imperial dreadnaught.
        pub const MINI_SHIP_IMPERIAL_DREADNOUGHT: u32 = 18318;
    }

    /// Cursor group IDs in `REBEXE.EXE`.
    pub mod rebexe {
        /// The galaxy view's targeting cursor: `LoadCursorA(.., 0x3ea)` in
        /// `FUN_00422ce0`'s `WM_CREATE`, a 32 by 32 crosshair.
        pub const TARGETING_CURSOR: u32 = 1002;
        /// The targeting cursor's hotspot, from its RT_CURSOR header.
        pub const TARGETING_CURSOR_HOTSPOT: (f32, f32) = (12.0, 12.0);
    }
}

// ---------------------------------------------------------------------------
// BmpCache
// ---------------------------------------------------------------------------

/// Lazy-loading texture cache for DLL-extracted BMP assets.
pub struct BmpCache {
    /// Root directory containing staged `{dll-name}-dll/BMP/` trees.
    base_path: Option<PathBuf>,
    /// Optional HD PNG directory, consulted only by the faithful-HD profile.
    hd_path: Option<PathBuf>,
    /// Explicit render profile. Original parity is the fail-closed default.
    profile: AssetRenderProfile,
    /// Asset keys explicitly approved by the faithful-HD manifest.
    approved_hd_assets: HashMap<String, ApprovedHdAsset>,
    /// Cached textures.  `None` value means "attempted load, file not found".
    textures: HashMap<(DllSource, u32), Option<TextureHandle>>,
    /// Macroquad textures used below the egui interface layers.
    macroquad_textures: HashMap<(DllSource, u32), Option<Texture2D>>,
    /// Original bitmaps with one palette entry replaced
    /// ([`BmpCache::get_macroquad_with_entry`]).
    repaletted_textures: HashMap<(DllSource, u32, u8, [u8; 3]), Option<Texture2D>>,
    /// Native-style per-pixel hit masks decoded from the original BMPs.
    hit_masks: HashMap<(DllSource, u32), Option<BitmapHitMask>>,
    /// Original bitmaps through the sector window's shading table
    /// ([`shade_bitmap`]).
    shaded_textures: HashMap<(DllSource, u32), Option<TextureHandle>>,
    /// Original bitmaps in a screen's palette
    /// ([`BmpCache::get_in_screen_palette`]), by the palette's name.
    screen_palette_textures: HashMap<(DllSource, u32, &'static str), Option<TextureHandle>>,
    screen_palette_macroquad: HashMap<(DllSource, u32, u32), Option<Texture2D>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct BitmapHitMask {
    width: usize,
    height: usize,
    opaque: Vec<bool>,
}

impl BitmapHitMask {
    fn from_bytes(bytes: &[u8]) -> Option<Self> {
        if bytes.get(0..2)? != b"BM" {
            return None;
        }
        let u16_at = |offset: usize| {
            Some(u16::from_le_bytes(
                bytes.get(offset..offset + 2)?.try_into().ok()?,
            ))
        };
        let u32_at = |offset: usize| {
            Some(u32::from_le_bytes(
                bytes.get(offset..offset + 4)?.try_into().ok()?,
            ))
        };
        let i32_at = |offset: usize| {
            Some(i32::from_le_bytes(
                bytes.get(offset..offset + 4)?.try_into().ok()?,
            ))
        };

        let pixel_offset = u32_at(10)? as usize;
        let dib_size = u32_at(14)?;
        let signed_width = i32_at(18)?;
        let signed_height = i32_at(22)?;
        if dib_size < 40
            || signed_width <= 0
            || signed_height == 0
            || u16_at(26)? != 1
            || u16_at(28)? != 8
            || u32_at(30)? != 0
        {
            return None;
        }

        let width = usize::try_from(signed_width).ok()?;
        let height = usize::try_from(signed_height.unsigned_abs()).ok()?;
        let row_stride = width.checked_add(3)? & !3;
        let pixel_bytes = row_stride.checked_mul(height)?;
        pixel_offset
            .checked_add(pixel_bytes)
            .filter(|end| *end <= bytes.len())?;

        // The native control stores the first DIB pixel's palette index as its
        // transparent key. Positive-height BMP rows are stored bottom-up.
        let transparent_index = *bytes.get(pixel_offset)?;
        let bottom_up = signed_height > 0;
        let mut opaque = Vec::with_capacity(width.checked_mul(height)?);
        for y in 0..height {
            let stored_y = if bottom_up { height - 1 - y } else { y };
            let row_offset = pixel_offset + stored_y * row_stride;
            for x in 0..width {
                opaque.push(bytes[row_offset + x] != transparent_index);
            }
        }

        Some(Self {
            width,
            height,
            opaque,
        })
    }

    /// `FUN_005fca00` excludes every outer edge before consulting the BMP's
    /// palette-key mask. Its transparent palette index is the first stored
    /// pixel, which is the decoded image's bottom-left pixel for these BMPs.
    fn contains(&self, x: usize, y: usize) -> bool {
        x > 0 && y > 0 && x < self.width && y < self.height && self.opaque[y * self.width + x]
    }
}

impl BmpCache {
    /// Create an empty cache with no path configured.
    #[must_use]
    pub fn new() -> Self {
        Self {
            base_path: None,
            hd_path: None,
            profile: AssetRenderProfile::OriginalParity,
            approved_hd_assets: HashMap::new(),
            textures: HashMap::new(),
            macroquad_textures: HashMap::new(),
            repaletted_textures: HashMap::new(),
            hit_masks: HashMap::new(),
            shaded_textures: HashMap::new(),
            screen_palette_textures: HashMap::new(),
            screen_palette_macroquad: HashMap::new(),
        }
    }

    /// Set the root directory that contains `{dll-name}-dll/BMP/` trees.
    ///
    /// Call before any `get()` or `preload_range()` invocations.
    pub fn set_base_path(&mut self, path: impl Into<PathBuf>) {
        self.base_path = Some(path.into());
        self.textures.clear();
        self.macroquad_textures.clear();
        self.repaletted_textures.clear();
        self.hit_masks.clear();
        self.shaded_textures.clear();
        self.screen_palette_textures.clear();
    }

    /// Set an optional HD PNG directory.
    ///
    /// Expected layout: `{hd_path}/{dll-name}/{resource_id}.png`. Setting the
    /// path does not enable substitutions; call [`Self::set_render_profile`]
    /// with [`AssetRenderProfile::FaithfulHd`] explicitly.
    pub fn set_hd_path(&mut self, path: impl Into<PathBuf>) {
        let path = path.into();
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.approved_hd_assets = load_approved_hd_assets(&path);
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.approved_hd_assets.clear();
        }
        self.hd_path = Some(path);
        self.textures.clear();
    }

    /// Change the render profile and invalidate textures loaded by the prior
    /// profile.
    pub fn set_render_profile(&mut self, profile: AssetRenderProfile) {
        if self.profile != profile {
            self.profile = profile;
            self.textures.clear();
        }
    }

    /// Return the active render profile.
    #[must_use]
    pub const fn render_profile(&self) -> AssetRenderProfile {
        self.profile
    }

    fn hd_asset_approval(&self, source: DllSource, resource_id: u32) -> Option<&ApprovedHdAsset> {
        self.profile.allows_hd().then_some(())?;
        self.approved_hd_assets
            .get(&format!("{}/{}", source.dll_dir_name(), resource_id))
    }

    /// Retrieve a texture by source DLL and resource ID.
    ///
    /// On first call for a given `(source, id)` the BMP is loaded from disk
    /// and cached.  Returns `None` if the file is absent, unreadable, or this
    /// is a WASM build.
    pub fn get(
        &mut self,
        ctx: &egui::Context,
        source: DllSource,
        resource_id: u32,
    ) -> Option<&TextureHandle> {
        let key = (source, resource_id);

        if !self.textures.contains_key(&key) {
            let handle = self.load_texture(ctx, source, resource_id);
            if handle.is_none() {
                eprintln!(
                    "[bmp_cache] asset unavailable source={} resource_id={}",
                    source.dll_dir_name(),
                    resource_id
                );
            }
            self.textures.insert(key, handle);
        }

        self.textures.get(&key)?.as_ref()
    }

    /// Test a source pixel against the original bitmap's native hit mask.
    ///
    /// This intentionally ignores faithful-HD substitutions. Interaction
    /// geometry remains tied to the original resource even when reviewed HD
    /// artwork is selected for rendering.
    pub fn is_resource_hit(
        &mut self,
        source: DllSource,
        resource_id: u32,
        x: usize,
        y: usize,
    ) -> bool {
        self.ensure_hit_mask(source, resource_id);
        self.hit_masks
            .get(&(source, resource_id))
            .and_then(Option::as_ref)
            .is_some_and(|mask| mask.contains(x, y))
    }

    /// Return the original indexed bitmap dimensions used for logical paint.
    pub fn original_resource_size(
        &mut self,
        source: DllSource,
        resource_id: u32,
    ) -> Option<[usize; 2]> {
        self.ensure_hit_mask(source, resource_id);
        self.hit_masks
            .get(&(source, resource_id))
            .and_then(Option::as_ref)
            .map(|mask| [mask.width, mask.height])
    }

    /// Return the original 256-entry BMP palette as RGBA.
    ///
    /// Tactical type-303 textures reference the palette active in the
    /// original display instead of embedding RGB values. P56 uses the original
    /// TACTICAL 1000 shell palette as an explicit test palette without
    /// converting or recoloring its indexed pixels. Runtime palette activation
    /// remains an original-executable A/B gate.
    pub fn original_palette_rgba(
        &self,
        source: DllSource,
        resource_id: u32,
    ) -> Option<[[u8; 4]; 256]> {
        let bytes = self.load_original_bytes(source, resource_id)?;
        decode_bmp_palette(&bytes)
    }

    /// Retrieve an original bitmap as a nearest-neighbor Macroquad texture.
    ///
    /// This path is for authored bitmap layers painted beneath Macroquad
    /// primitives before egui paints the original interface chrome. It uses
    /// the original resource even when the optional HD profile is active.
    pub fn get_macroquad_original(
        &mut self,
        source: DllSource,
        resource_id: u32,
    ) -> Option<&Texture2D> {
        let key = (source, resource_id);
        if !self.macroquad_textures.contains_key(&key) {
            let texture = self
                .load_original_bytes(source, resource_id)
                .and_then(|bytes| decode_macroquad_texture(&bytes, source, resource_id));
            if texture.is_none() {
                eprintln!(
                    "[bmp_cache] macroquad asset unavailable source={} resource_id={}",
                    source.dll_dir_name(),
                    resource_id
                );
            }
            self.macroquad_textures.insert(key, texture);
        }

        self.macroquad_textures.get(&key)?.as_ref()
    }

    /// An original 8-bit bitmap with palette entry `index` set to `rgb`,
    /// as a nearest-neighbor Macroquad texture: the colour the active
    /// screen palette gives that index where it differs from the DIB's own
    /// table.
    pub fn get_macroquad_with_entry(
        &mut self,
        source: DllSource,
        resource_id: u32,
        index: u8,
        rgb: [u8; 3],
    ) -> Option<&Texture2D> {
        let key = (source, resource_id, index, rgb);
        if !self.repaletted_textures.contains_key(&key) {
            let texture = self
                .load_original_bytes(source, resource_id)
                .and_then(|mut bytes| {
                    set_bmp_palette_entry(&mut bytes, index, rgb)?;
                    decode_macroquad_texture(&bytes, source, resource_id)
                });
            self.repaletted_textures.insert(key, texture);
        }
        self.repaletted_textures.get(&key)?.as_ref()
    }

    /// The original bitmap as an 8-bit screen shows it: each colour becomes
    /// the nearest entry of the realized palette `palette` (GDI's
    /// `GetNearestPaletteIndex`, the lowest index on a tie). `name` names
    /// the palette for the cache.
    pub fn get_in_screen_palette(
        &mut self,
        ctx: &egui::Context,
        source: DllSource,
        resource_id: u32,
        name: &'static str,
        palette: &[[u8; 3]],
    ) -> Option<&TextureHandle> {
        let key = (source, resource_id, name);
        if !self.screen_palette_textures.contains_key(&key) {
            let handle = self
                .load_original_bytes(source, resource_id)
                .and_then(|bytes| decode_rgba_image(&bytes, source, resource_id).ok())
                .map(|rgba| {
                    let (width, height) = rgba.dimensions();
                    let mut pixels = rgba.into_raw();
                    map_to_palette(&mut pixels, palette);
                    ctx.load_texture(
                        format!("{}_{}_{}", source.texture_prefix(), resource_id, name),
                        egui::ColorImage::from_rgba_unmultiplied(
                            [width as usize, height as usize],
                            &pixels,
                        ),
                        AssetVariant::Original.texture_options(),
                    )
                });
            self.screen_palette_textures.insert(key, handle);
        }
        self.screen_palette_textures.get(&key)?.as_ref()
    }

    /// [`Self::get_in_screen_palette`] as a Macroquad texture, the palette
    /// named by the number `palette_key`.
    pub fn get_macroquad_in_screen_palette(
        &mut self,
        source: DllSource,
        resource_id: u32,
        palette_key: u32,
        palette: &[[u8; 3]],
    ) -> Option<&Texture2D> {
        let key = (source, resource_id, palette_key);
        if !self.screen_palette_macroquad.contains_key(&key) {
            let texture = self
                .load_original_bytes(source, resource_id)
                .and_then(|bytes| decode_rgba_image(&bytes, source, resource_id).ok())
                .and_then(|rgba| {
                    let width = u16::try_from(rgba.width()).ok()?;
                    let height = u16::try_from(rgba.height()).ok()?;
                    let mut pixels = rgba.into_raw();
                    map_to_palette(&mut pixels, palette);
                    let texture = Texture2D::from_rgba8(width, height, &pixels);
                    texture.set_filter(FilterMode::Nearest);
                    Some(texture)
                });
            self.screen_palette_macroquad.insert(key, texture);
        }
        self.screen_palette_macroquad.get(&key)?.as_ref()
    }

    /// The original bitmap through the sector window's shading table
    /// ([`shade_bitmap`]), as an egui texture.
    pub fn get_shaded(
        &mut self,
        ctx: &egui::Context,
        source: DllSource,
        resource_id: u32,
    ) -> Option<&TextureHandle> {
        let key = (source, resource_id);
        if !self.shaded_textures.contains_key(&key) {
            let handle = self
                .load_original_bytes(source, resource_id)
                .and_then(|bytes| shade_bitmap(&bytes, source, resource_id))
                .map(|image| {
                    ctx.load_texture(
                        format!("{}_{}_shaded", source.texture_prefix(), resource_id),
                        image,
                        AssetVariant::Original.texture_options(),
                    )
                });
            self.shaded_textures.insert(key, handle);
        }
        self.shaded_textures.get(&key)?.as_ref()
    }

    /// `color` drawn into a picture with this bitmap's palette, as the
    /// sector window's shaded copy shows it ([`shaded_palette_color`]).
    pub fn shaded_palette_color(
        &self,
        source: DllSource,
        resource_id: u32,
        color: [u8; 3],
    ) -> Option<[u8; 3]> {
        let palette = bmp_palette(&self.load_original_bytes(source, resource_id)?)?;
        Some(shaded_palette_color(&palette, color))
    }

    fn ensure_hit_mask(&mut self, source: DllSource, resource_id: u32) {
        let key = (source, resource_id);
        if !self.hit_masks.contains_key(&key) {
            let mask = self
                .load_original_bytes(source, resource_id)
                .and_then(|bytes| BitmapHitMask::from_bytes(&bytes));
            self.hit_masks.insert(key, mask);
        }
    }

    /// Bulk-load all resources in `[start, end]` (inclusive) for one DLL.
    ///
    /// Useful for pre-warming the cache before the first frame that needs
    /// those textures, avoiding hitches. Missing files are logged once and
    /// negatively cached so later frames do not repeat the same lookup.
    pub fn preload_range(&mut self, ctx: &egui::Context, source: DllSource, start: u32, end: u32) {
        for id in start..=end {
            let key = (source, id);
            if !self.textures.contains_key(&key) {
                let handle = self.load_texture(ctx, source, id);
                if handle.is_none() {
                    eprintln!(
                        "[bmp_cache] asset unavailable source={} resource_id={}",
                        source.dll_dir_name(),
                        id
                    );
                }
                self.textures.insert(key, handle);
            }
        }
    }

    // ── Internal ────────────────────────────────────────────────────────────

    #[cfg(not(target_arch = "wasm32"))]
    fn load_original_bytes(&self, source: DllSource, resource_id: u32) -> Option<Vec<u8>> {
        let base = self.base_path.as_deref()?;
        let bmp_file = rebase_path_prefix(base, "data/base", DATA_PREFIX)
            .join(source.dll_dir_name())
            .join("BMP")
            .join(format!("{resource_id}.bmp"));
        std::fs::read(bmp_file).ok()
    }

    #[cfg(target_arch = "wasm32")]
    fn load_original_bytes(&self, source: DllSource, resource_id: u32) -> Option<Vec<u8>> {
        get_bmp_bytes(source.dll_dir_name(), resource_id)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn load_texture(
        &self,
        ctx: &egui::Context,
        source: DllSource,
        resource_id: u32,
    ) -> Option<TextureHandle> {
        let base = self.base_path.as_deref()?;
        let bmp_file = rebase_path_prefix(base, "data/base", DATA_PREFIX)
            .join(source.dll_dir_name())
            .join("BMP")
            .join(format!("{resource_id}.bmp"));

        // Faithful HD is opt-in. Original parity never probes the HD tree.
        if let Some(approval) = self.hd_asset_approval(source, resource_id) {
            if let Some(hd_dir) = &self.hd_path {
                let hd_file = rebase_path_prefix(hd_dir, "data/hd", HD_PREFIX)
                    .join(source.dll_dir_name())
                    .join(format!("{resource_id}.png"));
                if let Some(bytes) = validated_hd_bytes(&bmp_file, &hd_file, approval) {
                    if let Some(handle) = load_image_bytes_as_texture(
                        ctx,
                        source,
                        resource_id,
                        &bytes,
                        AssetVariant::FaithfulHd,
                    ) {
                        return Some(handle);
                    }
                } else if hd_file.exists() {
                    eprintln!(
                        "[bmp_cache] HD source/output digest mismatch for {}/{}; falling back to original",
                        source.dll_dir_name(),
                        resource_id
                    );
                }
            }
        }

        // Original staged BMP is authoritative and is always the fallback.
        if bmp_file.exists() {
            load_image_as_texture(ctx, source, resource_id, &bmp_file, AssetVariant::Original)
        } else {
            None
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn load_texture(
        &self,
        ctx: &egui::Context,
        source: DllSource,
        resource_id: u32,
    ) -> Option<TextureHandle> {
        let dll_dir = source.dll_dir_name();

        if self.hd_asset_approval(source, resource_id).is_some() {
            if let Some(bytes) = get_hd_bytes(dll_dir, resource_id) {
                match decode_color_image(&bytes, source, resource_id) {
                    Ok(color_image) => {
                        return Some(ctx.load_texture(
                            &format!("{}_{}_hd", source.texture_prefix(), resource_id),
                            color_image,
                            AssetVariant::FaithfulHd.texture_options(),
                        ));
                    }
                    Err(error) => {
                        macroquad::logging::warn!(
                            "[bmp_cache] WASM HD decode failed for {}/{}: {}; falling back to original",
                            dll_dir,
                            resource_id,
                            error
                        );
                    }
                }
            }
        }

        let bytes = get_bmp_bytes(dll_dir, resource_id)?;
        let color_image = match decode_color_image(&bytes, source, resource_id) {
            Ok(image) => image,
            Err(error) => {
                macroquad::logging::warn!(
                    "[bmp_cache] WASM original decode failed for {}/{}: {}",
                    dll_dir,
                    resource_id,
                    error
                );
                return None;
            }
        };

        Some(ctx.load_texture(
            &format!("{}_{}", source.texture_prefix(), resource_id),
            color_image,
            AssetVariant::Original.texture_options(),
        ))
    }
}

impl Default for BmpCache {
    fn default() -> Self {
        Self::new()
    }
}

fn rebase_path_prefix(path: &Path, from_prefix: &str, to_prefix: &str) -> PathBuf {
    path.strip_prefix(from_prefix).map_or_else(
        |_| path.to_path_buf(),
        |suffix| PathBuf::from(to_prefix).join(suffix),
    )
}

/// Return whether a staged resource uses the original game's palette-blue
/// transparency matte.
fn uses_blue_screen_transparency(source: DllSource, resource_id: u32) -> bool {
    match source {
        DllSource::Strategy => matches!(
            resource_id,
            resources::strategy::ALLIANCE_COMMAND_CENTER_SHELL
                | resources::strategy::EMPIRE_COMMAND_CENTER_SHELL
                | resources::strategy::GID_ALLIANCE_LARGEST
                    ..=resources::strategy::GID_UNEXPLORED
                | 10159..=10167
                | 10169..=10170
                // The GID legends' marks, separator and side key: each
                // layout item of kind 1 or 2 is blitted keyed
                // (`FUN_00452630` -> `FUN_005fd0f0`), every one's first
                // pixel pure blue. A0 2026-11-13-gid/A3, A5, A7, A9 show
                // the shaded galaxy round them.
                | 10180..=10182
                | 10241..=10245
                | resources::strategy::SECTOR_PLANET_FIRST
                    ..=resources::strategy::SECTOR_PLANET_LAST
                | resources::strategy::SECTOR_PLANET_SPECIAL_FIRST
                    ..=resources::strategy::SECTOR_PLANET_SPECIAL_LAST
                // The sector window's headquarters and uprising marks,
                // loaded keyed (`FUN_005fbd20(.., 0x388..0x38a, 2)`,
                // `FUN_0045bbb0`).
                | 904..=906
                // The Fleet window's frames, pictures and indicators, the
                // Defenses window's tabs and row frames, the Missions
                // window's row frames and tabs (buttons blit keyed,
                // `FUN_00602d30`), the sector window's four quadrant icons
                // and the rail icons (`ghidra/notes/fleet-window.md`,
                // `ghidra/notes/sector-quadrants.md`), and the Fleet Finder's
                // tabs and buttons (`ghidra/notes/fleet-finder.md`).
                | 10400..=10406
                | 10420..=10430
                | 10450..=10456
                | 10470..=10480
                | 10500..=10506
                // The System Finder's Neutral and Unexplored tabs
                // (`FUN_00460270`); A0 `system-finder/01-f2.png` shows the
                // panel under their first pixel.
                | 10508..=10509
                | 10511..=10512
                | 10514..=10521
                | 10528..=10535
                | 10578..=10579
                | 10771..=10790
                // The Battle Alert / Summary frames, whose blue surrounds
                // their scene and rail, and the windows' buttons, tabs and
                // destination art, all keyed on their first pixel: the A0
                // captures TAC-01-C010, TAC-07-C001, C005 and C013 hold no
                // pure blue pixel inside either window.
                | 10710..=10711
                | 10335..=10336
                // The Alliance's window rail, whose one blue pixel (its
                // bottom-left corner) shows the frame under it in A0
                // 2026-11-18-edited-saves-7 d-14 (56b287e7cb22, at
                // (474, 378): (85, 83, 83)). The Empire's 10821 has none.
                | 10820
                // The Battle Summary's category buttons (`FUN_0046f360`),
                // whose blue shows nowhere in A0 TAC-07-C005. The Empire's
                // pressed Manufacturing and Capital Ships (10355, 10359)
                // have a magenta first pixel and are keyed on it instead
                // (`uses_first_pixel_key`).
                | 10345..=10354
                | 10356..=10358
                | 10360..=10364
                | 10370..=10377
                // The Message Index's rail buttons: the Empire's Display
                // Message (0x288a / 0x288b) and the posting toggle
                // (0x2a78..0x2a7b, 0x2ac7..0x2ac9), button art blitted
                // keyed (`FUN_00602d30`); A0 2026-10-29 shows no blue.
                | 10378..=10379
                // The Encyclopedia index's other category and rail buttons
                // (`FUN_00602d30`): A0 encyclopedia/index-empire-day143
                // shows their blue corners keyed, at 0x6f's (36, 118) and
                // the Empire's 0x67 rail button at (426, 89).
                | 10339..=10344
                | 10380..=10381
                | 11615..=11618
                | 10872
                | 10874..=10875
                | 10952..=10953
                // and the disabled Display and Compose Chat (0x2acf,
                // 0x2ad0, 0x2a7e, 0x2a81).
                | 10959..=10962
                | 10878
                | 10881
                // and mode 1's Display Message (0x2a76 / 0x2a77, the
                // Empire's 0x29f2 / 0x29f3 already above).
                | 10870..=10871
                // The Status window's Encyclopedia button (`FUN_00443020`),
                // whose blue corners A0's Character Status shows as the
                // background (2026-10-29). Its pressed art 11553, blue
                // inside, has no capture and stays opaque.
                | 11552
                // The menus' check mark, a record's word 10 (11902): its
                // blue square shows the menu behind it in A0 menus3/33 (a
                // band's Reserved) and agent-menu/alliance-agent-menu-day53.
                | 11902
                | 10716..=10745
                | 10766
                // The Alliance Battle Summary's Display tab, resting and
                // pressed (`FUN_0046f360`): A0 TAC-01-C006 shows the frame's
                // grey under 10791's 63 blue corner pixels.
                | 10791..=10792
                | 10971..=10976
                // The System window's facility cell frames (`FUN_004568a0`),
                // construction band frame and title strips (`FUN_00458080`,
                // `FUN_00456230`) and yard column (`FUN_00457690`): frames
                // 0560 (failed multiplayer recording) and pravus 0385 show
                // the page scene, not blue, through them.
                | 10262..=10264
                | 10290..=10296
                // The facility pages' pictures (`FUN_00458fe0`, 9001..9033,
                // 67 by 35 in a 69 by 40 cell), which carry the same blue
                // matte around the building and sit on the page scene
                // 10297. hyp: the list `FUN_00607ea0` blits them keyed, as
                // it does the frame it lays over the selected one.
                | 9001..=9033
                // The Message window's mode-2 scroll buttons (`0x96`,
                // `0x9a`), button art blitted keyed like the others,
                // their disabled art (10921, 10950; `FUN_0046a200`) too:
                // A0 2026-11-12-afternoon/10-msg shows both disabled
                // arrows over the window's black, no blue.
                | 10919..=10921
                | 10948..=10950
                | 10298
                // Story portraits, the foregrounds the Message window
                // blits keyed over a message's background (`FUN_0046a320`
                // via `FUN_005fd0f0`).
                | 6208..=6273
                | 6720..=6811
                | 11127..=11128
                // The rail icons, which FUN_00428d70 blits keyed: the System
                // window's (11530..11532, FUN_00458cf0) and the others'.
                | 11530..=11541
                | 11560..=11569
                // The marks `FUN_0042c3b0` draws into an object's bitmap
                // (personnel en route and damaged, the regiment's backdrop
                // and en route marks, a special force's), which its windows
                // blit keyed.
                | 11500..=11502
                | 11513..=11516
                | 11520
                // Its facility en route marks (11505/11506, 11509/11510) and
                // the unfinished object's marks 11570..11573 (one key pixel
                // each; A0 pending-facility/13 shows the frame through it).
                | 11505..=11506
                | 11509..=11510
                | 11570..=11573
                // The Objectives' portraits (`FUN_0044b2d0`), composed on
                // the first icon's key colour and blitted keyed by the list
                // (A0 2026-10-29); its planet 10234 is a sector planet and
                // its headquarters 904, both keyed above.
                | 11013
                | 11028
                | 11032
                | 11055
        ),
        // The unit and facility pictures (`0x001..0x584`, all 122 by 50 on
        // a blue matte), which the Status window blits keyed through
        // `FUN_0042c3b0` (`FUN_00443130`); the production managers' scenes
        // 262..264 are opaque. The craft portraits (`0x640..0x78f`) and
        // their en route marks
        // (`+0x1000`), the character portraits (`0x840..0xa9b`, which the
        // Status window blits keyed, `FUN_00443130`), the minis and their
        // marks (`0x5000..0x57ff`), which `FUN_0042c3b0` composes and its
        // callers blit keyed (`FUN_005fd0f0`), and the Empire's mission
        // minis (`0x5c00..`), which the Missions window's list blits keyed
        // (`FUN_00609960`).
        DllSource::Gokres => matches!(
            resource_id,
            1..=261
                | 265..=1_412
                | 1_600..=1_935
                | 2_112..=2_715
                // The mission kinds' 130 by 65 icons (TEXTSTRA id & 0xfff,
                // + 0x1000 for the Empire), which the mission dialog's item
                // (FUN_0046a9c0 -> FUN_005fd0f0) and the Status window blit
                // keyed: A0 menus3/53, kinds/01 and kinds/12 show the
                // background under their blue last row.
                | 3_072..=3_330
                | 7_168..=7_426
                | 5_696..=6_031
                // The regiments' own en route marks (portrait + 0x1000,
                // `0x1440..0x1484`, TROOPSD 2 and 8, `FUN_0042c3b0`): A0
                // 2026-11-11-regiment-en-route/04 shows the frame through
                // the mark's key pixel.
                | 5_184..=5_252
                // The craft portraits' and minis' damage marks (`+0x2000`,
                // `0x2640..0x278f` and `0x6640..0x678f`, `FUN_0042c3b0`).
                | 9_792..=10_127
                | 26_176..=26_511
                // The captive marks over the character minis (`+0x7000`,
                // `0x7840..0x7a9b`, `FUN_0042c3b0`).
                | 30_784..=31_387
                | 16_000..=19_999
                | 20_480..=22_527
                | 23_552..=23_807
        ),
        DllSource::Common => matches!(
            resource_id,
            10001..=10003
                | 10005
                | 10007
                | 10009
                | 10011
                | 10013..=10015
                | 10017..=10019
                | 10046..=10051
                | 10158..=10159
                | resources::common::MAIN_MENU_ANIMATION_FIRST
                    ..=resources::common::MAIN_MENU_ANIMATION_LAST
        ),
        // The small tactical control overlays carry a pure-blue matte. The
        // full shell and selected-ship panels do not: their blue display
        // fields are authored pixels and must remain visible.
        // The Empire highlight (1036/1037) and memorize (1040/1041) art
        // carry the same blue key; A0 TAC-04-C005 shows the scene through
        // it at (483, 330) and (632..636, 444..).
        DllSource::Tactical => matches!(
            resource_id,
            1026..=1033 | 1036..=1056 | 1060..=1061
        ),
        // Alert and dialog frames are opaque windows.
        DllSource::Rebdlog => false,
        // Staging writes each cursor's AND mask as the blue key.
        DllSource::Rebexe => true,
    }
}

/// Return whether a tactical selected-ship portrait uses the original lime
/// compositing matte. These 29 portraits are layered over the green display
/// in bitmap 1302; treating the matte as opaque erases the authored grid.
fn uses_lime_screen_transparency(source: DllSource, resource_id: u32) -> bool {
    source == DllSource::Tactical && (2001..=2029).contains(&resource_id)
}

/// Return whether a staged resource is blitted keyed on its first pixel,
/// palette index 0, black: the Message Index rows' category icons
/// (`FUN_00468ab0` → `FUN_005fd0f0`; STRATEGY 10906..10911, 10916,
/// 10963..10969), whose black shows nowhere in the A0 Advice list
/// (2026-10-29).
fn uses_black_key_transparency(source: DllSource, resource_id: u32) -> bool {
    source == DllSource::Strategy
        && matches!(resource_id, 10_906..=10_911 | 10_916 | 10_963..=10_969)
}

/// Return whether a staged resource is a `CoolStrobeButton`'s bitmap that
/// the button blits keyed on its first pixel (`FUN_00602d30` →
/// `FUN_005fd0f0`; the key is the first byte of the DIB's bits,
/// `FUN_005fd170`): Build Selection's list, step and bottom buttons
/// (`FUN_00438620`; 10592..10597 also serve the mission dialog), whose
/// corners show the window behind them in A0 (2026-10-30); and the Game
/// Menu Window's submenu arrows (10117/10118, 10128/10129), which its paint
/// blits keyed the same way (`FUN_004aab50` → `FUN_005fd0f0`), black around
/// the arrow in A0 `status/14-char-menu.png` showing the menu's fill; and the
/// legend button 10168 (`FUN_00427270`'s 30 x 30 button), whose white
/// border A0 `gid/d-mines.png` does not show.
fn uses_first_pixel_key(source: DllSource, resource_id: u32) -> bool {
    // The Game Options buttons and switches (`FUN_00407180` makes each a
    // CoolStrobeButton, blitted keyed), the sliders' tracks and thumb
    // (`FUN_00604a50` draws both with `FUN_005fd0f0`, keyed) and the save
    // rows' crests: A0 200-options shows the window's background through
    // Restart's and Exit's white key (index 11), the tracks' magenta corner
    // and the blue corner pixel of Return and of each crest.
    if source == DllSource::Common {
        return matches!(resource_id, 10_020..=10_057);
    }
    // The battle screen's controls: the group bar's headers (FUN_0059be80,
    // FUN_0059c030 make them with FUN_00602150), its task-force and
    // squadron buttons, the Death Star laser control, the highlight
    // toggles' magenta corners and the right-hand panel's buttons and
    // subsystem icons. Each was found by exact match in the A0 TAC captures
    // with every non-key pixel equal and its first-pixel index showing what
    // lies under it: the backdrop 1000 under the group bar (grey 24 on
    // 1001, 17 on 1020; TAC-02-C012, TAC-01-C002), the panel under 1101's
    // grey 212 (TAC-01-C004), 1117's yellow and 1118's dark red
    // (TAC-05-C001, C005), the missions buttons' grey 136 or 58
    // (TAC-05-C007..C010; the Empire's 1193..1195 carry the same keys) and
    // the options buttons' blue or green corner (TAC-06-C001). The panels
    // 1301..1310 are not keyed: 1303's and 1304's first-pixel grey shows in
    // every capture.
    if source == DllSource::Tactical {
        return matches!(
            resource_id,
            1001 | 1004..=1008
                | 1010
                | 1012..=1023
                | 1034..=1035
                | 1058
                | 1101..=1108
                | 1113..=1118
                | 1133..=1142
                | 1149..=1158
                | 1170..=1195
                | 1201..=1225
                // The contents list's bar arrows, keyed on their grey 66
                // (A0 VM coruscant-676/05 shows the bar's black there),
                // and its icons (FUN_00597610), keyed on their blue first
                // pixel: the same capture shows panel 1302's grid through
                // them.
                | 1351..=1354
                | 2201..=2318
        );
    }
    // The command centre's controls (FUN_00427270 makes each a
    // CoolStrobeButton): A0 new-alliance/t18 and controls/globe-held show
    // the background through their magenta corner (10013 at (3, 395)).
    // The windows' close box 10108/10109 and the mission dialog's tabs
    // 11103..11110, CoolStrobeButtons (FUN_00602d30): A0 menus2/11 shows
    // the red title bar at the close box's bottom-left pixel (its green
    // key) and the panel's white at each tab's (its magenta key); menus3/54
    // the starfield around the move arrows 11117..11120.
    // A destroyed system's asteroid field 10240, loaded keyed
    // (`FUN_0060bd20` → `FUN_005fbd20(.., 0x2800, 2)`, as the marks
    // 0x388..0x38a are): A0 menus3/05 shows the sector window's background
    // around the asteroids, where its black first pixel is.
    source == DllSource::Strategy
        && matches!(
            resource_id,
            10_001..=10_028
                // The Message Index rail's controls, resting and lit
                // (FUN_00427270's CoolStrobeButtons): A0
                // message-rail/easy-index-closed shows the shell under each
                // Alliance control's first-pixel colour, 0 other pixels.
                | 10_030..=10_038
                | 10_040..=10_048
                | 10_050..=10_058
                | 10_060..=10_068
                // The Manufacturing window's band drag images (FUN_00456230
                // loads 0x2841..0x2846; FUN_0060dbb0 drags them): A0
                // 2026-11-21-build-dest-16/28, 30, 32 show the windows
                // under the image's blue first pixel.
                | 10_305..=10_310
                | 10_117..=10_118
                | 10_128..=10_129
                | 10_108..=10_109
                // The sector window's switch-side button beside its close
                // box (FUN_00602d30): A0 message-rail/display-sesswenna
                // shows the frame under its green first pixel at (264, 50).
                | 10_210..=10_211
                // The Display pages' system and Alliance fleet buttons
                // (0x2a0c, 0x2a0d, FUN_00602150 strobe buttons), whose first
                // stored pixel is black: A0 assault-clean/04-display and
                // battle-clean/02 show the page's stars and flare there.
                | 10_764..=10_765
                // The Empire's Assault Summary / Battle Results rail 0x2a45,
                // which FUN_0044c630 blits onto the frame with FUN_005fd0f0
                // (keyed) at x 0x19f: A0 2026-11-17-edited-saves-5/i-02
                // shows the frame 10336 under its 965 pixels of the first
                // pixel's grey (117, 114, 114); at x 0x19c the frame holds
                // that grey under each of them.
                | 10_821
                // The Empire's pressed Manufacturing and Capital Ships
                // category buttons 0x2873 and 0x2877, whose first DIB pixel
                // is index 253 (magenta) where the other category buttons'
                // is blue 252; the button keys that one index
                // (`FUN_005fd170`): A0 2026-11-17-edited-saves-5/i-04 (the
                // Empire's Assault Summary on Capital Ships) shows the
                // page's white under 0x2877's one magenta pixel at the
                // bar's (0, 40) and every other pixel 0x2877's. 0x2873 is
                // keyed by the same rule, not seen pressed in A0.
                | 10_355
                | 10_359
                // The Encyclopedia topic's previous and next arrows, resting
                // and pressed (FUN_0045ddc0 makes 0x83 from 0x2891/0x2892
                // and 0x84 from 0x288e/0x288f with FUN_00602150): A0
                // research-complete/02 shows the title bar's grey under
                // their blue box. Their unavailable art (10384, 10387) is
                // not seen lit in A0 and stays unkeyed.
                | 10_382..=10_383
                | 10_385..=10_386
                | 10_168
                | 10_240
                | 10_592..=10_597
                | 10_606..=10_607
                | 10_610..=10_613
                | 11_103..=11_110
                | 11_117..=11_120
                // The list scroll bars' arrows (RCDATA 0x299a, 10653,
                // 0x29fc, 10699, 10700), strobe buttons too (FUN_00602150
                // from the bar's FUN_0060b179/FUN_0060b24e): A0 kinds/31
                // shows the track under their blue bottom-left pixel.
                | 10_658
                | 10_660
                | 10_662
                | 10_664
                | 10_685..=10_688
                | 10_692..=10_695
                | 10_702..=10_705
                | 10_750..=10_753
                // The move confirmation's checkmark and X (FUN_0044f180's
                // controls 0x14, 0x15): A0 fleet3/11 shows the panel behind
                // their blue corners.
                | 10_926..=10_930
                // Build Selection's disabled Confirm (FUN_00438620): A0
                // manufacturing/11 shows the window under its magenta corner.
                | 11_620
                // The Alliance posting toggle's silent art 10951 and its
                // alerted pressed art 10873, whose first DIB pixel is
                // (35, 36, 35), not blue (keyed-blit.md): A0
                // personnel-states/30 shows the rail through 10951's border.
                | 10_873
                | 10_951
                // The Defenses window's tabs (FUN_004a8790's strip of
                // CoolStrobeButtons, FUN_00602d30): each keys its magenta
                // first pixel (10562 its white) and keeps its pure blue. A0
                // garrison-clean/test-day483-yavin-regiments shows the
                // selected 10564's blue right columns (98..99, 21..52) and
                // 10577's white under every tab's (x, 52).
                | 10_550..=10_576
        )
}

/// The colour of an uncompressed 8-bit DIB's first pixel (its bottom row's
/// first, for a bottom-up bitmap): `FUN_005fd170` keeps its palette index
/// as the bitmap's key.
fn first_pixel_colour(bytes: &[u8]) -> Option<[u8; 3]> {
    let compression = u32::from_le_bytes(bytes.get(30..34)?.try_into().ok()?);
    if compression != 0 {
        return None;
    }
    if bytes.get(0..2)? != b"BM" || u16::from_le_bytes(bytes.get(28..30)?.try_into().ok()?) != 8 {
        return None;
    }
    // Read the entry itself: COMMON's buttons carry 255-colour tables.
    let dib_size = u32::from_le_bytes(bytes.get(14..18)?.try_into().ok()?) as usize;
    let offset = u32::from_le_bytes(bytes.get(10..14)?.try_into().ok()?) as usize;
    let entry = 14 + dib_size + usize::from(*bytes.get(offset)?) * 4;
    let [b, g, r] = bytes.get(entry..entry + 3)?.try_into().ok()?;
    Some([r, g, b])
}

fn decode_macroquad_texture(
    bytes: &[u8],
    source: DllSource,
    resource_id: u32,
) -> Option<Texture2D> {
    let rgba = decode_rgba_image(bytes, source, resource_id).ok()?;
    let width = u16::try_from(rgba.width()).ok()?;
    let height = u16::try_from(rgba.height()).ok()?;
    let texture = Texture2D::from_rgba8(width, height, rgba.as_raw());
    texture.set_filter(FilterMode::Nearest);
    Some(texture)
}

/// Overwrite palette entry `index` of an 8-bit BMP with `rgb`.
fn set_bmp_palette_entry(bytes: &mut [u8], index: u8, rgb: [u8; 3]) -> Option<()> {
    if bytes.get(0..2)? != b"BM" {
        return None;
    }
    let dib_size = u32::from_le_bytes(bytes.get(14..18)?.try_into().ok()?) as usize;
    let bits_per_pixel = u16::from_le_bytes(bytes.get(28..30)?.try_into().ok()?);
    // The tracks 10052 and 10053 carry 255 colours (biClrUsed).
    let colors_used = u32::from_le_bytes(bytes.get(46..50)?.try_into().ok()?) as usize;
    let colors = if colors_used == 0 { 256 } else { colors_used };
    if dib_size < 40 || bits_per_pixel != 8 || usize::from(index) >= colors {
        return None;
    }
    let entry = 14 + dib_size + usize::from(index) * 4;
    bytes
        .get_mut(entry..entry + 3)?
        .copy_from_slice(&[rgb[2], rgb[1], rgb[0]]);
    Some(())
}

fn decode_bmp_palette(bytes: &[u8]) -> Option<[[u8; 4]; 256]> {
    if bytes.get(0..2)? != b"BM" {
        return None;
    }
    let dib_size = u32::from_le_bytes(bytes.get(14..18)?.try_into().ok()?) as usize;
    let bits_per_pixel = u16::from_le_bytes(bytes.get(28..30)?.try_into().ok()?);
    let colors_used = u32::from_le_bytes(bytes.get(46..50)?.try_into().ok()?) as usize;
    if dib_size < 40 || bits_per_pixel != 8 || !matches!(colors_used, 0 | 256) {
        return None;
    }
    let palette_start = 14_usize.checked_add(dib_size)?;
    let palette_bytes = bytes.get(palette_start..palette_start.checked_add(256 * 4)?)?;
    let mut palette = [[0_u8; 4]; 256];
    for (index, entry) in palette_bytes.chunks_exact(4).enumerate() {
        palette[index] = [entry[2], entry[1], entry[0], 255];
    }
    Some(palette)
}

/// Decode a staged image and apply the original game's palette-blue
/// transparency to resources whose extracted bitmaps contain that matte.
/// The sector window's colour transform (`LAB_004ac550`, which
/// `FUN_00459e30` hands `FUN_005fddd0`): each channel `c` becomes
/// `c / 6 + 50`.
#[must_use]
pub fn sector_shade(rgb: [u8; 3]) -> [u8; 3] {
    rgb.map(|channel| channel / 6 + 50)
}

/// `FUN_005fddd0`'s table for a palette: each entry maps to the palette
/// entry nearest its [`sector_shade`] colour by squared distance. The search
/// starts from the entry itself and takes a later one only when strictly
/// nearer, stopping at an exact match.
#[must_use]
pub fn sector_shade_table(palette: &[[u8; 3]]) -> Vec<usize> {
    let distance = |a: [u8; 3], b: [u8; 3]| -> i32 {
        a.iter()
            .zip(b)
            .map(|(&x, y)| (i32::from(x) - i32::from(y)).pow(2))
            .sum()
    };
    palette
        .iter()
        .enumerate()
        .map(|(index, &color)| {
            let target = sector_shade(color);
            let mut best = index;
            let mut best_distance = distance(color, target);
            if best_distance != 0 {
                for (candidate, &entry) in palette.iter().enumerate() {
                    let d = distance(entry, target);
                    if d < best_distance {
                        best = candidate;
                        best_distance = d;
                    }
                    if d == 0 {
                        break;
                    }
                }
            }
            best
        })
        .collect()
}

/// `color` drawn into an 8-bit picture with `palette`, then shaded as the
/// sector window shades its copy of the galaxy view: GDI draws it as the
/// palette entry nearest it (the lowest index on a tie), and
/// `FUN_005fe050` maps that entry through [`sector_shade_table`].
#[must_use]
pub fn shaded_palette_color(palette: &[[u8; 3]], color: [u8; 3]) -> [u8; 3] {
    let distance = |entry: &[u8; 3]| -> i32 {
        entry
            .iter()
            .zip(color)
            .map(|(&a, b)| (i32::from(a) - i32::from(b)).pow(2))
            .sum()
    };
    let Some((index, _)) = palette
        .iter()
        .enumerate()
        .min_by_key(|&(_, entry)| distance(entry))
    else {
        return sector_shade(color);
    };
    palette[sector_shade_table(palette)[index]]
}

/// An 8-bit BMP's palette, as RGB (its `RGBQUAD`s after the info header).
fn bmp_palette(bytes: &[u8]) -> Option<Vec<[u8; 3]>> {
    let u32_at = |at: usize| -> Option<u32> {
        Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
    };
    let header = usize::try_from(u32_at(14)?).ok()?;
    let bits = u16::from_le_bytes(bytes.get(28..30)?.try_into().ok()?);
    if bits != 8 {
        return None;
    }
    let used = usize::try_from(u32_at(46)?).ok()?;
    let count = if used == 0 { 256 } else { used };
    let entries = bytes.get(14 + header..)?.chunks_exact(4).take(count);
    let palette: Vec<[u8; 3]> = entries
        .map(|entry| [entry[2], entry[1], entry[0]])
        .collect();
    (palette.len() == count).then_some(palette)
}

/// The bitmap with every pixel mapped through [`sector_shade_table`] of its
/// own palette, as `FUN_005fe050` maps the sector window's copy of the
/// galaxy view. A keyed bitmap keeps its matte transparent: the copy holds
/// only what the view drew.
/// Replace each RGBA pixel's colour with its nearest `palette` entry
/// (squared distance, the lowest index on a tie).
fn map_to_palette(pixels: &mut [u8], palette: &[[u8; 3]]) {
    let mut nearest: HashMap<[u8; 3], [u8; 3]> = HashMap::new();
    for pixel in pixels.chunks_exact_mut(4) {
        let color = [pixel[0], pixel[1], pixel[2]];
        let mapped = *nearest.entry(color).or_insert_with(|| {
            palette
                .iter()
                .copied()
                .min_by_key(|entry| {
                    entry
                        .iter()
                        .zip(color)
                        .map(|(&a, b)| (i32::from(a) - i32::from(b)).pow(2))
                        .sum::<i32>()
                })
                .unwrap_or(color)
        });
        pixel[..3].copy_from_slice(&mapped);
    }
}

fn shade_bitmap(bytes: &[u8], source: DllSource, resource_id: u32) -> Option<egui::ColorImage> {
    let palette = bmp_palette(bytes)?;
    let table = sector_shade_table(&palette);
    let mut shaded: HashMap<[u8; 3], [u8; 3]> = HashMap::new();
    for (index, &color) in palette.iter().enumerate() {
        shaded.entry(color).or_insert(palette[table[index]]);
    }
    let rgba = decode_rgba_image(bytes, source, resource_id).ok()?;
    let (width, height) = rgba.dimensions();
    let mut pixels = rgba.into_raw();
    for pixel in pixels.chunks_exact_mut(4) {
        let color = [pixel[0], pixel[1], pixel[2]];
        let [r, g, b] = shaded
            .get(&color)
            .copied()
            .unwrap_or_else(|| sector_shade(color));
        pixel[..3].copy_from_slice(&[r, g, b]);
    }
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [width as usize, height as usize],
        &pixels,
    ))
}

fn decode_color_image(
    bytes: &[u8],
    source: DllSource,
    resource_id: u32,
) -> image::ImageResult<egui::ColorImage> {
    let rgba = decode_rgba_image(bytes, source, resource_id)?;

    let (w, h) = rgba.dimensions();
    Ok(egui::ColorImage::from_rgba_unmultiplied(
        [w as usize, h as usize],
        rgba.as_raw(),
    ))
}

/// The battle screen draws its HUD in the battle's palette (TACTICAL
/// 5531..5557), not in each bitmap's own. The subsystem icons 1201..1225
/// carry a palette of their own whose entries 140 and 146 are pure red and
/// yellow; every battle palette has (230, 0, 0) and (255, 230, 60) there,
/// and A0 TAC-03-C001..C011 show the full weapons and engines icons in
/// those. The icons use no other entry where the palettes differ.
const SUBSYSTEM_ICON_BATTLE_ENTRIES: [(u8, [u8; 3]); 2] =
    [(140, [230, 0, 0]), (146, [255, 230, 60])];

fn battle_palette_entries(source: DllSource, resource_id: u32) -> &'static [(u8, [u8; 3])] {
    if source == DllSource::Tactical && (1201..=1225).contains(&resource_id) {
        &SUBSYSTEM_ICON_BATTLE_ENTRIES
    } else {
        &[]
    }
}

fn decode_rgba_image(
    bytes: &[u8],
    source: DllSource,
    resource_id: u32,
) -> image::ImageResult<image::RgbaImage> {
    let entries = battle_palette_entries(source, resource_id);
    let repaletted;
    let bytes = if entries.is_empty() {
        bytes
    } else {
        let mut copy = bytes.to_vec();
        for &(index, rgb) in entries {
            // A bitmap without the entry keeps its own colours.
            let _ = set_bmp_palette_entry(&mut copy, index, rgb);
        }
        repaletted = copy;
        &repaletted
    };
    let mut rgba = image::load_from_memory(bytes)?.to_rgba8();
    if uses_blue_screen_transparency(source, resource_id) {
        // The original keys one exact index, its first DIB pixel's
        // (`FUN_005fd170`, compared in `FUN_005fc710`): near blues such as (0, 0, 196) stay drawn, as
        // A0 status/01 shows them in the Empire cockpit 901.
        for pixel in rgba.pixels_mut() {
            if pixel.0[..3] == [0, 0, 255] {
                pixel[3] = 0;
            }
        }
    } else if uses_lime_screen_transparency(source, resource_id) {
        for pixel in rgba.pixels_mut() {
            if pixel[0] == 0 && pixel[1] == 255 && pixel[2] == 0 {
                pixel[3] = 0;
            }
        }
    } else if let Some(key) = uses_first_pixel_key(source, resource_id)
        .then(|| first_pixel_colour(bytes))
        .flatten()
    {
        // port: keyed by colour; an index sharing the key's colour keys too.
        for pixel in rgba.pixels_mut() {
            if pixel.0[..3] == key {
                pixel[3] = 0;
            }
        }
    } else if uses_black_key_transparency(source, resource_id) {
        for pixel in rgba.pixels_mut() {
            if pixel[0] == 0 && pixel[1] == 0 && pixel[2] == 0 {
                pixel[3] = 0;
            }
        }
    }
    if source == DllSource::Strategy && matches!(resource_id, 10_241 | 10_245) {
        // The GID legend composes its layout on a zeroed surface
        // (`FUN_00452630` -> `FUN_005fbea0`, keyed on index 0 by
        // `FUN_005fd170`) and blits that keyed over the shaded galaxy
        // (`FUN_00452240` -> `FUN_005fd0f0`), so its art's black (index 0)
        // shows the galaxy too: A0 2026-11-13-gid/A3 and A5 show it
        // through the Empire's and Neutral's keys 10241 and 10245. port:
        // keyed on these two, the only legend art holding black.
        for pixel in rgba.pixels_mut() {
            if pixel.0[..3] == [0, 0, 0] {
                pixel[3] = 0;
            }
        }
    }
    Ok(rgba)
}

// ---------------------------------------------------------------------------
// File loader (native only)
// ---------------------------------------------------------------------------

/// Decode an image file (BMP or PNG) and register it as an egui texture.
#[cfg(not(target_arch = "wasm32"))]
fn load_image_as_texture(
    ctx: &egui::Context,
    source: DllSource,
    resource_id: u32,
    path: &Path,
    variant: AssetVariant,
) -> Option<TextureHandle> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!(
                "[bmp_cache] read failed source={} resource_id={} path={} error={}",
                source.dll_dir_name(),
                resource_id,
                path.display(),
                error
            );
            return None;
        }
    };

    load_image_bytes_as_texture(ctx, source, resource_id, &bytes, variant)
}

#[cfg(not(target_arch = "wasm32"))]
fn load_image_bytes_as_texture(
    ctx: &egui::Context,
    source: DllSource,
    resource_id: u32,
    bytes: &[u8],
    variant: AssetVariant,
) -> Option<TextureHandle> {
    // `image` crate auto-detects format from magic bytes — handles both BMP
    // (which may be palette-indexed) and PNG.
    let color_image = match decode_color_image(bytes, source, resource_id) {
        Ok(image) => image,
        Err(error) => {
            eprintln!(
                "[bmp_cache] decode failed source={} resource_id={} bytes=verified error={}",
                source.dll_dir_name(),
                resource_id,
                error
            );
            return None;
        }
    };

    let handle = ctx.load_texture(
        format!("{}_{}", source.texture_prefix(), resource_id),
        color_image,
        variant.texture_options(),
    );

    Some(handle)
}

#[cfg(test)]
pub(crate) mod tests {
    #[test]
    fn a_palette_entry_can_be_replaced_in_an_eight_bit_bitmap() {
        let mut bmp = vec![0u8; 14 + 40 + 1024 + 4];
        bmp[..2].copy_from_slice(b"BM");
        bmp[14..18].copy_from_slice(&40u32.to_le_bytes());
        bmp[28..30].copy_from_slice(&8u16.to_le_bytes());
        let entry = 14 + 40 + 254 * 4;
        bmp[entry..entry + 3].copy_from_slice(&[255, 255, 0]);
        set_bmp_palette_entry(&mut bmp, 254, [255, 255, 255]).unwrap();
        assert_eq!(decode_bmp_palette(&bmp).unwrap()[254], [255, 255, 255, 255]);
        assert_eq!(decode_bmp_palette(&bmp).unwrap()[253], [0, 0, 0, 255]);
        bmp[46..50].copy_from_slice(&255u32.to_le_bytes());
        set_bmp_palette_entry(&mut bmp, 254, [1, 2, 3]).unwrap();
        assert_eq!(bmp[entry..entry + 3], [3, 2, 1]);
        assert!(set_bmp_palette_entry(&mut bmp, 255, [1, 2, 3]).is_none());
        bmp[46..50].copy_from_slice(&0u32.to_le_bytes());
        bmp[28..30].copy_from_slice(&24u16.to_le_bytes());
        assert!(set_bmp_palette_entry(&mut bmp, 254, [1, 2, 3]).is_none());
        bmp[28..30].copy_from_slice(&8u16.to_le_bytes());
        bmp[14..18].copy_from_slice(&12u32.to_le_bytes());
        assert!(set_bmp_palette_entry(&mut bmp, 254, [1, 2, 3]).is_none());
    }

    #[test]
    fn a_bitmap_takes_the_nearest_entry_of_the_screens_palette() {
        let palette = [[0, 0, 0], [100, 100, 100], [100, 100, 100], [255, 255, 255]];
        let mut pixels = vec![
            98, 103, 99, 255, //
            240, 250, 255, 0, //
            10, 0, 0, 255,
        ];
        map_to_palette(&mut pixels, &palette);
        assert_eq!(pixels, [100, 100, 100, 255, 255, 255, 255, 0, 0, 0, 0, 255]);
        let mut empty = vec![7, 8, 9, 255];
        map_to_palette(&mut empty, &[]);
        assert_eq!(empty, [7, 8, 9, 255]);
    }

    #[test]
    fn the_first_pixels_colour_comes_from_a_short_palette() {
        // COMMON 10035 carries 255 colours; its first pixel's index keys it
        // (FUN_005fd170).
        let offset = 14 + 40 + 255 * 4;
        let mut bmp = vec![0u8; offset + 4];
        bmp[..2].copy_from_slice(b"BM");
        bmp[10..14].copy_from_slice(&(offset as u32).to_le_bytes());
        bmp[14..18].copy_from_slice(&40u32.to_le_bytes());
        bmp[28..30].copy_from_slice(&8u16.to_le_bytes());
        bmp[46..50].copy_from_slice(&255u32.to_le_bytes());
        bmp[14 + 40 + 11 * 4..14 + 40 + 11 * 4 + 3].copy_from_slice(&[30, 20, 10]);
        bmp[offset] = 11;
        assert_eq!(first_pixel_colour(&bmp), Some([10, 20, 30]));
        bmp[28..30].copy_from_slice(&24u16.to_le_bytes());
        assert_eq!(first_pixel_colour(&bmp), None);
        bmp[28..30].copy_from_slice(&8u16.to_le_bytes());
        bmp[0] = b'X';
        assert_eq!(first_pixel_colour(&bmp), None);
    }

    use super::*;

    #[test]
    fn missing_resource_is_negatively_cached() {
        let mut cache = BmpCache::new();
        let ctx = egui::Context::default();
        let key = (DllSource::Common, 999_999);

        assert!(cache.get(&ctx, key.0, key.1).is_none());
        assert!(matches!(cache.textures.get(&key), Some(None)));
        assert!(cache.get(&ctx, key.0, key.1).is_none());
        assert_eq!(cache.textures.len(), 1);
    }

    #[test]
    fn missing_macroquad_resource_is_negatively_cached_without_a_context() {
        let mut cache = BmpCache::new();
        let key = (DllSource::Strategy, 999_998);

        assert!(cache.get_macroquad_original(key.0, key.1).is_none());
        assert!(matches!(cache.macroquad_textures.get(&key), Some(None)));
        assert!(cache.get_macroquad_original(key.0, key.1).is_none());
        assert_eq!(cache.macroquad_textures.len(), 1);
    }

    #[test]
    fn render_profile_defaults_to_original_and_parses_stable_names() {
        let cache = BmpCache::new();
        assert_eq!(cache.render_profile(), AssetRenderProfile::OriginalParity);
        assert_eq!(
            AssetRenderProfile::parse("original-parity"),
            Some(AssetRenderProfile::OriginalParity)
        );
        assert_eq!(
            AssetRenderProfile::parse("faithful-hd"),
            Some(AssetRenderProfile::FaithfulHd)
        );
        assert_eq!(AssetRenderProfile::parse("experimental-remaster"), None);
    }

    #[test]
    fn hd_manifest_accepts_only_explicit_faithful_approvals() {
        let manifest = br#"{
            "schema_version": 1,
            "profile": "faithful-hd",
            "assets": {
                "common-dll/10001": {
                    "approved": true,
                    "review": {"reviewer": "tester", "evidence": "test-proof"},
                    "gates": {"human_review": "pass"},
                    "source": {"sha256": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"},
                    "output": {"sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}
                },
                "common-dll/10002": {"approved": false}
            }
        }"#;

        let approved = approved_hd_assets_from_bytes(manifest).unwrap();
        assert_eq!(approved.len(), 1);
        assert_eq!(
            approved.get("common-dll/10001"),
            Some(&ApprovedHdAsset {
                source_sha256: "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
                    .to_string(),
                output_sha256: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
                    .to_string(),
            })
        );
        assert!(!approved.contains_key("common-dll/10002"));
    }

    #[test]
    fn hd_manifest_rejects_unknown_schema_and_profile() {
        let schema = br#"{"schema_version":2,"profile":"faithful-hd","assets":{}}"#;
        let profile = br#"{"schema_version":1,"profile":"experimental-remaster","assets":{}}"#;

        assert!(approved_hd_assets_from_bytes(schema).is_err());
        assert!(approved_hd_assets_from_bytes(profile).is_err());
    }

    #[test]
    fn hd_manifest_rejects_approval_without_review_and_digest() {
        let manifest = br#"{
            "schema_version": 1,
            "profile": "faithful-hd",
            "assets": {"common-dll/10001": {"approved": true}}
        }"#;

        assert!(approved_hd_assets_from_bytes(manifest).is_err());
    }

    #[test]
    fn the_switch_turns_original_pictures_into_hd_and_back() {
        assert_eq!(
            AssetRenderProfile::OriginalParity.toggled(),
            AssetRenderProfile::FaithfulHd
        );
        assert_eq!(
            AssetRenderProfile::FaithfulHd.toggled(),
            AssetRenderProfile::OriginalParity
        );
    }

    #[test]
    fn changing_render_profile_invalidates_cached_textures() {
        let mut cache = BmpCache::new();
        cache.textures.insert((DllSource::Common, 123), None);

        cache.set_render_profile(AssetRenderProfile::FaithfulHd);

        assert!(cache.textures.is_empty());
        assert_eq!(cache.render_profile(), AssetRenderProfile::FaithfulHd);
    }

    #[test]
    fn hd_requires_both_explicit_profile_and_manifest_approval() {
        let mut cache = BmpCache::new();
        cache.approved_hd_assets.insert(
            "common-dll/123".to_string(),
            ApprovedHdAsset {
                source_sha256: "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
                    .to_string(),
                output_sha256: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
                    .to_string(),
            },
        );

        assert!(cache.hd_asset_approval(DllSource::Common, 123).is_none());
        cache.set_render_profile(AssetRenderProfile::FaithfulHd);
        assert!(cache.hd_asset_approval(DllSource::Common, 123).is_some());
        assert!(cache.hd_asset_approval(DllSource::Common, 124).is_none());
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn changed_source_or_hd_bytes_fail_and_verified_bytes_are_returned() {
        let base = std::env::temp_dir().join(format!(
            "open-rebellion-hd-digests-{}-{}",
            std::process::id(),
            std::thread::current().name().unwrap_or("test")
        ));
        std::fs::create_dir_all(&base).unwrap();
        let source = base.join("source.bmp");
        let output = base.join("output.png");
        std::fs::write(&source, b"abc").unwrap();
        std::fs::write(&output, b"xyz").unwrap();
        let approval = ApprovedHdAsset {
            source_sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
                .to_string(),
            output_sha256: "3608bca1e44ea6c4d268eb6db02260269892c0b42b86bbf1e77a6fa16c3c9282"
                .to_string(),
        };
        assert_eq!(
            validated_hd_bytes(&source, &output, &approval),
            Some(b"xyz".to_vec())
        );
        std::fs::write(&source, b"changed").unwrap();
        assert!(validated_hd_bytes(&source, &output, &approval).is_none());
        std::fs::write(&source, b"abc").unwrap();
        std::fs::write(&output, b"changed").unwrap();
        assert!(validated_hd_bytes(&source, &output, &approval).is_none());
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn original_and_hd_variants_use_explicit_sampling() {
        assert_eq!(
            AssetVariant::Original.texture_options(),
            TextureOptions::NEAREST
        );
        assert_eq!(
            AssetVariant::FaithfulHd.texture_options(),
            TextureOptions::LINEAR
        );
    }

    #[test]
    fn indexed_bmp_palette_preserves_original_rgb_entries() {
        let mut bmp = vec![0_u8; 14 + 40 + 256 * 4];
        bmp[0..2].copy_from_slice(b"BM");
        bmp[14..18].copy_from_slice(&40_u32.to_le_bytes());
        bmp[28..30].copy_from_slice(&8_u16.to_le_bytes());
        bmp[46..50].copy_from_slice(&256_u32.to_le_bytes());
        let palette = 14 + 40;
        bmp[palette..palette + 4].copy_from_slice(&[3, 2, 1, 0]);
        bmp[palette + 4..palette + 8].copy_from_slice(&[30, 20, 10, 0]);

        let decoded = decode_bmp_palette(&bmp).unwrap();
        assert_eq!(decoded[0], [1, 2, 3, 255]);
        assert_eq!(decoded[1], [10, 20, 30, 255]);
    }

    #[test]
    fn the_encyclopedia_indexs_category_and_rail_buttons_key_out_blue() {
        // FUN_00602d30 blits button art keyed on its first DIB pixel, blue
        // in each of these; A0 encyclopedia/index-empire-day143 shows 0x6f's
        // corner (36, 118) and the Empire's 0x67 rail corner (426, 89) keyed.
        for resource_id in [10_339, 10_344, 10_380, 10_381, 11_615, 11_618] {
            assert!(
                uses_blue_screen_transparency(DllSource::Strategy, resource_id),
                "{resource_id}"
            );
        }
    }

    #[test]
    fn the_sector_windows_switch_side_button_is_keyed_on_its_first_pixel() {
        // A0 message-rail/display-sesswenna: the frame shows under the
        // button's green bottom-left pixel.
        assert!(uses_first_pixel_key(DllSource::Strategy, 10_210));
        // The band drag images (FUN_00456230, 0x2841..0x2846).
        assert!(uses_first_pixel_key(DllSource::Strategy, 10_305));
        assert!(uses_first_pixel_key(DllSource::Strategy, 10_310));
        assert!(uses_first_pixel_key(DllSource::Strategy, 10_211));
        assert!(!uses_first_pixel_key(DllSource::Strategy, 10_212));
    }

    #[test]
    fn the_message_rails_controls_are_keyed_on_their_first_pixel() {
        // A0 message-rail/easy-index-open and -closed: each Alliance rail
        // control differs from its bitmap only where its first pixel's
        // colour lies; FUN_00427270 makes the Empire's the same buttons.
        for id in [
            10_030, 10_038, 10_040, 10_048, 10_050, 10_058, 10_060, 10_068,
        ] {
            assert!(uses_first_pixel_key(DllSource::Strategy, id), "{id}");
        }
        for id in [10_029, 10_039, 10_049, 10_059, 10_069] {
            assert!(!uses_first_pixel_key(DllSource::Strategy, id), "{id}");
        }
    }

    #[test]
    fn the_move_confirmations_buttons_are_keyed_on_their_first_pixel() {
        // A0 fleet3/11: the panel shows through the checkmark's and the X's
        // blue corners (FUN_0044f180, controls 0x14 and 0x15).
        for id in 10_926..=10_930 {
            assert!(uses_first_pixel_key(DllSource::Strategy, id), "{id}");
        }
        assert!(!uses_first_pixel_key(DllSource::Strategy, 10_931));
    }

    #[test]
    fn the_alliance_posting_toggles_silent_art_is_keyed_on_its_first_pixel() {
        // A0 personnel-states/30: after the toggle, 10951's interior shows
        // exactly and its (35, 36, 35) border, its first DIB pixel, lets the
        // rail through; 10873 shares that key (keyed-blit.md).
        for id in [10_873, 10_951] {
            assert!(uses_first_pixel_key(DllSource::Strategy, id), "{id}");
        }
        assert!(!uses_first_pixel_key(DllSource::Strategy, 10_872));
    }

    #[test]
    fn build_selections_disabled_confirm_is_keyed_on_its_first_pixel() {
        // A0 manufacturing/11: the window shows through 11620's magenta
        // corner (index 174, its first pixel).
        assert!(uses_first_pixel_key(DllSource::Strategy, 11_620));
    }

    #[test]
    fn a_blue_keyed_bitmap_keeps_its_near_blue_pixels() {
        // FUN_005fd170 keys the first DIB pixel's index and FUN_005fc710
        // skips that exact index (blitted through FUN_00602d30). A0
        // status/01 draws 901's (0, 0, 196), (0, 0, 223) and (28, 28, 210)
        // pixels, and A0 encyclopedia/index-empire-day143 draws them in the
        // Empire's rail button 10378.
        let mut image = image::RgbaImage::new(4, 1);
        image.put_pixel(0, 0, image::Rgba([0, 0, 255, 255]));
        image.put_pixel(1, 0, image::Rgba([0, 0, 196, 255]));
        image.put_pixel(2, 0, image::Rgba([0, 0, 223, 255]));
        image.put_pixel(3, 0, image::Rgba([28, 28, 210, 255]));
        let mut encoded = Vec::new();
        image::DynamicImage::ImageRgba8(image)
            .write_to(
                &mut std::io::Cursor::new(&mut encoded),
                image::ImageFormat::Png,
            )
            .unwrap();
        for resource_id in [resources::strategy::EMPIRE_COMMAND_CENTER_SHELL, 10_378] {
            let decoded = decode_color_image(&encoded, DllSource::Strategy, resource_id).unwrap();
            let alphas = decoded
                .pixels
                .iter()
                .map(|pixel| pixel.a())
                .collect::<Vec<_>>();
            assert_eq!(alphas, [0, 255, 255, 255], "{resource_id}");
        }
    }

    #[test]
    fn cockpit_background_blue_screen_becomes_transparent() {
        // Source: STRATEGY.DLL command-center shell palette-blue matte.
        let mut image = image::RgbaImage::new(2, 1);
        image.put_pixel(0, 0, image::Rgba([0, 0, 255, 255]));
        image.put_pixel(1, 0, image::Rgba([80, 90, 100, 255]));

        let mut encoded = Vec::new();
        image::DynamicImage::ImageRgba8(image)
            .write_to(
                &mut std::io::Cursor::new(&mut encoded),
                image::ImageFormat::Png,
            )
            .unwrap();
        let decoded = decode_color_image(
            &encoded,
            DllSource::Strategy,
            resources::strategy::ALLIANCE_COMMAND_CENTER_SHELL,
        )
        .unwrap();

        assert_eq!(decoded.pixels[0].a(), 0);
        assert_eq!(decoded.pixels[1].a(), 255);
    }

    #[test]
    fn a_staged_cursor_mask_is_transparent_and_its_white_is_opaque() {
        // Source: REBEXE.EXE cursor 1002, whose AND mask staging keys blue.
        let mut image = image::RgbaImage::new(2, 1);
        image.put_pixel(0, 0, image::Rgba([0, 0, 255, 255]));
        image.put_pixel(1, 0, image::Rgba([255, 255, 255, 255]));

        let mut encoded = Vec::new();
        image::DynamicImage::ImageRgba8(image)
            .write_to(
                &mut std::io::Cursor::new(&mut encoded),
                image::ImageFormat::Bmp,
            )
            .unwrap();
        let decoded = decode_color_image(
            &encoded,
            DllSource::Rebexe,
            resources::rebexe::TARGETING_CURSOR,
        )
        .unwrap();

        assert_eq!(decoded.pixels[0].a(), 0);
        assert_eq!(decoded.pixels[1].a(), 255);
        assert_eq!(DllSource::Rebexe.dll_dir_name(), "rebexe-exe");
        assert_eq!(DllSource::Rebexe.texture_prefix(), "rebexe");
    }

    #[test]
    fn tactical_control_matte_is_transparent_but_panel_blue_is_opaque() {
        // Source: TACTICAL.DLL control overlays 1026-1061 vs. panel bitmaps.
        let mut image = image::RgbaImage::new(1, 1);
        image.put_pixel(0, 0, image::Rgba([0, 0, 255, 255]));
        let mut encoded = Vec::new();
        image::DynamicImage::ImageRgba8(image)
            .write_to(
                &mut std::io::Cursor::new(&mut encoded),
                image::ImageFormat::Png,
            )
            .unwrap();

        let control = decode_color_image(&encoded, DllSource::Tactical, 1048).unwrap();
        let panel = decode_color_image(&encoded, DllSource::Tactical, 1302).unwrap();
        assert_eq!(control.pixels[0].a(), 0);
        assert_eq!(panel.pixels[0].a(), 255);
    }

    #[test]
    fn the_menus_check_mark_keys_out_blue() {
        // A0 menus3/33 and agent-menu/alliance-agent-menu-day53: the
        // menu's fill shows around each check mark, none of its blue.
        assert!(uses_blue_screen_transparency(DllSource::Strategy, 11902));
        assert!(!uses_blue_screen_transparency(DllSource::Strategy, 11901));
    }

    #[test]
    fn the_battle_windows_art_keys_out_blue() {
        // A0 TAC-01-C010, TAC-07-C001/C005/C013: no pure blue in either
        // window; A0 TAC-01-C006: the Alliance's resting Display tab, 10791.
        for id in [
            10335, 10336, 10370, 10376, 10710, 10711, 10716, 10719, 10729, 10745, 10766, 10791,
            10792, 10971, 10976,
        ] {
            assert!(
                uses_blue_screen_transparency(DllSource::Strategy, id),
                "{id}"
            );
        }
        assert!(!uses_blue_screen_transparency(DllSource::Strategy, 10759));
    }

    #[test]
    fn the_alliance_battle_window_rail_keys_out_its_blue_corner() {
        // A0 2026-11-18-edited-saves-7 d-14 (56b287e7cb22): the Battle
        // Summary's frame shows at (474, 378), under the rail's blue pixel.
        assert!(uses_blue_screen_transparency(DllSource::Strategy, 10820));
    }

    #[test]
    fn the_encyclopedia_topics_arrows_are_keyed_on_their_first_pixel() {
        // FUN_0045ddc0: FUN_00602150(.., 0x83, 0x2891, 0x2892, ..) and
        // (.., 0x84, 0x288e, 0x288f, ..); A0 research-complete/02.
        for id in [10_382, 10_383, 10_385, 10_386] {
            assert!(uses_first_pixel_key(DllSource::Strategy, id), "{id}");
        }
        for id in [10_381, 10_384, 10_387] {
            assert!(!uses_first_pixel_key(DllSource::Strategy, id), "{id}");
        }
    }

    #[test]
    fn the_empires_pressed_capital_ships_button_is_keyed_on_its_magenta_first_pixel() {
        // FUN_005fd170 keys a button's first DIB pixel index: 0x2877's is
        // magenta (253), and A0 2026-11-17-edited-saves-5/i-04 shows the
        // page under it, not magenta; 0x2873 has the same first pixel. The
        // other category buttons' first pixel is blue and stays the blue
        // matte's.
        let blue = |id| uses_blue_screen_transparency(DllSource::Strategy, id);
        for id in [10_355, 10_359] {
            assert!(uses_first_pixel_key(DllSource::Strategy, id), "{id}");
            assert!(!blue(id), "{id}");
        }
        for id in [10_345, 10_354, 10_356, 10_358, 10_360, 10_364] {
            assert!(blue(id), "{id}");
            assert!(!uses_first_pixel_key(DllSource::Strategy, id), "{id}");
        }
    }

    #[test]
    fn the_empires_summary_rail_is_keyed_on_its_first_pixel() {
        // FUN_0044c630 -> FUN_005fd0f0: A0 2026-11-17-edited-saves-5/i-02
        // (the Empire's own Assault Summary) shows the frame through 0x2a45's
        // first-pixel grey; the Alliance's 0x2a44 is not compared there.
        assert!(uses_first_pixel_key(DllSource::Strategy, 10_821));
        assert!(!uses_first_pixel_key(DllSource::Strategy, 10_820));
    }

    #[test]
    fn the_display_pages_destination_buttons_are_keyed_on_their_first_pixel() {
        // FUN_0044c630 / FUN_0046f360: 0x2a0c and 0x2a0d (10764, 10765)
        // store black first; A0 assault-clean/04-display (the Assault on
        // Yavin read by the Alliance) and battle-clean/02 show the page
        // under their black, the 1771 black pixels of 10765 over the
        // flare non-black there. The pressed 10767 has no capture.
        for id in [10_764, 10_765] {
            assert!(uses_first_pixel_key(DllSource::Strategy, id), "{id}");
            assert!(
                !uses_blue_screen_transparency(DllSource::Strategy, id),
                "{id}"
            );
        }
        assert!(!uses_first_pixel_key(DllSource::Strategy, 10_767));
    }

    #[test]
    fn tactical_empire_highlight_and_memorize_art_key_out_blue() {
        // A0 TAC-04-C005: no blue shows at either bitmap's blue pixels.
        for id in [1036, 1037, 1040, 1041] {
            assert!(
                uses_blue_screen_transparency(DllSource::Tactical, id),
                "{id}"
            );
        }
        assert!(!uses_blue_screen_transparency(DllSource::Tactical, 1034));
    }

    #[test]
    fn tactical_selected_ship_lime_matte_is_transparent() {
        // Source: TACTICAL.DLL selected-ship portraits 2001-2029 lime compositing matte.
        let mut image = image::RgbaImage::new(2, 1);
        image.put_pixel(0, 0, image::Rgba([0, 255, 0, 255]));
        image.put_pixel(1, 0, image::Rgba([90, 100, 110, 255]));
        let mut encoded = Vec::new();
        image::DynamicImage::ImageRgba8(image)
            .write_to(
                &mut std::io::Cursor::new(&mut encoded),
                image::ImageFormat::Png,
            )
            .unwrap();
        let decoded = decode_rgba_image(&encoded, DllSource::Tactical, 2001).unwrap();
        assert_eq!(decoded.get_pixel(0, 0).0, [0, 255, 0, 0]);
        assert_eq!(decoded.get_pixel(1, 0).0, [90, 100, 110, 255]);

        let panel = decode_rgba_image(&encoded, DllSource::Tactical, 1302).unwrap();
        assert_eq!(panel.get_pixel(0, 0).0, [0, 255, 0, 255]);
    }

    #[test]
    fn galaxy_starfield_preserves_deep_blue_pixels() {
        // Source: STRATEGY.DLL galaxy starfield resources exempt from blue-screen keying.
        let mut image = image::RgbaImage::new(1, 1);
        image.put_pixel(0, 0, image::Rgba([0, 0, 255, 255]));

        let mut encoded = Vec::new();
        image::DynamicImage::ImageRgba8(image)
            .write_to(
                &mut std::io::Cursor::new(&mut encoded),
                image::ImageFormat::Png,
            )
            .unwrap();
        let decoded = decode_color_image(
            &encoded,
            DllSource::Strategy,
            resources::strategy::GALAXY_STARFIELD_BRIGHT,
        )
        .unwrap();

        assert_eq!(decoded.pixels[0].a(), 255);
    }

    #[test]
    fn gid_marker_blue_screen_becomes_transparent() {
        // Source: STRATEGY.DLL GID marker resources with palette-blue matte.
        let mut image = image::RgbaImage::new(2, 1);
        image.put_pixel(0, 0, image::Rgba([0, 0, 255, 255]));
        image.put_pixel(1, 0, image::Rgba([225, 20, 20, 255]));

        let mut encoded = Vec::new();
        image::DynamicImage::ImageRgba8(image)
            .write_to(
                &mut std::io::Cursor::new(&mut encoded),
                image::ImageFormat::Png,
            )
            .unwrap();
        let decoded = decode_rgba_image(
            &encoded,
            DllSource::Strategy,
            resources::strategy::GID_ALLIANCE_LARGEST,
        )
        .unwrap();

        assert_eq!(decoded.get_pixel(0, 0)[3], 0);
        assert_eq!(decoded.get_pixel(1, 0)[3], 255);
    }

    #[test]
    fn the_status_pictures_marks_are_keyed() {
        // FUN_0042c3b0 draws them into the object's bitmap, which its
        // windows blit keyed: STRATEGY 11501, 11502, 11514..11516, 11520
        // and the craft damage marks GOKRES 0x2640..0x278f, 0x6640..0x678f.
        for (source, resource_id) in [
            (DllSource::Strategy, 11_500),
            (DllSource::Strategy, 11_501),
            (DllSource::Strategy, 11_502),
            (DllSource::Strategy, 11_513),
            (DllSource::Strategy, 11_514),
            (DllSource::Strategy, 11_515),
            (DllSource::Strategy, 11_516),
            (DllSource::Strategy, 11_520),
            (DllSource::Strategy, 11_506),
            (DllSource::Strategy, 11_510),
            (DllSource::Strategy, 11_571),
            (DllSource::Strategy, 11_573),
            (DllSource::Gokres, 0x2640),
            (DllSource::Gokres, 0x278f),
            (DllSource::Gokres, 0x6640),
            (DllSource::Gokres, 0x678f),
            (DllSource::Gokres, 0x7840),
            (DllSource::Gokres, 0x7a9b),
        ] {
            assert!(
                uses_blue_screen_transparency(source, resource_id),
                "{resource_id}"
            );
        }
        for (source, resource_id) in [
            (DllSource::Strategy, 11_499),
            (DllSource::Strategy, 11_503),
            (DllSource::Strategy, 11_512),
            (DllSource::Gokres, 0x263f),
            (DllSource::Gokres, 0x2790),
            (DllSource::Gokres, 0x663f),
            (DllSource::Gokres, 0x6790),
        ] {
            assert!(
                !uses_blue_screen_transparency(source, resource_id),
                "{resource_id}"
            );
        }
    }

    #[test]
    fn a_regiments_own_en_route_mark_is_keyed() {
        // FUN_0042c3b0: TROOPSD 2 and 8 take their portrait + 0x1000 en route
        // (GOKRES 5185, 5250). A0 2026-11-11-regiment-en-route/04 shows the
        // picture frame, not blue, through the mark's key pixel.
        for resource_id in [0x1440, 0x1441, 0x1482, 0x1484] {
            assert!(
                uses_blue_screen_transparency(DllSource::Gokres, resource_id),
                "{resource_id}"
            );
        }
        assert!(!uses_blue_screen_transparency(DllSource::Gokres, 0x143f));
        assert!(!uses_blue_screen_transparency(DllSource::Gokres, 0x1485));
    }

    #[test]
    fn gokres_miniature_blue_screen_becomes_transparent() {
        // Source: GOKRES.DLL mini-icon resources 16000-19999 with palette-blue matte.
        let mut image = image::RgbaImage::new(3, 1);
        image.put_pixel(0, 0, image::Rgba([0, 0, 255, 255]));
        image.put_pixel(1, 0, image::Rgba([20, 20, 220, 255]));
        image.put_pixel(2, 0, image::Rgba([90, 100, 180, 255]));

        let mut encoded = Vec::new();
        image::DynamicImage::ImageRgba8(image)
            .write_to(
                &mut std::io::Cursor::new(&mut encoded),
                image::ImageFormat::Png,
            )
            .unwrap();
        for resource_id in [
            16_385,
            16_640,
            16_896,
            17_472,
            17_728,
            resources::gokres::MINI_FIGHTER_X_WING,
            resources::gokres::MINI_SHIP_CORELLIAN_CORVETTE,
            19_008,
        ] {
            let decoded = decode_color_image(&encoded, DllSource::Gokres, resource_id).unwrap();
            assert_eq!(decoded.pixels[0].a(), 0);
            // Only the exact key goes: FUN_005fd170 takes the first DIB
            // pixel's index and FUN_005fc710 skips `*src == key` alone.
            assert_eq!(decoded.pixels[1].a(), 255);
            assert_eq!(decoded.pixels[2].a(), 255);
        }
    }

    #[test]
    fn status_pictures_drop_their_blue_matte_but_manager_scenes_stay_opaque() {
        // FUN_0042c3b0 composes a unit's or facility's picture and the
        // Status window blits it keyed (FUN_005fd0f0, FUN_00443130); GOKRES
        // 262..264 are full production-manager scenes.
        let mut image = image::RgbaImage::new(2, 1);
        image.put_pixel(0, 0, image::Rgba([0, 0, 255, 255]));
        image.put_pixel(1, 0, image::Rgba([90, 100, 180, 255]));
        let mut encoded = Vec::new();
        image::DynamicImage::ImageRgba8(image)
            .write_to(
                &mut std::io::Cursor::new(&mut encoded),
                image::ImageFormat::Png,
            )
            .unwrap();
        let alpha = |resource_id| {
            decode_color_image(&encoded, DllSource::Gokres, resource_id)
                .unwrap()
                .pixels[0]
                .a()
        };

        for keyed in [1, 261, 512, 1_089, 1_412] {
            assert_eq!(alpha(keyed), 0, "{keyed}");
        }
        for opaque in [262, 263, 264] {
            assert_eq!(alpha(opaque), 255, "{opaque}");
        }
    }

    #[test]
    fn system_window_frames_show_the_page_scene_through_their_blue_matte() {
        // Frames 0560 (failed multiplayer recording) and pravus 0385: the
        // construction bands, their strips, the yard column and the facility
        // cells show STRATEGY 10297's scene where they carry the blue key;
        // the scene itself stays opaque.
        let mut image = image::RgbaImage::new(2, 1);
        image.put_pixel(0, 0, image::Rgba([0, 0, 255, 255]));
        image.put_pixel(1, 0, image::Rgba([131, 131, 131, 255]));
        let mut encoded = Vec::new();
        image::DynamicImage::ImageRgba8(image)
            .write_to(
                &mut std::io::Cursor::new(&mut encoded),
                image::ImageFormat::Png,
            )
            .unwrap();
        let alpha = |resource_id| {
            decode_color_image(&encoded, DllSource::Strategy, resource_id)
                .unwrap()
                .pixels
                .iter()
                .map(|pixel| pixel.a())
                .collect::<Vec<_>>()
        };
        for keyed in [10262, 10263, 10264, 10290, 10291, 10296, 10298] {
            assert_eq!(alpha(keyed), [0, 255], "{keyed}");
        }
        assert_eq!(alpha(10297), [255, 255]);
    }

    #[test]
    fn facility_page_pictures_show_the_page_scene_through_their_blue_matte() {
        // STRATEGY 9001..9033 (FUN_00458fe0's facility pictures) carry a
        // pure-blue matte around the building; hyp: the facility list blits
        // them keyed over the page scene 10297.
        let mut image = image::RgbaImage::new(2, 1);
        image.put_pixel(0, 0, image::Rgba([0, 0, 255, 255]));
        image.put_pixel(1, 0, image::Rgba([131, 131, 131, 255]));
        let mut encoded = Vec::new();
        image::DynamicImage::ImageRgba8(image)
            .write_to(
                &mut std::io::Cursor::new(&mut encoded),
                image::ImageFormat::Png,
            )
            .unwrap();
        let alpha = |resource_id| {
            decode_color_image(&encoded, DllSource::Strategy, resource_id)
                .unwrap()
                .pixels
                .iter()
                .map(|pixel| pixel.a())
                .collect::<Vec<_>>()
        };
        for keyed in [9001, 9005, 9006, 9030, 9033] {
            assert_eq!(alpha(keyed), [0, 255], "{keyed}");
        }
        for opaque in [9000, 9034] {
            assert_eq!(alpha(opaque), [255, 255], "{opaque}");
        }
    }

    #[test]
    fn story_portraits_key_out_their_blue_matte_but_backgrounds_stay_opaque() {
        // FUN_0046a320 blits a message's foreground (STRATEGY 6208.. and
        // 6720..) keyed over its background (1042, 1057, ...).
        let mut image = image::RgbaImage::new(1, 1);
        image.put_pixel(0, 0, image::Rgba([0, 0, 255, 255]));
        let mut encoded = Vec::new();
        image::DynamicImage::ImageRgba8(image)
            .write_to(
                &mut std::io::Cursor::new(&mut encoded),
                image::ImageFormat::Png,
            )
            .unwrap();
        let alpha = |resource_id| {
            decode_color_image(&encoded, DllSource::Strategy, resource_id)
                .unwrap()
                .pixels[0]
                .a()
        };
        for keyed in [6208, 6210, 6273, 6720, 6811] {
            assert_eq!(alpha(keyed), 0, "{keyed}");
        }
        for opaque in [1042, 1043, 1057] {
            assert_eq!(alpha(opaque), 255, "{opaque}");
        }
    }

    #[test]
    fn message_index_rail_buttons_key_out_their_blue() {
        // FUN_00602d30 blits button art keyed: the Empire's Display Message
        // 10378 / 10379 and the posting toggle 10872..10875, 10951..10953.
        let mut image = image::RgbaImage::new(1, 1);
        image.put_pixel(0, 0, image::Rgba([0, 0, 255, 255]));
        let mut encoded = Vec::new();
        image::DynamicImage::ImageRgba8(image)
            .write_to(
                &mut std::io::Cursor::new(&mut encoded),
                image::ImageFormat::Png,
            )
            .unwrap();
        let alpha = |resource_id| {
            decode_color_image(&encoded, DllSource::Strategy, resource_id)
                .unwrap()
                .pixels[0]
                .a()
        };
        for keyed in [
            10378, 10379, 10872, 10875, 10953, 10959, 10962, 10878, 10881, 10870, 11552,
        ] {
            assert_eq!(alpha(keyed), 0, "{keyed}");
        }
        // 10380 keys too: A0 encyclopedia/index-empire-day143 shows the
        // Empire's 0x67 rail button's blue corners keyed at (426, 89).
        for opaque in [10869, 10876, 10877, 10879, 10954, 10958, 10963, 11553] {
            assert_eq!(alpha(opaque), 255, "{opaque}");
        }
    }

    #[test]
    fn the_message_windows_disabled_scroll_arrows_key_out_their_blue() {
        // FUN_0046a200 shows 10921 (0x96) and 10950 (0x9a) at the list's
        // ends; A0 2026-11-12-afternoon/10-msg (one message open) shows
        // both over the window's black with no blue pixel left.
        let mut image = image::RgbaImage::new(1, 1);
        image.put_pixel(0, 0, image::Rgba([0, 0, 255, 255]));
        let mut encoded = Vec::new();
        image::DynamicImage::ImageRgba8(image)
            .write_to(
                &mut std::io::Cursor::new(&mut encoded),
                image::ImageFormat::Png,
            )
            .unwrap();
        for keyed in [10919, 10920, 10921, 10948, 10949, 10950] {
            let decoded = decode_color_image(&encoded, DllSource::Strategy, keyed).unwrap();
            assert_eq!(decoded.pixels[0].a(), 0, "{keyed}");
        }
    }

    #[test]
    fn message_index_row_icons_key_out_their_black() {
        // FUN_00468ab0 blits a row's icon keyed on palette index 0 (black);
        // the chosen bar 10915 stays opaque.
        let mut image = image::RgbaImage::new(2, 1);
        image.put_pixel(0, 0, image::Rgba([0, 0, 0, 255]));
        image.put_pixel(1, 0, image::Rgba([1, 0, 0, 255]));
        let mut encoded = Vec::new();
        image::DynamicImage::ImageRgba8(image)
            .write_to(
                &mut std::io::Cursor::new(&mut encoded),
                image::ImageFormat::Png,
            )
            .unwrap();
        let alpha = |resource_id| {
            let decoded = decode_color_image(&encoded, DllSource::Strategy, resource_id).unwrap();
            [decoded.pixels[0].a(), decoded.pixels[1].a()]
        };
        for keyed in [10906, 10911, 10916, 10963, 10969] {
            assert_eq!(alpha(keyed), [0, 255], "{keyed}");
        }
        for opaque in [10905, 10912, 10915, 10962, 10970] {
            assert_eq!(alpha(opaque), [255, 255], "{opaque}");
        }
    }

    #[test]
    fn the_defenses_windows_tabs_key_their_first_pixel_and_keep_their_blue() {
        // FUN_00602d30 -> FUN_005fd0f0 keys the first DIB pixel only. A0
        // garrison-clean/test-day483-yavin-regiments: the selected
        // Regiments tab 10564 shows its pure blue right columns, and
        // 10577's white shows under each tab's magenta corner.
        let bytes = indexed_bmp(&[[255, 0, 255], [0, 0, 255]]);
        for resource_id in [10550, 10563, 10564, 10571, 10576] {
            let decoded = decode_color_image(&bytes, DllSource::Strategy, resource_id).unwrap();
            assert_eq!(
                [decoded.pixels[0].a(), decoded.pixels[1].a()],
                [0, 255],
                "{resource_id}"
            );
        }
    }

    #[test]
    fn build_selections_buttons_key_out_their_first_pixels_colour() {
        // FUN_005fd170 keeps the first byte of the bits as the key and
        // FUN_005fd0f0 skips it: 10594's corners (index 174, pink) show the
        // window behind in A0; the background 10800 is blitted plain.
        let mut palette = vec![[10, 20, 30]; 256];
        palette[0] = [204, 28, 205];
        let bytes = indexed_bmp(&palette);
        let alpha = |resource_id| {
            let decoded = decode_color_image(&bytes, DllSource::Strategy, resource_id).unwrap();
            [decoded.pixels[0].a(), decoded.pixels[1].a()]
        };
        // 10240, the destroyed system's asteroid field (FUN_0060bd20 loads
        // it keyed; A0 menus3/05).
        for keyed in [
            10108, 10109, 10117, 10118, 10128, 10129, 10240, 10592, 10594, 10597, 10606, 10607,
            10610, 10613, 11103, 11110, 11117, 11120, 10658, 10664, 10685, 10688, 10692, 10695,
            10750, 10753,
        ] {
            assert_eq!(alpha(keyed), [0, 255], "{keyed}");
        }
        for opaque in [
            10107, 10110, 10116, 10119, 10127, 10130, 10239, 10241, 10591, 10598, 10605, 10608,
            10609, 10614, 10800, 11102, 11111, 11116, 11121, 10654, 10666, 10689, 10749, 10754,
        ] {
            assert_eq!(alpha(opaque), [255, 255], "{opaque}");
        }
    }

    #[test]
    fn sector_planet_blue_screen_becomes_transparent() {
        // Source: STRATEGY.DLL sector planet resources 10212-10239 with palette-blue matte.
        let mut image = image::RgbaImage::new(2, 1);
        image.put_pixel(0, 0, image::Rgba([0, 0, 255, 255]));
        image.put_pixel(1, 0, image::Rgba([120, 140, 180, 255]));

        let mut encoded = Vec::new();
        image::DynamicImage::ImageRgba8(image)
            .write_to(
                &mut std::io::Cursor::new(&mut encoded),
                image::ImageFormat::Png,
            )
            .unwrap();
        for resource_id in [10212, 10234, 10237, 10239] {
            let decoded = decode_color_image(&encoded, DllSource::Strategy, resource_id).unwrap();
            assert_eq!(decoded.pixels[0].a(), 0);
            assert_eq!(decoded.pixels[1].a(), 255);
        }
    }

    #[test]
    fn the_gid_legends_art_keys_out_its_blue_first_pixel() {
        // FUN_00452630 blits each legend bitmap keyed (FUN_005fd0f0); A0
        // 2026-11-13-gid/A3 shows the shaded galaxy round Loyal's 10181,
        // Obedient's 10180, the separator 10182 and the side key 10241..
        // 10245.
        let mut image = image::RgbaImage::new(2, 1);
        image.put_pixel(0, 0, image::Rgba([0, 0, 255, 255]));
        image.put_pixel(1, 0, image::Rgba([255, 255, 255, 255]));
        let mut encoded = Vec::new();
        image::DynamicImage::ImageRgba8(image)
            .write_to(
                &mut std::io::Cursor::new(&mut encoded),
                image::ImageFormat::Png,
            )
            .unwrap();
        for resource_id in [10180, 10181, 10182, 10241, 10243, 10245] {
            let decoded = decode_color_image(&encoded, DllSource::Strategy, resource_id).unwrap();
            assert_eq!(
                [decoded.pixels[0].a(), decoded.pixels[1].a()],
                [0, 255],
                "{resource_id}"
            );
        }
    }

    #[test]
    fn the_gid_legends_empire_and_neutral_keys_show_the_galaxy_through_their_black() {
        // FUN_00452240 blits the legend's composed layout keyed on index 0
        // (FUN_005fbea0's zeroed surface, FUN_005fd170): A0 2026-11-13-gid
        // A3 shows the shaded galaxy through 10241's and 10245's black.
        let mut image = image::RgbaImage::new(3, 1);
        image.put_pixel(0, 0, image::Rgba([0, 0, 255, 255]));
        image.put_pixel(1, 0, image::Rgba([0, 0, 0, 255]));
        image.put_pixel(2, 0, image::Rgba([3, 251, 251, 255]));
        let mut encoded = Vec::new();
        image::DynamicImage::ImageRgba8(image)
            .write_to(
                &mut std::io::Cursor::new(&mut encoded),
                image::ImageFormat::Png,
            )
            .unwrap();
        let alpha = |resource_id| {
            let decoded = decode_color_image(&encoded, DllSource::Strategy, resource_id).unwrap();
            decoded
                .pixels
                .iter()
                .map(|pixel| pixel.a())
                .collect::<Vec<_>>()
        };
        assert_eq!(alpha(10241), [0, 0, 255]);
        assert_eq!(alpha(10245), [0, 0, 255]);
        // Galaxy marks keep their black.
        assert_eq!(alpha(10158), [0, 255, 255]);
    }

    #[test]
    fn fleet_window_overlays_key_out_their_blue_matte_and_its_tabs_do_not() {
        // STRATEGY 10400.. frames and pictures, 10775/10783 fleet icons and
        // 11536.. rail icons carry the palette-blue matte; the pane art
        // 10407 and the tab art 10409.. are blitted whole and clipped.
        let mut image = image::RgbaImage::new(2, 1);
        image.put_pixel(0, 0, image::Rgba([0, 0, 255, 255]));
        image.put_pixel(1, 0, image::Rgba([255, 0, 0, 255]));

        let mut encoded = Vec::new();
        image::DynamicImage::ImageRgba8(image)
            .write_to(
                &mut std::io::Cursor::new(&mut encoded),
                image::ImageFormat::Png,
            )
            .unwrap();
        for resource_id in [
            10400, 10401, 10420, 10425, 10451, 10475, 10775, 10784, 11536,
        ] {
            let decoded = decode_color_image(&encoded, DllSource::Strategy, resource_id).unwrap();
            assert_eq!(decoded.pixels[0].a(), 0, "{resource_id}");
            assert_eq!(decoded.pixels[1].a(), 255, "{resource_id}");
        }
        for resource_id in [10407, 10409, 10416, 10770] {
            let decoded = decode_color_image(&encoded, DllSource::Strategy, resource_id).unwrap();
            assert_eq!(decoded.pixels[0].a(), 255, "{resource_id}");
        }
    }

    #[test]
    fn every_quadrant_icon_keys_out_its_blue_matte() {
        // STRATEGY 10771..10790 (FUN_0045ca80's four kinds, both bitmaps,
        // every side) each carry the palette-blue matte; the Fleet window's
        // background 10770 beside them does not. (10791 after them, the
        // Battle Summary's Display tab, is keyed too: A0 TAC-01-C006.)
        let mut image = image::RgbaImage::new(1, 1);
        image.put_pixel(0, 0, image::Rgba([0, 0, 255, 255]));
        let mut encoded = Vec::new();
        image::DynamicImage::ImageRgba8(image)
            .write_to(
                &mut std::io::Cursor::new(&mut encoded),
                image::ImageFormat::Png,
            )
            .unwrap();
        for resource_id in [10771, 10774, 10777, 10781, 10788, 10790] {
            let decoded = decode_color_image(&encoded, DllSource::Strategy, resource_id).unwrap();
            assert_eq!(decoded.pixels[0].a(), 0, "{resource_id}");
        }
        for resource_id in [10770] {
            let decoded = decode_color_image(&encoded, DllSource::Strategy, resource_id).unwrap();
            assert_eq!(decoded.pixels[0].a(), 255, "{resource_id}");
        }
    }

    // LAB_004ac550: each channel c becomes c / 6 + 50 (0x2aaaaaab, then
    // add dl, 0x32).
    #[test]
    fn the_sector_shade_divides_each_channel_by_six_and_adds_fifty() {
        assert_eq!(sector_shade([36, 37, 71]), [56, 56, 61]);
        assert_eq!(sector_shade([255, 255, 255]), [92, 92, 92]);
        assert_eq!(sector_shade([0, 5, 6]), [50, 50, 51]);
    }

    // FUN_005fddd0: an entry maps to the palette entry nearest its shade by
    // squared distance, starting from itself, taking a later one only when
    // strictly nearer, and stopping at an exact match. The A0 sector window
    // shows the galaxy's (36, 37, 71) as (59, 59, 59).
    #[test]
    fn the_shade_table_takes_the_nearest_palette_entry() {
        let palette = [
            [36, 37, 71],
            [59, 59, 59],
            [0, 0, 0],
            [56, 56, 61],
            [56, 56, 61],
        ];
        let table = sector_shade_table(&palette);
        // (56, 56, 61) is in the palette: the first exact match, index 3.
        assert_eq!(table[0], 3);
        // (59, 59, 59) shades to (59, 59, 59): itself.
        assert_eq!(table[1], 1);
        // (0, 0, 0) shades to (50, 50, 50): (56, 56, 61) at 193 beats
        // (59, 59, 59) at 243.
        assert_eq!(table[2], 3);
        let gray = [[59, 59, 59], [36, 37, 71]];
        assert_eq!(sector_shade_table(&gray), [0, 0]);
    }

    // A colour drawn into the starfield takes its nearest palette entry
    // (GDI), which FUN_005fe050 maps through FUN_005fddd0's table: red
    // (255, 0, 0) becomes (91, 67, 51), as A0 sector-windows/02-second
    // shows the shaded "Popular Support".
    #[test]
    fn a_colour_shades_through_its_nearest_palette_entry() {
        let palette = [[36, 37, 71], [250, 3, 0], [91, 67, 51], [92, 50, 90]];
        assert_eq!(shaded_palette_color(&palette, [255, 0, 0]), [91, 67, 51]);
        // An entry already shaded maps to the nearest of its own shade.
        assert_eq!(shaded_palette_color(&palette, [36, 37, 71]), [36, 37, 71]);
        assert_eq!(shaded_palette_color(&[], [255, 0, 0]), [92, 50, 50]);
    }

    /// A 2 by 1, 8-bit BMP with `palette`, pixels 0 and 1.
    pub(crate) fn indexed_bmp(palette: &[[u8; 3]]) -> Vec<u8> {
        let colors = u32::try_from(palette.len()).unwrap();
        let offset = 14 + 40 + 4 * colors;
        let mut bytes = Vec::new();
        bytes.extend(b"BM");
        bytes.extend((offset + 4).to_le_bytes());
        bytes.extend([0; 4]);
        bytes.extend(offset.to_le_bytes());
        bytes.extend(40u32.to_le_bytes());
        bytes.extend(2i32.to_le_bytes());
        bytes.extend(1i32.to_le_bytes());
        bytes.extend(1u16.to_le_bytes());
        bytes.extend(8u16.to_le_bytes());
        bytes.extend([0; 4]);
        bytes.extend(4u32.to_le_bytes());
        bytes.extend([0; 8]);
        bytes.extend(colors.to_le_bytes());
        bytes.extend([0; 4]);
        for [r, g, b] in palette {
            bytes.extend([*b, *g, *r, 0]);
        }
        bytes.extend([0, 1, 0, 0]);
        bytes
    }

    #[test]
    fn the_battle_group_bar_keys_its_first_pixels_grey() {
        // A0 TAC-02-C012: the backdrop 1000 shows under the squadron
        // button 1020's index 17 (40, 40, 40), its first DIB pixel
        // (FUN_005fd170); the same grey elsewhere in the panel 1302 stays.
        let bytes = indexed_bmp(&[[40, 40, 40], [96, 96, 96]]);
        for id in [
            1001, 1004, 1007, 1010, 1012, 1016, 1020, 1021, 1023, 1034, 1101, 1105, 1117, 1118,
            1133, 1149, 1155, 1170, 1171, 1206,
        ] {
            let button = decode_color_image(&bytes, DllSource::Tactical, id).unwrap();
            assert_eq!(
                (button.pixels[0].a(), button.pixels[1].a()),
                (0, 255),
                "{id}"
            );
        }
        for panel in [1302, 1303, 1304, 1306] {
            let panel = decode_color_image(&bytes, DllSource::Tactical, panel).unwrap();
            assert_eq!(panel.pixels[0].a(), 255);
        }
    }

    #[test]
    fn the_subsystem_icons_take_the_battle_palettes_red_and_yellow() {
        // A0 TAC-03-C001: 1210's fire shows (230, 0, 0) and (255, 230, 60),
        // the battle palette's entries 140 and 146 (TACTICAL 5531..5557).
        let mut palette = vec![[0, 0, 0]; 256];
        palette[0] = [255, 0, 0];
        palette[1] = [9, 9, 9];
        palette[140] = [255, 0, 0];
        palette[146] = [255, 255, 0];
        let mut bytes = indexed_bmp(&palette);
        let offset = u32::from_le_bytes(bytes[10..14].try_into().unwrap()) as usize;
        // The first pixel is the key (index 1); the second shows the entry.
        bytes[offset] = 1;
        for (index, battle) in [(140, [230, 0, 0]), (146, [255, 230, 60])] {
            bytes[offset + 1] = index;
            let icon = decode_rgba_image(&bytes, DllSource::Tactical, 1210).unwrap();
            assert_eq!(
                icon.get_pixel(1, 0).0,
                [battle[0], battle[1], battle[2], 255]
            );
        }
        bytes[offset + 1] = 140;
        let panel = decode_rgba_image(&bytes, DllSource::Tactical, 1302).unwrap();
        assert_eq!(panel.get_pixel(1, 0).0, [255, 0, 0, 255]);
    }

    // A keyed marker's blue matte stays transparent when shaded: the sector
    // window's copy holds only what the galaxy view drew.
    #[test]
    fn a_shaded_keyed_bitmap_keeps_its_matte_transparent() {
        let bytes = indexed_bmp(&[[0, 0, 255], [255, 255, 255]]);
        let marker = resources::strategy::GID_UNEXPLORED;
        let image = shade_bitmap(&bytes, DllSource::Strategy, marker).unwrap();
        assert_eq!(image.pixels[0].a(), 0);
        assert_eq!(image.pixels[1].a(), 255);
        let opaque = shade_bitmap(&bytes, DllSource::Strategy, 903).unwrap();
        assert_eq!(opaque.pixels[0].a(), 255);
    }

    // The shaded texture comes from the staged original BMP, once.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn the_cache_shades_a_staged_bitmap_once() {
        let base = std::env::temp_dir().join(format!(
            "open-rebellion-shaded-{}-{}",
            std::process::id(),
            std::thread::current()
                .name()
                .unwrap_or("test")
                .replace("::", "-")
        ));
        let folder = base.join("strategy-dll").join("BMP");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(
            folder.join("903.bmp"),
            indexed_bmp(&[[36, 37, 71], [59, 59, 59]]),
        )
        .unwrap();
        let ctx = egui::Context::default();
        let mut cache = BmpCache::new();
        cache.set_base_path(&base);
        let first = cache
            .get_shaded(&ctx, DllSource::Strategy, 903)
            .map(egui::TextureHandle::id)
            .unwrap();
        assert_eq!(
            cache
                .get_shaded(&ctx, DllSource::Strategy, 903)
                .map(egui::TextureHandle::id),
            Some(first)
        );
        assert!(cache.get_shaded(&ctx, DllSource::Strategy, 902).is_none());
        std::fs::remove_dir_all(base).unwrap();
    }

    // FUN_005fe050 maps each pixel of the sector window's copy through the
    // table of the copy's palette.
    #[test]
    fn a_shaded_bitmap_maps_each_pixel_through_its_palettes_table() {
        let bytes = indexed_bmp(&[[36, 37, 71], [59, 59, 59]]);
        assert_eq!(bmp_palette(&bytes), Some(vec![[36, 37, 71], [59, 59, 59]]));
        let image = shade_bitmap(&bytes, DllSource::Strategy, 903).unwrap();
        assert_eq!(image.size, [2, 1]);
        assert_eq!(image.pixels[0], egui::Color32::from_rgb(59, 59, 59));
        assert_eq!(image.pixels[1], egui::Color32::from_rgb(59, 59, 59));
    }

    #[test]
    fn the_defenses_windows_row_frames_and_rail_icons_key_out_their_blue_matte() {
        // STRATEGY 10578/10579 (the row frames,
        // keyed over the mini by FUN_004a9ab0) and 11530..11535 (the rail
        // icons, which FUN_00428d70 blits keyed; the A0 rail capture of a
        // System window shows no blue) carry the palette-blue matte; the
        // background 10577 is the window's surface and stays opaque.
        let mut image = image::RgbaImage::new(1, 1);
        image.put_pixel(0, 0, image::Rgba([0, 0, 255, 255]));
        let mut encoded = Vec::new();
        image::DynamicImage::ImageRgba8(image)
            .write_to(
                &mut std::io::Cursor::new(&mut encoded),
                image::ImageFormat::Png,
            )
            .unwrap();
        for resource_id in [10578, 10579, 11530, 11532, 11533, 11535] {
            let decoded = decode_color_image(&encoded, DllSource::Strategy, resource_id).unwrap();
            assert_eq!(decoded.pixels[0].a(), 0, "{resource_id}");
        }
        for resource_id in [10549, 10577, 10580, 11529] {
            let decoded = decode_color_image(&encoded, DllSource::Strategy, resource_id).unwrap();
            assert_eq!(decoded.pixels[0].a(), 255, "{resource_id}");
        }
    }

    #[test]
    fn the_fleet_finders_tabs_and_buttons_key_out_their_blue_matte() {
        // STRATEGY 10500..10506 (the side tabs), 10514..10521 (Close and
        // Display) and 10528..10535 (Fleet Finder and Ship Finder), buttons
        // FUN_00461960 builds, blitted keyed by FUN_00602d30; the panels
        // 10522..10527 behind them stay opaque.
        let mut image = image::RgbaImage::new(1, 1);
        image.put_pixel(0, 0, image::Rgba([0, 0, 255, 255]));
        let mut encoded = Vec::new();
        image::DynamicImage::ImageRgba8(image)
            .write_to(
                &mut std::io::Cursor::new(&mut encoded),
                image::ImageFormat::Png,
            )
            .unwrap();
        for resource_id in [10500, 10506, 10514, 10521, 10528, 10535] {
            let decoded = decode_color_image(&encoded, DllSource::Strategy, resource_id).unwrap();
            assert_eq!(decoded.pixels[0].a(), 0, "{resource_id}");
        }
        for resource_id in [10499, 10507, 10513, 10522, 10527, 10536] {
            let decoded = decode_color_image(&encoded, DllSource::Strategy, resource_id).unwrap();
            assert_eq!(decoded.pixels[0].a(), 255, "{resource_id}");
        }
    }

    #[test]
    fn the_system_finders_neutral_and_unexplored_tabs_key_out_blue() {
        // STRATEGY 10508/10509 and 10511/10512, the System Finder's tabs 4
        // and 5 (FUN_00460270): A0 system-finder/01-f2.png shows the panel's
        // white, not blue, under their first pixel at (192, 118) and
        // (244, 118) in the window.
        let mut image = image::RgbaImage::new(1, 1);
        image.put_pixel(0, 0, image::Rgba([0, 0, 255, 255]));
        let mut encoded = Vec::new();
        image::DynamicImage::ImageRgba8(image)
            .write_to(
                &mut std::io::Cursor::new(&mut encoded),
                image::ImageFormat::Png,
            )
            .unwrap();
        for resource_id in [10508, 10509, 10511, 10512] {
            let decoded = decode_color_image(&encoded, DllSource::Strategy, resource_id).unwrap();
            assert_eq!(decoded.pixels[0].a(), 0, "{resource_id}");
        }
    }

    #[test]
    fn the_missions_windows_frames_tabs_rail_icons_and_empire_minis_key_out_their_blue_matte() {
        // STRATEGY 11127/11128 (the row frames FUN_004a1590 keys over a
        // mission's mini), 11560..11569 (the tab buttons, blitted keyed by
        // FUN_00602d30) and 11539..11541 (the rail icons, FUN_004a21c0);
        // GOKRES 0x5c00.. (the Empire's mission minis, which the list blits
        // keyed in FUN_00609960). The background 11165 stays opaque.
        let mut image = image::RgbaImage::new(1, 1);
        image.put_pixel(0, 0, image::Rgba([0, 0, 255, 255]));
        let mut encoded = Vec::new();
        image::DynamicImage::ImageRgba8(image)
            .write_to(
                &mut std::io::Cursor::new(&mut encoded),
                image::ImageFormat::Png,
            )
            .unwrap();
        let alpha = |source, resource_id| {
            decode_color_image(&encoded, source, resource_id)
                .unwrap()
                .pixels[0]
                .a()
        };
        for resource_id in [11127, 11128, 11539, 11541, 11560, 11569] {
            assert_eq!(alpha(DllSource::Strategy, resource_id), 0, "{resource_id}");
        }
        for resource_id in [11126, 11129, 11165, 11542, 11559, 11574] {
            assert_eq!(
                alpha(DllSource::Strategy, resource_id),
                255,
                "{resource_id}"
            );
        }
        // The mission kind icons, keyed (A0 kinds/12): 3088 Diplomacy, 7190
        // the Empire's Recruitment, 3330 and 7426 the ranges' ends.
        for resource_id in [
            1_600, 1_935, 2_112, 2_715, 3_072, 3_088, 3_330, 5_696, 6_031, 7_168, 7_190, 7_426,
            20_480, 21_569, 22_336, 22_527, 23_552, 23_568, 23_807,
        ] {
            assert_eq!(alpha(DllSource::Gokres, resource_id), 0, "{resource_id}");
        }
        for resource_id in [
            1_599, 1_936, 2_111, 2_716, 3_071, 3_331, 5_695, 6_032, 7_167, 7_427, 22_528, 23_551,
            23_808,
        ] {
            assert_eq!(alpha(DllSource::Gokres, resource_id), 255, "{resource_id}");
        }
    }

    #[test]
    fn unrelated_blue_resource_remains_opaque() {
        let mut image = image::RgbaImage::new(1, 1);
        image.put_pixel(0, 0, image::Rgba([0, 0, 255, 255]));

        let mut encoded = Vec::new();
        image::DynamicImage::ImageRgba8(image)
            .write_to(
                &mut std::io::Cursor::new(&mut encoded),
                image::ImageFormat::Png,
            )
            .unwrap();
        // GOKRES 2112 was used here until the Status window's trace showed
        // it is a character portrait blitted keyed (FUN_00443130), and 3088
        // until A0 showed the mission kind icons keyed (kinds/12); 2900 is
        // outside every keyed range.
        let decoded = decode_color_image(&encoded, DllSource::Gokres, 2900).unwrap();

        assert_eq!(decoded.pixels[0].a(), 255);
    }

    #[test]
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_possible_wrap,
        reason = "Rendering uses floating pixel coordinates and fixed-width resource IDs; retain existing rounding and narrowing."
    )]
    fn native_hit_mask_uses_bottom_left_palette_key_and_strict_edges() {
        let width = 4usize;
        let height = 4usize;
        let row_stride = 4usize;
        let pixel_offset = 14 + 40 + 256 * 4;
        let mut encoded = vec![0u8; pixel_offset + row_stride * height];
        encoded[0..2].copy_from_slice(b"BM");
        let encoded_len = encoded.len() as u32;
        encoded[2..6].copy_from_slice(&encoded_len.to_le_bytes());
        encoded[10..14].copy_from_slice(&(pixel_offset as u32).to_le_bytes());
        encoded[14..18].copy_from_slice(&40u32.to_le_bytes());
        encoded[18..22].copy_from_slice(&(width as i32).to_le_bytes());
        encoded[22..26].copy_from_slice(&(height as i32).to_le_bytes());
        encoded[26..28].copy_from_slice(&1u16.to_le_bytes());
        encoded[28..30].copy_from_slice(&8u16.to_le_bytes());
        encoded[34..38].copy_from_slice(&((row_stride * height) as u32).to_le_bytes());

        // Indices 3 and 7 deliberately share a palette color. The native mask
        // compares indices, not decoded RGBA values. The first stored pixel is
        // index 7, and an interior index-7 pixel is transparent too.
        encoded[14 + 40 + 3 * 4..14 + 40 + 3 * 4 + 4].copy_from_slice(&[0, 255, 0, 0]);
        encoded[14 + 40 + 7 * 4..14 + 40 + 7 * 4 + 4].copy_from_slice(&[0, 255, 0, 0]);
        for stored_y in 0..height {
            let row = pixel_offset + stored_y * row_stride;
            encoded[row..row + width].fill(3);
        }
        encoded[pixel_offset] = 7;
        let interior_stored_y = height - 1 - 2;
        encoded[pixel_offset + interior_stored_y * row_stride + 2] = 7;

        let mask = BitmapHitMask::from_bytes(&encoded).unwrap();

        assert!(!mask.contains(0, 1));
        assert!(!mask.contains(1, 0));
        assert!(mask.contains(1, 1));
        assert!(!mask.contains(2, 2));
        assert!(!mask.contains(4, 1));
        assert!(!mask.contains(1, 4));
    }
}

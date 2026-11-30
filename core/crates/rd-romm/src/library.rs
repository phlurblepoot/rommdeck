//! The library: platforms, ROMs, collections, firmware and per-user ROM data
//! (design 02 §2.4).
//!
//! DTOs keep only the fields RommDeck stores (see the `platform`, `game`,
//! `game_file`, `game_user` and `collection` tables). Unknown fields are
//! ignored, `null` becomes the default, and timestamps are parsed leniently.

use std::collections::HashSet;

use chrono::{DateTime, Utc};
use futures::StreamExt;
use rd_model::{CollectionId, FileCategory, FileId, GameId, PlatformId};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::client::{Query, RommClient, decode_json};
use crate::de::Tri;
use crate::error::{Result, RommError};
use crate::ids::{FirmwareId, UserId};
use crate::saves::{Save, State};
use crate::time;

/// RomM's cap on `rom_ids` per request.
pub const MAX_ROM_IDS_PER_REQUEST: usize = 500;

/// A platform (`GET /api/platforms`).
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Platform {
    pub id: PlatformId,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub slug: String,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub fs_slug: String,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub name: String,
    /// The user's custom name ("" when unset; see [`Platform::label`]).
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub custom_name: Option<String>,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub display_name: Option<String>,
    /// Games on the platform. The UI hides platforms with none.
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub rom_count: i64,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub category: Option<String>,
    #[serde(default, deserialize_with = "crate::de::lenient_i64")]
    pub generation: Option<i64>,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub family_name: Option<String>,
    /// Logo URL (usually an external IGDB URL).
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub url_logo: Option<String>,
    #[serde(default, deserialize_with = "crate::de::lenient_i64")]
    pub ra_id: Option<i64>,
    #[serde(default, deserialize_with = "crate::de::lenient_i64")]
    pub igdb_id: Option<i64>,
    #[serde(default, deserialize_with = "crate::de::lenient_i64")]
    pub firmware_count: Option<i64>,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub missing_from_fs: bool,
    #[serde(default, with = "time::opt")]
    pub created_at: Option<DateTime<Utc>>,
    #[serde(default, with = "time::opt")]
    pub updated_at: Option<DateTime<Utc>>,
}

impl Platform {
    /// The name to show: custom name, then display name, then name.
    pub fn label(&self) -> &str {
        self.custom_name
            .as_deref()
            .or(self.display_name.as_deref())
            .filter(|s| !s.is_empty())
            .unwrap_or(&self.name)
    }
}

/// The merged metadata record of a ROM (`metadatum`).
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct RomMetadatum {
    #[serde(deserialize_with = "crate::de::nullable")]
    pub genres: Vec<String>,
    #[serde(deserialize_with = "crate::de::nullable")]
    pub franchises: Vec<String>,
    #[serde(deserialize_with = "crate::de::nullable")]
    pub collections: Vec<String>,
    #[serde(deserialize_with = "crate::de::nullable")]
    pub companies: Vec<String>,
    #[serde(deserialize_with = "crate::de::nullable")]
    pub publishers: Vec<String>,
    #[serde(deserialize_with = "crate::de::nullable")]
    pub developers: Vec<String>,
    #[serde(deserialize_with = "crate::de::nullable")]
    pub game_modes: Vec<String>,
    #[serde(deserialize_with = "crate::de::nullable")]
    pub age_ratings: Vec<String>,
    #[serde(deserialize_with = "crate::de::lenient_string")]
    pub player_count: Option<String>,
    /// Epoch milliseconds.
    #[serde(deserialize_with = "crate::de::lenient_i64")]
    pub first_release_date: Option<i64>,
    pub average_rating: Option<f64>,
}

/// Metadata-provider ids of a ROM.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct ProviderIds {
    #[serde(deserialize_with = "crate::de::lenient_i64")]
    pub igdb_id: Option<i64>,
    #[serde(deserialize_with = "crate::de::lenient_i64")]
    pub sgdb_id: Option<i64>,
    #[serde(deserialize_with = "crate::de::lenient_i64")]
    pub moby_id: Option<i64>,
    #[serde(deserialize_with = "crate::de::lenient_i64")]
    pub ss_id: Option<i64>,
    #[serde(deserialize_with = "crate::de::lenient_i64")]
    pub launchbox_id: Option<i64>,
    #[serde(deserialize_with = "crate::de::lenient_i64")]
    pub hasheous_id: Option<i64>,
    #[serde(deserialize_with = "crate::de::lenient_i64")]
    pub tgdb_id: Option<i64>,
    #[serde(deserialize_with = "crate::de::lenient_i64")]
    pub hltb_id: Option<i64>,
    #[serde(deserialize_with = "crate::de::lenient_i64")]
    pub steam_id: Option<i64>,
    #[serde(deserialize_with = "crate::de::lenient_string")]
    pub flashpoint_id: Option<String>,
    #[serde(deserialize_with = "crate::de::lenient_string")]
    pub libretro_id: Option<String>,
}

/// One file of a ROM (`files[]`, present with `with_files=true`).
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RomFile {
    pub id: FileId,
    pub rom_id: GameId,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub file_name: String,
    /// Server folder of the file, such as `roms/psx/Twin Discs (USA)`.
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub file_path: String,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub full_path: String,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub file_size_bytes: i64,
    #[serde(default = "default_true", deserialize_with = "nullable_true")]
    pub is_top_level: bool,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub missing_from_fs: bool,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub crc_hash: Option<String>,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub md5_hash: Option<String>,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub sha1_hash: Option<String>,
    /// The raw category (`game`, `dlc`, `manual`, …); see [`RomFile::kind`].
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub category: Option<String>,
    #[serde(default, with = "time::opt")]
    pub updated_at: Option<DateTime<Utc>>,
}

fn default_true() -> bool {
    true
}

fn nullable_true<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<bool, D::Error> {
    Ok(Option::<bool>::deserialize(d)?.unwrap_or(true))
}

impl RomFile {
    /// The category as `rd_model::FileCategory`. A missing category is
    /// `Some(FileCategory::None)` (treated like `game` for downloads); a
    /// category this version does not know is `None`.
    pub fn kind(&self) -> Option<FileCategory> {
        let Some(cat) = self.category.as_deref() else {
            return Some(FileCategory::None);
        };
        serde_json::from_value(Value::String(cat.to_owned())).ok()
    }

    /// True for files a default download takes: category `game` or none.
    pub fn is_game_content(&self) -> bool {
        matches!(self.kind(), Some(FileCategory::Game | FileCategory::None))
    }
}

/// The current user's data for a ROM (`rom_user`).
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct RomUser {
    /// `-1` (or missing) when the user has no record for this ROM yet.
    #[serde(deserialize_with = "crate::de::lenient_i64")]
    pub id: Option<i64>,
    #[serde(deserialize_with = "crate::de::lenient_i64")]
    pub rom_id: Option<i64>,
    #[serde(with = "time::opt")]
    pub last_played: Option<DateTime<Utc>>,
    #[serde(deserialize_with = "crate::de::nullable")]
    pub is_main_sibling: bool,
    #[serde(deserialize_with = "crate::de::nullable")]
    pub backlogged: bool,
    #[serde(deserialize_with = "crate::de::nullable")]
    pub now_playing: bool,
    #[serde(deserialize_with = "crate::de::nullable")]
    pub hidden: bool,
    /// 0–10, 0 means unrated.
    #[serde(deserialize_with = "crate::de::nullable")]
    pub rating: i64,
    /// 0–10.
    #[serde(deserialize_with = "crate::de::nullable")]
    pub difficulty: i64,
    /// 0–100.
    #[serde(deserialize_with = "crate::de::nullable")]
    pub completion: i64,
    #[serde(deserialize_with = "crate::de::lenient_enum")]
    pub status: Option<RomUserStatus>,
    #[serde(with = "time::opt")]
    pub updated_at: Option<DateTime<Utc>>,
}

impl RomUser {
    /// True when the server sent a placeholder (the user never touched this
    /// ROM). Its `updated_at` is then "now", not a real change time.
    pub fn is_placeholder(&self) -> bool {
        self.id.is_none_or(|id| id <= 0)
    }
}

/// A game's play status (`RomUserStatus`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RomUserStatus {
    Incomplete,
    Finished,
    #[serde(rename = "completed_100")]
    Completed100,
    Retired,
    NeverPlaying,
}

/// Another version of the same game (`sibling_roms[]`).
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SiblingRom {
    pub id: GameId,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub name: Option<String>,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub fs_name_no_tags: Option<String>,
}

/// A ROM, as list endpoints (`SimpleRomSchema`) and the detail endpoint return it.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Rom {
    pub id: GameId,
    pub platform_id: PlatformId,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub platform_slug: String,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub platform_fs_slug: String,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub platform_display_name: Option<String>,

    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub name: Option<String>,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub name_sort_key: Option<String>,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub slug: Option<String>,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub summary: Option<String>,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub alternative_names: Vec<String>,

    /// File or folder name on the server.
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub fs_name: String,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub fs_name_no_tags: String,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub fs_name_no_ext: String,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub fs_extension: String,
    /// Server folder holding the ROM, such as `roms/psx`.
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub fs_path: String,
    /// Server path of the ROM file or folder.
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub full_path: String,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub fs_size_bytes: i64,

    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub metadatum: RomMetadatum,
    #[serde(flatten)]
    pub provider_ids: ProviderIds,
    #[serde(default, deserialize_with = "crate::de::lenient_i64")]
    pub ra_id: Option<i64>,

    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub regions: Vec<String>,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub languages: Vec<String>,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub tags: Vec<String>,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub revision: Option<String>,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub version: Option<String>,

    /// Server path of the small cover (`/assets/romm/resources/…?ts=…`).
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub path_cover_small: Option<String>,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub path_cover_large: Option<String>,
    /// The provider's original cover URL (fallback).
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub url_cover: Option<String>,
    /// Server paths of screenshots.
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub merged_screenshots: Vec<String>,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub path_video: Option<String>,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub youtube_video_id: Option<String>,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub has_manual: bool,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub path_manual: Option<String>,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub url_manual: Option<String>,

    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub crc_hash: Option<String>,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub md5_hash: Option<String>,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub sha1_hash: Option<String>,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub ra_hash: Option<String>,
    /// Platform-native id from sigil (for example a Switch title id).
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub title_id: Option<String>,
    /// The on-disk name emulators give this game's saves, from sigil.
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub save_target: Option<String>,

    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub has_simple_single_file: bool,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub has_nested_single_file: bool,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub has_multiple_files: bool,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub missing_from_fs: bool,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub is_identified: bool,

    /// Present when requested with `with_files=true` (and on the detail endpoint).
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub files: Vec<RomFile>,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub sibling_roms: Vec<SiblingRom>,
    #[serde(default)]
    pub rom_user: Option<RomUser>,

    #[serde(default, with = "time::opt")]
    pub created_at: Option<DateTime<Utc>>,
    #[serde(default, with = "time::opt")]
    pub updated_at: Option<DateTime<Utc>>,
}

impl Rom {
    /// The name to show: the matched name, else the file name without tags.
    pub fn display_name(&self) -> &str {
        self.name
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or(&self.fs_name_no_tags)
    }

    /// The sort key, lower-case (falls back to the display name).
    pub fn sort_name(&self) -> String {
        self.name_sort_key
            .clone()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| self.display_name().to_lowercase())
    }

    /// A file's path relative to the game's own folder: for a multi-file game
    /// `Disc 1/game.bin` keeps its sub-folder; for a single file it is the
    /// file name. Use it to lay files out under
    /// `<root>/<fs_slug>/<fs_name_no_ext>/…` (design 02 §2.5).
    pub fn file_rel_path(&self, file: &RomFile) -> String {
        let base = format!("{}/", self.full_path.trim_end_matches('/'));
        let full = if file.full_path.is_empty() {
            format!(
                "{}/{}",
                file.file_path.trim_end_matches('/'),
                file.file_name
            )
        } else {
            file.full_path.clone()
        };
        match full.strip_prefix(&base) {
            Some(rel) if !rel.is_empty() => rel.to_owned(),
            _ => file.file_name.clone(),
        }
    }
}

/// The detail of one ROM (`GET /api/roms/{id}`): the typed ROM, the user's
/// saves and states, and the full JSON for the `game_detail_cache` table.
#[derive(Debug, Clone)]
pub struct RomDetail {
    pub rom: Rom,
    pub user_saves: Vec<Save>,
    pub user_states: Vec<State>,
    /// The whole response as sent by the server.
    pub raw: Value,
}

/// The ordered ids of every ROM matching a filter (`with_rom_id_index=true`).
#[derive(Debug, Clone, Default)]
pub struct RomIdIndex {
    pub ids: Vec<GameId>,
    pub total: Option<i64>,
}

/// One page of ROMs.
#[derive(Debug, Clone, Default)]
pub struct RomPage {
    pub items: Vec<Rom>,
    pub total: Option<i64>,
    pub offset: i64,
    pub limit: i64,
}

#[derive(Deserialize)]
struct RawRomPage {
    #[serde(default, deserialize_with = "crate::de::nullable")]
    items: Vec<Rom>,
    #[serde(default, deserialize_with = "crate::de::lenient_i64")]
    total: Option<i64>,
    #[serde(default, deserialize_with = "crate::de::lenient_i64")]
    offset: Option<i64>,
    #[serde(default, deserialize_with = "crate::de::lenient_i64")]
    limit: Option<i64>,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    rom_id_index: Vec<GameId>,
}

/// Sort direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortDir {
    #[default]
    Asc,
    Desc,
}

impl SortDir {
    fn as_str(self) -> &'static str {
        match self {
            Self::Asc => "asc",
            Self::Desc => "desc",
        }
    }
}

/// Which ROMs a list call covers.
#[derive(Debug, Clone, Default)]
pub struct RomFilter {
    /// Only these platforms (none = all).
    pub platform_ids: Vec<PlatformId>,
    pub collection_id: Option<CollectionId>,
    pub smart_collection_id: Option<CollectionId>,
    /// Only ROMs whose `updated_at` is after this (server time).
    pub updated_after: Option<DateTime<Utc>>,
    pub search_term: Option<String>,
    /// Only favourites (`true`) or non-favourites (`false`).
    pub favorite: Option<bool>,
    /// Only ROMs the user has played (`true`).
    pub last_played: Option<bool>,
    /// Sort field: a ROM column (`name`, `id`, `updated_at`, …) or a per-user
    /// one (`last_played`, `rating`). Empty means the server's default (name).
    pub order_by: Option<String>,
    pub order_dir: SortDir,
}

impl RomFilter {
    /// Every ROM on one platform.
    pub fn platform(id: PlatformId) -> Self {
        Self {
            platform_ids: vec![id],
            ..Self::default()
        }
    }

    fn apply(&self, q: &mut Query) {
        q.many("platform_ids", self.platform_ids.iter().map(|p| p.0));
        q.opt("collection_id", self.collection_id.map(|c| c.0));
        q.opt("smart_collection_id", self.smart_collection_id.map(|c| c.0));
        q.opt(
            "updated_after",
            self.updated_after.as_ref().map(time::format_query),
        );
        q.opt("search_term", self.search_term.as_deref());
        q.opt("favorite", self.favorite);
        q.opt("last_played", self.last_played);
        if let Some(order) = self.order_by.as_deref().filter(|o| !o.is_empty()) {
            q.push("order_by", order);
            q.push("order_dir", self.order_dir.as_str());
        }
    }
}

/// A regular or smart collection.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Collection {
    pub id: CollectionId,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub name: String,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub description: Option<String>,
    /// Member ROM ids (for smart collections, the cached result).
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub rom_ids: Vec<GameId>,
    #[serde(default, deserialize_with = "crate::de::lenient_i64")]
    pub rom_count: Option<i64>,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub is_public: bool,
    /// The favourites collection.
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub is_favorite: bool,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub is_smart: bool,
    #[serde(default, deserialize_with = "crate::de::lenient_i64")]
    pub user_id: Option<i64>,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub owner_username: Option<String>,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub path_cover_small: Option<String>,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub path_cover_large: Option<String>,
    /// Smart collections: the saved filter.
    #[serde(default)]
    pub filter_criteria: Option<Value>,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub filter_summary: Option<String>,
    #[serde(default, with = "time::opt")]
    pub created_at: Option<DateTime<Utc>>,
    #[serde(default, with = "time::opt")]
    pub updated_at: Option<DateTime<Utc>>,
}

impl Collection {
    /// The owner's user id.
    pub fn owner_id(&self) -> Option<UserId> {
        self.user_id.map(UserId)
    }
}

/// A firmware (BIOS) file.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Firmware {
    pub id: FirmwareId,
    pub platform_id: PlatformId,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub file_name: String,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub file_path: String,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub file_size_bytes: i64,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub is_verified: bool,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub crc_hash: Option<String>,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub md5_hash: Option<String>,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub sha1_hash: Option<String>,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub missing_from_fs: bool,
    #[serde(default, with = "time::opt")]
    pub updated_at: Option<DateTime<Utc>>,
}

/// A partial update of the user's data for a ROM (`PUT /api/roms/{id}/props`).
/// Only the fields that are set are sent, so two devices editing different
/// fields do not overwrite each other.
#[derive(Debug, Clone, Default, Serialize)]
pub struct RomUserPatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backlogged: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub now_playing: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hidden: Option<bool>,
    /// 0–10.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rating: Option<u8>,
    /// 0–10.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub difficulty: Option<u8>,
    /// 0–100.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub completion: Option<u8>,
    /// `Tri::Null` clears the status.
    #[serde(skip_serializing_if = "Tri::is_omitted")]
    pub status: Tri<RomUserStatus>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_main_sibling: Option<bool>,
    /// Set `last_played` to the server's "now".
    #[serde(skip)]
    pub mark_played_now: bool,
    /// Clear `last_played`.
    #[serde(skip)]
    pub clear_last_played: bool,
}

/// A new regular collection.
#[derive(Debug, Clone, Default)]
pub struct NewCollection {
    pub name: String,
    pub description: String,
    pub is_public: bool,
    /// Create the favourites collection.
    pub is_favorite: bool,
}

fn list_flags(q: &mut Query) {
    q.flag("with_char_index", false);
    q.flag("with_filter_values", false);
}

impl RommClient {
    /// `GET /api/platforms`, optionally only those updated after a server
    /// time. Includes empty platforms (`rom_count == 0`); the UI hides them.
    pub async fn platforms(&self, updated_after: Option<DateTime<Utc>>) -> Result<Vec<Platform>> {
        let mut q = Query::new();
        q.opt(
            "updated_after",
            updated_after.as_ref().map(time::format_query),
        );
        let rb = self.get(self.api(&["platforms"])).query(q.as_slice());
        self.call_json(rb, "platforms").await
    }

    /// `GET /api/platforms/identifiers`: every visible platform id.
    pub async fn platform_identifiers(&self) -> Result<Vec<PlatformId>> {
        let rb = self.get(self.api(&["platforms", "identifiers"]));
        self.call_json(rb, "platform identifiers").await
    }

    /// `GET /api/roms/identifiers`: every visible ROM id (for removal detection).
    pub async fn rom_identifiers(&self) -> Result<Vec<GameId>> {
        let rb = self.get(self.api(&["roms", "identifiers"]));
        self.call_json(rb, "rom identifiers").await
    }

    /// `GET /api/collections/identifiers`.
    pub async fn collection_identifiers(&self) -> Result<Vec<CollectionId>> {
        let rb = self.get(self.api(&["collections", "identifiers"]));
        self.call_json(rb, "collection identifiers").await
    }

    /// `GET /api/collections/smart/identifiers`.
    pub async fn smart_collection_identifiers(&self) -> Result<Vec<CollectionId>> {
        let rb = self.get(self.api(&["collections", "smart", "identifiers"]));
        self.call_json(rb, "smart collection identifiers").await
    }

    /// `GET /api/firmware/identifiers`.
    pub async fn firmware_identifiers(&self) -> Result<Vec<FirmwareId>> {
        let rb = self.get(self.api(&["firmware", "identifiers"]));
        self.call_json(rb, "firmware identifiers").await
    }

    /// The ordered ids of every ROM matching `filter`
    /// (`with_rom_id_index=true&limit=1`). Snapshot this, then hydrate with
    /// [`RommClient::roms_by_ids`]; offset paging shifts while the library changes.
    pub async fn rom_id_index(&self, filter: &RomFilter) -> Result<RomIdIndex> {
        let mut q = Query::new();
        filter.apply(&mut q);
        q.flag("with_rom_id_index", true);
        q.push("limit", 1);
        q.flag("with_files", false);
        q.flag("with_provider_metadata", false);
        list_flags(&mut q);
        let rb = self.get(self.api(&["roms"])).query(q.as_slice());
        let page: RawRomPage = self.call_json(rb, "rom id index").await?;
        Ok(RomIdIndex {
            total: page.total.or(Some(page.rom_id_index.len() as i64)),
            ids: page.rom_id_index,
        })
    }

    /// One page of ROMs (`offset`/`limit`, `limit` ≤ 10,000), without the
    /// id index. Works on every version. `with_files` adds `files[]`.
    pub async fn roms_page(
        &self,
        filter: &RomFilter,
        offset: u64,
        limit: u64,
        with_files: bool,
    ) -> Result<RomPage> {
        let mut q = Query::new();
        filter.apply(&mut q);
        q.push("offset", offset)
            .push("limit", limit.clamp(1, 10_000));
        q.flag("with_rom_id_index", false);
        q.flag("with_files", with_files);
        q.flag("with_provider_metadata", false);
        list_flags(&mut q);
        let rb = self.get(self.api(&["roms"])).query(q.as_slice());
        let page: RawRomPage = self.call_json(rb, "roms").await?;
        Ok(RomPage {
            total: page.total,
            offset: page.offset.unwrap_or(offset as i64),
            limit: page.limit.unwrap_or(limit as i64),
            items: page.items,
        })
    }

    /// Hydrate up to 500 ROMs by id, with files and without provider
    /// metadata, in the order asked. Ids that no longer exist or are hidden
    /// are left out.
    ///
    /// On RomM 5.5 (beta.1+) this is one `GET /api/roms?rom_ids=…`. RomM 5.4
    /// ignores `rom_ids`, so there it falls back to `GET /api/roms/{id}/simple`
    /// per id (4 at a time). For bulk work on 5.4 prefer
    /// [`RommClient::fetch_roms`], which pages instead.
    pub async fn roms_by_ids(&self, ids: &[GameId]) -> Result<Vec<Rom>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        if ids.len() > MAX_ROM_IDS_PER_REQUEST {
            return Err(RommError::InvalidInput(format!(
                "at most {MAX_ROM_IDS_PER_REQUEST} ROM ids per request, got {}",
                ids.len()
            )));
        }
        let info = self.server_info().await?;
        if info.supports_rom_ids_filter() {
            // A reverse proxy with a small request-line buffer may answer 414
            // to 500 ids: split the batch until it fits.
            let mut out = Vec::with_capacity(ids.len());
            let mut pending: Vec<&[GameId]> = vec![ids];
            while let Some(chunk) = pending.pop() {
                match self.roms_by_ids_request(chunk).await {
                    Ok(Some(roms)) => out.extend(roms),
                    Ok(None) => {
                        tracing::warn!("server ignored rom_ids; hydrating one by one");
                        return self.roms_one_by_one(ids).await;
                    }
                    Err(RommError::BadRequest { status: 414, .. }) if chunk.len() > 1 => {
                        let (a, b) = chunk.split_at(chunk.len() / 2);
                        pending.push(b);
                        pending.push(a);
                    }
                    Err(e) => return Err(e),
                }
            }
            return Ok(out);
        }
        self.roms_one_by_one(ids).await
    }

    /// One `rom_ids` request; `None` when the server ignored the filter.
    async fn roms_by_ids_request(&self, ids: &[GameId]) -> Result<Option<Vec<Rom>>> {
        let mut q = Query::new();
        q.many("rom_ids", ids.iter().map(|i| i.0));
        q.flag("with_files", true);
        q.flag("with_provider_metadata", false);
        q.flag("with_rom_id_index", false);
        q.flag("with_total", false);
        q.push("limit", ids.len());
        list_flags(&mut q);
        let rb = self.get(self.api(&["roms"])).query(q.as_slice());
        let page: RawRomPage = self.call_json(rb, "roms by id").await?;
        let wanted: HashSet<GameId> = ids.iter().copied().collect();
        Ok(page
            .items
            .iter()
            .all(|r| wanted.contains(&r.id))
            .then_some(page.items))
    }

    async fn roms_one_by_one(&self, ids: &[GameId]) -> Result<Vec<Rom>> {
        let results: Vec<Result<Rom>> = futures::stream::iter(ids.iter().copied())
            .map(|id| self.rom_simple(id))
            .buffered(self.config().max_concurrent_requests.max(1))
            .collect()
            .await;
        let mut out = Vec::with_capacity(results.len());
        for r in results {
            match r {
                Ok(rom) => out.push(rom),
                Err(RommError::NotFound { .. }) => {}
                Err(e) => return Err(e),
            }
        }
        Ok(out)
    }

    /// `GET /api/roms/{id}/simple`: one ROM with its files, without the
    /// per-user asset lists.
    pub async fn rom_simple(&self, id: GameId) -> Result<Rom> {
        let rb = self.get(self.api(&["roms", &id.to_string(), "simple"]));
        self.call_json(rb, "rom").await
    }

    /// `GET /api/roms/{id}`: everything about one ROM, for the game page.
    pub async fn rom_detail(&self, id: GameId) -> Result<RomDetail> {
        let rb = self.get(self.api(&["roms", &id.to_string()]));
        let raw_resp = self.call_raw(rb).await?.ok()?;
        let raw: Value = decode_json(&raw_resp.body, "rom detail")?;
        let rom: Rom =
            serde_json::from_value(raw.clone()).map_err(|e| RommError::decode("rom detail", e))?;
        let list = |key: &str| raw.get(key).cloned().unwrap_or(Value::Null);
        let user_saves: Vec<Save> = serde_json::from_value::<Option<Vec<Save>>>(list("user_saves"))
            .map_err(|e| RommError::decode("rom detail saves", e))?
            .unwrap_or_default();
        let user_states: Vec<State> =
            serde_json::from_value::<Option<Vec<State>>>(list("user_states"))
                .map_err(|e| RommError::decode("rom detail states", e))?
                .unwrap_or_default();
        Ok(RomDetail {
            rom,
            user_saves,
            user_states,
            raw,
        })
    }

    /// The user's most recently played ROMs, newest first
    /// (`order_by=last_played&order_dir=desc`). Per-user data does not bump
    /// a ROM's `updated_at`, so refresh it with this (design 02 §2.4).
    pub async fn recently_played(&self, limit: u64) -> Result<Vec<Rom>> {
        let filter = RomFilter {
            last_played: Some(true),
            order_by: Some("last_played".into()),
            order_dir: SortDir::Desc,
            ..RomFilter::default()
        };
        let mut q = Query::new();
        filter.apply(&mut q);
        q.push("limit", limit.clamp(1, 10_000));
        q.flag("with_rom_id_index", false);
        q.flag("with_total", false);
        q.flag("with_files", false);
        q.flag("with_provider_metadata", false);
        list_flags(&mut q);
        let rb = self.get(self.api(&["roms"])).query(q.as_slice());
        let page: RawRomPage = self.call_json(rb, "recently played").await?;
        Ok(page.items)
    }

    /// Fetch every ROM matching `filter` in batches, the safe way for the
    /// running server version: an id snapshot plus `rom_ids` hydration on
    /// 5.5, stable paging by id plus a per-id catch-up on 5.4.
    pub fn fetch_roms(&self, filter: RomFilter) -> RomFetcher {
        RomFetcher {
            client: self.clone(),
            filter,
            state: FetchState::Start,
            index: Vec::new(),
            seen: HashSet::new(),
            batch_size: MAX_ROM_IDS_PER_REQUEST,
        }
    }

    /// `PUT /api/roms/{id}/props`: change the user's data for a ROM. Last
    /// write wins on the server; only the fields set in `patch` are sent.
    pub async fn update_rom_user(&self, id: GameId, patch: &RomUserPatch) -> Result<RomUser> {
        let mut q = Query::new();
        if patch.mark_played_now {
            q.flag("update_last_played", true);
        }
        if patch.clear_last_played {
            q.flag("remove_last_played", true);
        }
        let rb = self
            .put(self.api(&["roms", &id.to_string(), "props"]))
            .query(q.as_slice())
            .json(patch);
        self.call_json(rb, "rom user").await
    }

    /// `GET /api/collections`: the user's regular collections plus other
    /// users' public ones.
    pub async fn collections(
        &self,
        updated_after: Option<DateTime<Utc>>,
    ) -> Result<Vec<Collection>> {
        let mut q = Query::new();
        q.opt(
            "updated_after",
            updated_after.as_ref().map(time::format_query),
        );
        let rb = self.get(self.api(&["collections"])).query(q.as_slice());
        self.call_json(rb, "collections").await
    }

    /// `GET /api/collections/smart`.
    pub async fn smart_collections(
        &self,
        updated_after: Option<DateTime<Utc>>,
    ) -> Result<Vec<Collection>> {
        let mut q = Query::new();
        q.opt(
            "updated_after",
            updated_after.as_ref().map(time::format_query),
        );
        let rb = self
            .get(self.api(&["collections", "smart"]))
            .query(q.as_slice());
        let mut list: Vec<Collection> = self.call_json(rb, "smart collections").await?;
        for c in &mut list {
            c.is_smart = true;
        }
        Ok(list)
    }

    /// `POST /api/collections`: create a regular collection (or, with
    /// `is_favorite`, the favourites collection).
    pub async fn create_collection(&self, new: &NewCollection) -> Result<Collection> {
        let mut q = Query::new();
        q.flag("is_public", new.is_public);
        if new.is_favorite {
            q.flag("is_favorite", true);
        }
        let form = reqwest::multipart::Form::new()
            .text("name", new.name.clone())
            .text("description", new.description.clone());
        let rb = self
            .post(self.api(&["collections"]))
            .query(q.as_slice())
            .multipart(form);
        self.call_json(rb, "collection").await
    }

    /// `POST /api/collections/{id}/roms`: add ROMs to a collection.
    pub async fn add_roms_to_collection(
        &self,
        id: CollectionId,
        roms: &[GameId],
    ) -> Result<Collection> {
        let rb = self
            .post(self.api(&["collections", &id.to_string(), "roms"]))
            .json(&json!({ "rom_ids": roms }));
        self.call_json(rb, "collection").await
    }

    /// `DELETE /api/collections/{id}/roms`: remove ROMs from a collection.
    pub async fn remove_roms_from_collection(
        &self,
        id: CollectionId,
        roms: &[GameId],
    ) -> Result<Collection> {
        let rb = self
            .delete(self.api(&["collections", &id.to_string(), "roms"]))
            .json(&json!({ "rom_ids": roms }));
        self.call_json(rb, "collection").await
    }

    /// `DELETE /api/collections/{id}`.
    pub async fn delete_collection(&self, id: CollectionId) -> Result<()> {
        let rb = self.delete(self.api(&["collections", &id.to_string()]));
        self.call_empty(rb).await
    }

    /// `GET /api/firmware`, optionally for one platform. It has no
    /// `updated_after`; the list is small.
    pub async fn firmware(&self, platform_id: Option<PlatformId>) -> Result<Vec<Firmware>> {
        let mut q = Query::new();
        q.opt("platform_id", platform_id.map(|p| p.0));
        let rb = self.get(self.api(&["firmware"])).query(q.as_slice());
        self.call_json(rb, "firmware").await
    }
}

enum FetchState {
    Start,
    ById { next: usize },
    Paged { offset: u64 },
    CatchUp,
    Done,
}

/// Pulls a filter's ROMs batch by batch (see [`RommClient::fetch_roms`]).
pub struct RomFetcher {
    client: RommClient,
    filter: RomFilter,
    state: FetchState,
    index: Vec<GameId>,
    seen: HashSet<GameId>,
    batch_size: usize,
}

impl RomFetcher {
    /// The id snapshot, in the filter's order. Empty until the first batch.
    pub fn index(&self) -> &[GameId] {
        &self.index
    }

    /// How many ROMs the snapshot holds (known after the first batch).
    pub fn total(&self) -> Option<usize> {
        match self.state {
            FetchState::Start => None,
            _ => Some(self.index.len()),
        }
    }

    /// ROMs delivered so far.
    pub fn fetched(&self) -> usize {
        self.seen.len()
    }

    /// The next batch, or `None` when done. Each ROM is delivered once.
    pub async fn next_batch(&mut self) -> Result<Option<Vec<Rom>>> {
        loop {
            match self.state {
                FetchState::Start => {
                    let info = self.client.server_info().await?;
                    self.index = self.client.rom_id_index(&self.filter).await?.ids;
                    self.state = if info.supports_rom_ids_filter() {
                        FetchState::ById { next: 0 }
                    } else {
                        FetchState::Paged { offset: 0 }
                    };
                    if self.index.is_empty() {
                        self.state = FetchState::Done;
                    }
                }
                FetchState::ById { next } => {
                    if next >= self.index.len() {
                        self.state = FetchState::Done;
                        continue;
                    }
                    let end = (next + self.batch_size).min(self.index.len());
                    let roms = self.client.roms_by_ids(&self.index[next..end]).await?;
                    self.state = FetchState::ById { next: end };
                    let fresh = self.keep_fresh(roms);
                    if !fresh.is_empty() {
                        return Ok(Some(fresh));
                    }
                }
                FetchState::Paged { offset } => {
                    // Ordered by id, new ROMs land at the end, so pages stay stable
                    // while the library grows; deletions are caught up below.
                    let filter = RomFilter {
                        order_by: Some("id".into()),
                        order_dir: SortDir::Asc,
                        ..self.filter.clone()
                    };
                    let limit = self.batch_size as u64;
                    let page = self.client.roms_page(&filter, offset, limit, true).await?;
                    let got = page.items.len() as u64;
                    self.state = if got < limit {
                        FetchState::CatchUp
                    } else {
                        FetchState::Paged {
                            offset: offset + got,
                        }
                    };
                    let wanted: HashSet<GameId> = self.index.iter().copied().collect();
                    let items = page
                        .items
                        .into_iter()
                        .filter(|r| wanted.contains(&r.id))
                        .collect();
                    let fresh = self.keep_fresh(items);
                    if !fresh.is_empty() {
                        return Ok(Some(fresh));
                    }
                }
                FetchState::CatchUp => {
                    self.state = FetchState::Done;
                    let missing: Vec<GameId> = self
                        .index
                        .iter()
                        .copied()
                        .filter(|id| !self.seen.contains(id))
                        .collect();
                    if missing.is_empty() {
                        continue;
                    }
                    let mut all = Vec::new();
                    for chunk in missing.chunks(self.batch_size) {
                        all.extend(self.client.roms_by_ids(chunk).await?);
                    }
                    let fresh = self.keep_fresh(all);
                    if !fresh.is_empty() {
                        return Ok(Some(fresh));
                    }
                }
                FetchState::Done => return Ok(None),
            }
        }
    }

    /// Drain every batch into one list.
    pub async fn collect_all(mut self) -> Result<Vec<Rom>> {
        let mut all = Vec::new();
        while let Some(batch) = self.next_batch().await? {
            all.extend(batch);
        }
        Ok(all)
    }

    fn keep_fresh(&mut self, roms: Vec<Rom>) -> Vec<Rom> {
        roms.into_iter()
            .filter(|r| self.seen.insert(r.id))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_paths_follow_the_game_folder() {
        let rom: Rom = serde_json::from_value(json!({
            "id": 10, "platform_id": 6, "full_path": "roms/psx/Twin Discs (USA)", "fs_name": "Twin Discs (USA)"
        }))
        .unwrap();
        let file = |full: &str, name: &str| RomFile {
            id: FileId(1),
            rom_id: GameId(10),
            file_name: name.into(),
            file_path: String::new(),
            full_path: full.into(),
            file_size_bytes: 0,
            is_top_level: true,
            missing_from_fs: false,
            crc_hash: None,
            md5_hash: None,
            sha1_hash: None,
            category: None,
            updated_at: None,
        };
        assert_eq!(
            rom.file_rel_path(&file("roms/psx/Twin Discs (USA)/d1.bin", "d1.bin")),
            "d1.bin"
        );
        assert_eq!(
            rom.file_rel_path(&file("roms/psx/Twin Discs (USA)/Disc 2/d2.bin", "d2.bin")),
            "Disc 2/d2.bin"
        );
        let single: Rom = serde_json::from_value(json!({
            "id": 1, "platform_id": 1, "full_path": "roms/gb/Pocket Farm (USA).gb"
        }))
        .unwrap();
        assert_eq!(
            single.file_rel_path(&file(
                "roms/gb/Pocket Farm (USA).gb",
                "Pocket Farm (USA).gb"
            )),
            "Pocket Farm (USA).gb"
        );
    }

    #[test]
    fn file_categories() {
        let mut f: RomFile =
            serde_json::from_value(json!({"id": 1, "rom_id": 2, "category": null})).unwrap();
        assert_eq!(f.kind(), Some(FileCategory::None));
        assert!(f.is_game_content() && f.is_top_level);
        f.category = Some("dlc".into());
        assert_eq!(f.kind(), Some(FileCategory::Dlc));
        assert!(!f.is_game_content());
        f.category = Some("future-thing".into());
        assert_eq!(f.kind(), None);
    }

    #[test]
    fn patch_sends_only_changed_fields() {
        let patch = RomUserPatch {
            rating: Some(8),
            status: Tri::Null,
            mark_played_now: true,
            ..RomUserPatch::default()
        };
        assert_eq!(
            serde_json::to_value(&patch).unwrap(),
            json!({"rating": 8, "status": null})
        );
        let patch = RomUserPatch {
            status: Tri::Value(RomUserStatus::Completed100),
            ..RomUserPatch::default()
        };
        assert_eq!(
            serde_json::to_value(&patch).unwrap(),
            json!({"status": "completed_100"})
        );
    }

    #[test]
    fn placeholder_rom_user() {
        let u: RomUser =
            serde_json::from_value(json!({"id": -1, "status": "brand_new", "rating": null}))
                .unwrap();
        assert!(u.is_placeholder());
        assert_eq!(u.status, None);
        assert_eq!(u.rating, 0);
    }
}

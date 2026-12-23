use serde::{Deserialize, Serialize};

// Everything here is plain data (`serde`-only, no foreign types) so it can cross
// the FFI boundary, be cached as JSON, and later be produced inside WASM.

/// Declarative description of what a plugin can do. The host uses it to hide UI
/// affordances instead of discovering missing features through runtime errors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Capability {
    Home,
    Search,
    Detail,
    Episodes,
    Seasons,
    ResolveStream,
    DubTrack,
    Recommendations,
}

#[derive(Default, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceMeta {
    /// Stable identifier, e.g. `"asup"`.
    pub id: String,
    pub name: String,
    pub version: String,
    pub homepage: String,
    pub capabilities: Vec<Capability>,
    /// Optional square/portrait icon url for the source picker.
    pub icon: Option<String>,
    /// Short description of the source and its catalogue.
    pub description: Option<String>,
    /// Primary content language (BCP-47 tag, e.g. `"vi"`).
    pub language: Option<String>,
    /// Whether the source primarily hosts adult content.
    pub nsfw: Option<bool>,
}

/// The publishing status of a series, mirroring the source-independent model
/// used by modern plugin SDKs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AnimeStatus {
    Unknown,
    Ongoing,
    Completed,
    Cancelled,
    Hiatus,
}

/// Content suitability hint for parental controls and UI badges.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ContentRating {
    Unknown,
    Safe,
    Suggestive,
    Nsfw,
}

/// An arbitrary source-defined extra key/value pair.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyValue {
    pub key: String,
    pub value: String,
}

/// A millisecond time range, used for intro/outro skip markers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimeRange {
    pub start_ms: i64,
    pub end_ms: i64,
}

/// One subtitle/caption track attached to a stream.
#[derive(Default, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubtitleInfo {
    pub url: String,
    /// BCP-47 language code, e.g. `"vi"` or `"en"`.
    pub language: String,
    pub label: Option<String>,
    /// Extra headers required to fetch this subtitle.
    pub headers: Vec<(String, String)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PagedRequest {
    /// 1-based page number.
    pub page: u32,
    pub per_page: u32,
}

impl Default for PagedRequest {
    fn default() -> Self {
        Self {
            page: 1,
            per_page: 24,
        }
    }
}

/// A poster/card as shown in any grid or carousel.
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MediaCard {
    /// Provider-relative id: we use the canonical post URL path.
    pub id: String,
    /// Absolute URL of the detail page.
    pub url: String,
    pub title: String,
    /// Raw/original title as printed by the source.
    pub original_title: Option<String>,
    /// Vietnamese title, when the source splits `Title VN -- Title EN`.
    pub title_vn: Option<String>,
    pub title_en: Option<String>,
    pub poster: Option<String>,
    /// Wide banner/backdrop art for hero banners and detail pages.
    pub backdrop: Option<String>,
    /// Short description shown on cards/hero banners.
    pub synopsis: Option<String>,
    /// Episode label from the source, e.g. `"Tập 06 Thuyết Minh"`.
    pub latest_episode: Option<String>,
    /// Short badges such as `["Thuyết Minh"]`.
    pub badges: Vec<String>,
    pub year: Option<u32>,
    /// Total number of episodes when the source reports it.
    pub episode_count: Option<u32>,
    /// Average user rating (0..10).
    pub rating: Option<f64>,
    /// Number of user ratings behind `rating`.
    pub rating_count: Option<u32>,
    /// Human-readable airing/status label from the source.
    pub status: Option<String>,
    /// Normalized publishing status.
    pub status_kind: Option<AnimeStatus>,
    /// Normalized content rating.
    pub content_rating: Option<ContentRating>,
    pub genres: Option<Vec<String>>,
    pub authors: Option<Vec<String>>,
    pub studio: Option<String>,
    pub country: Option<String>,
    /// Whether the source features this title on its home banner.
    pub is_featured: Option<bool>,
    /// View count when the source exposes it.
    pub views: Option<u64>,
    /// Next airing info, e.g. `"Tập 13 phát sóng 20:00 thứ 7"`.
    pub next_episode_air_info: Option<String>,
    /// Quality tag such as `"FHD"` / `"1080p"`.
    pub quality_tag: Option<String>,
    /// Seasons linked from this card/listing entry.
    pub seasons: Option<Vec<MediaSeason>>,
    /// Source-defined extras (JSON-friendly key/value strings).
    pub extra: Option<Vec<KeyValue>>,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HomeSection {
    pub id: String,
    pub title: String,
    pub subtitle: Option<String>,
    /// Layout hint (e.g. `"scroller"`, `"bigScroller"`, `"list"`); the host
    /// falls back to a poster row when absent.
    pub layout: Option<String>,
    pub items: Vec<MediaCard>,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HomeFeed {
    /// Optional page title reported by the source.
    pub title: Option<String>,
    /// Server timestamp when the feed was assembled.
    pub generated_at_ms: Option<i64>,
    pub sections: Vec<HomeSection>,
}

#[derive(Default, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchQuery {
    pub text: String,
    pub page: PagedRequest,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchPage {
    pub query: String,
    pub items: Vec<MediaCard>,
    pub has_more: bool,
}

/// Reference to a series, either a full URL or the provider id.
#[derive(Default, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaRef {
    pub id: String,
    pub url: String,
}

/// One real season/part of a series reported by the source.
///
/// Sources with a single flat episode list leave `MediaDetail::seasons` empty;
/// the UI then shows one implicit "full season" entry. Sources that publish
/// several seasons (or parts) return them here and answer
/// [`SourcePlugin::get_season_episodes`] for each returned `id`.
#[derive(Default, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaSeason {
    /// Provider-relative season id, passed back to season lookups and resolve.
    pub id: String,
    /// Display title, e.g. `"Phần 1"` or `"Mùa 2"`.
    pub title: String,
    /// Detail page URL for this season when it differs from the series page.
    pub url: String,
    /// Series id this season belongs to (for sources where seasons are
    /// separate pages with their own ids).
    pub anime_id: Option<String>,
    /// Cover/poster art for the season.
    pub cover: Option<String>,
    /// Short season synopsis.
    pub synopsis: Option<String>,
    /// Sort position within the series' season list.
    pub sort_index: Option<u32>,
    /// Number of episodes in this season when known.
    pub episode_count: Option<u32>,
}

impl MediaSeason {
    /// Media reference for fetching this season's own detail page.
    pub fn as_media_ref(&self, series: &MediaRef) -> MediaRef {
        if self.url.is_empty() || (self.id == series.id && self.url == series.url) {
            series.clone()
        } else {
            MediaRef {
                id: self.id.clone(),
                url: self.url.clone(),
            }
        }
    }
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MediaDetail {
    pub card: MediaCard,
    pub synopsis: Option<String>,
    pub genres: Vec<String>,
    pub country: Option<String>,
    pub year: Option<u32>,
    pub status: Option<String>,
    pub status_kind: Option<AnimeStatus>,
    pub director: Option<String>,
    pub cast: Vec<String>,
    pub authors: Option<Vec<String>>,
    pub studio: Option<String>,
    pub rating: Option<f64>,
    pub rating_count: Option<u32>,
    pub content_rating: Option<ContentRating>,
    pub is_featured: Option<bool>,
    pub views: Option<u64>,
    pub next_episode_air_info: Option<String>,
    pub quality_tag: Option<String>,
    pub release_date: Option<String>,
    pub duration_seconds: Option<i64>,
    pub trailer_url: Option<String>,
    pub original_title: Option<String>,
    pub episode_count: Option<u32>,
    pub backdrop: Option<String>,
    /// Real seasons reported by the source; empty for single-season sources.
    #[serde(default)]
    pub seasons: Vec<MediaSeason>,
    /// Server groups for the detail's initial season, each holding its own
    /// episode list.
    pub groups: Vec<ServerGroup>,
    /// Total number of episodes that actually have a stream.
    pub playable_episode_count: u32,
    /// Source-defined extras (JSON-friendly key/value strings).
    pub extra: Option<Vec<KeyValue>>,
}

impl MediaDetail {
    pub fn into_ref(&self) -> MediaRef {
        MediaRef {
            id: self.card.id.clone(),
            url: self.card.url.clone(),
        }
    }
}

/// One `{TT Thuyết Minh}(TS Ani-One)` block from the source: a dub/quality track
/// published by one upstream provider.
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ServerGroup {
    /// Stable group key within the season, when the source provides one.
    pub key: Option<String>,
    /// Human label, e.g. `"Thuyết Minh"`.
    pub label: String,
    /// Upstream provider label, e.g. `"Ani-One"`.
    pub provider: Option<String>,
    /// Quality tag for the whole group, e.g. `"1080p"`.
    pub quality: Option<String>,
    /// Language of the group's audio/subtitle track, e.g. `"vi"`.
    pub language: Option<String>,
    /// Whether this group is a dub/lồng tiếng/thuyết minh track.
    pub is_dub: Option<bool>,
    /// Sort position within the season's group list.
    pub sort_index: Option<u32>,
    pub episodes: Vec<Episode>,
}

impl ServerGroup {
    pub fn display_name(&self) -> String {
        match &self.provider {
            Some(p) if !p.is_empty() => format!("{} · {}", self.label, p),
            _ => self.label.clone(),
        }
    }
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Episode {
    /// Stable per-series episode key (`id`/slug) when available.
    pub key: Option<String>,
    /// Ordinal parsed from the source label (`01` → 1).
    pub index: u32,
    /// Label as printed, e.g. `"01"` or `"Trailer 1"`.
    pub label: String,
    /// Display episode number, e.g. `"1"`, `"12.5"` or `"HD"`.
    pub episode_number: Option<String>,
    pub title: Option<String>,
    /// Optional episode thumbnail image url.
    pub thumbnail: Option<String>,
    /// Quality label for the episode, e.g. `"1080p FHD"`.
    pub quality: Option<String>,
    /// Reference duration in seconds (the real duration still comes from the
    /// player stream).
    pub duration_seconds: Option<i64>,
    /// Link to the episode page on the source website.
    pub url: Option<String>,
    /// Language of the episode track/file.
    pub language: Option<String>,
    /// Upload timestamp in unix milliseconds, when known.
    pub date_uploaded_ms: Option<i64>,
    /// Whether the source locks this episode behind an account/paywall.
    pub locked: Option<bool>,
    pub sources: Vec<StreamSource>,
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StreamKind {
    /// Progressive file (`mp4`/`m4a`) that a native player can open directly.
    #[default]
    Direct,
    /// HLS manifest.
    Hls,
    /// YouTube video, identified by `video_id`; played via embedding/API mode.
    Youtube,
    /// Generic third-party embed page; played through WebView or opened externally.
    Embed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlaybackMode {
    Native,
    Youtube,
    External,
}

/// Audio track that carries dubbing and must be synchronised with the video.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DubTrack {
    pub url: String,
    /// Milliseconds the dub track must be shifted relative to the video.
    /// Positive means the dub starts later than the video.
    pub offset_ms: i64,
    pub mime: Option<String>,
    /// True when the source asks us to silence the video and keep only the dub.
    pub mute_video: bool,
}

/// A window where the source wants the video played faster so a fixed-length
/// dub track stays in sync (typical for introductory recaps).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SpeedSegment {
    pub start_ms: u64,
    pub end_ms: u64,
    pub rate: f32,
}

/// Extra instructions the source encodes next to an episode.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlaybackHint {
    /// Ranges the player should speed up (and restore afterwards).
    pub speed_segments: Vec<SpeedSegment>,
    /// Fallback rate for segments that do not declare their own.
    pub default_speed: f32,
}

impl Default for PlaybackHint {
    fn default() -> Self {
        Self {
            speed_segments: Vec::new(),
            default_speed: 1.0,
        }
    }
}

impl PlaybackHint {
    /// Playback rate that should apply to `position_ms`.
    pub fn rate_at(&self, position_ms: u64) -> f32 {
        self.speed_segments
            .iter()
            .find(|s| position_ms >= s.start_ms && position_ms < s.end_ms)
            .map(|s| s.rate)
            .unwrap_or(self.default_speed)
    }
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StreamSource {
    pub kind: StreamKind,
    pub url: String,
    /// Display name of the stream/server, e.g. `"YouTube"` or `"Ani-One"`.
    pub name: Option<String>,
    /// Quality label of the stream.
    pub quality: Option<String>,
    /// Language of this stream track.
    pub language: Option<String>,
    /// YouTube video id when `kind == Youtube`.
    pub video_id: Option<String>,
    pub referer: Option<String>,
    pub user_agent: Option<String>,
    /// Extra headers a native player must send.
    pub headers: Vec<(String, String)>,
    /// Whether `url` holds raw media content (e.g. an HLS playlist body)
    /// rather than a URL that still has to be fetched.
    pub is_content: Option<bool>,
    /// Subtitle/caption tracks attached to this stream.
    pub subtitles: Option<Vec<SubtitleInfo>>,
    /// Intro range on the progress bar, when the source reports one.
    pub intro: Option<TimeRange>,
    /// Outro/ending range on the progress bar, when the source reports one.
    pub outro: Option<TimeRange>,
    pub dub: Option<DubTrack>,
    /// Alternative dub URL the source marks as "ram audio"; used when `dub` fails.
    pub dub_fallback_url: Option<String>,
    pub hint: PlaybackHint,
}

impl StreamSource {
    pub fn mode(&self) -> PlaybackMode {
        match self.kind {
            StreamKind::Direct | StreamKind::Hls => PlaybackMode::Native,
            StreamKind::Youtube => PlaybackMode::Youtube,
            StreamKind::Embed => PlaybackMode::External,
        }
    }
}

#[derive(Default, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StreamRequest {
    pub media: MediaRef,
    /// Season the group/episode indexes refer to; `None` means the series page.
    #[serde(default)]
    pub season: Option<MediaSeason>,
    /// Index within the selected season's server groups.
    pub group_index: u32,
    /// Index within `ServerGroup::episodes`.
    pub episode_index: u32,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResolvedStream {
    pub episode_label: String,
    pub group_label: String,
    pub source: StreamSource,
    /// Other sources for the same episode, most-preferred first.
    pub alternatives: Vec<StreamSource>,
}

/// Payload for `get_season_episodes` across the wasm ABI.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SeasonEpisodesRequest {
    pub media: MediaRef,
    #[serde(default)]
    pub season: Option<MediaSeason>,
}

/// Payload for `get_recommendations` across the wasm ABI.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecommendationsRequest {
    pub media: MediaRef,
    pub limit: u32,
}

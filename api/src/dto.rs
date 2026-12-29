use serde::{Deserialize, Serialize};

// Everything here is plain data (`serde`-only, no foreign types) so it can cross
// the FFI boundary, be cached as JSON, and later be produced inside WASM.

#[derive(Default, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceMeta {
    /// Stable identifier, e.g. `"asup"`.
    pub id: String,
    pub name: String,
    pub version: String,
    pub homepage: String,
    /// Short description of the source and its catalogue.
    pub description: Option<String>,
    /// Content languages offered by the source (BCP-47 tags, e.g. `"vi"`).
    pub languages: Vec<String>,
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

/// An interactive metadata link used for filtering (genre, studio, author, ...).
///
/// Selecting a link in the app applies its [`FilterValue`]s to a search.
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CategoryLink {
    /// Display name of the link.
    pub name: String,
    /// Filters applied when the link is selected.
    #[serde(default)]
    pub filters: Vec<FilterValue>,
}

/// A configured filter value applied by the viewer and sent back to the
/// source on search.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FilterValue {
    /// A string from a text field.
    Text { id: String, value: String },
    /// A value from a sort filter.
    Sort {
        id: String,
        index: i32,
        ascending: bool,
    },
    /// A value from a check filter.
    Check { id: String, value: i32 },
    /// A value from a select filter.
    Select { id: String, value: String },
    /// Included/excluded values from a multi-select filter.
    MultiSelect {
        id: String,
        #[serde(default)]
        included: Vec<String>,
        #[serde(default)]
        excluded: Vec<String>,
    },
    /// A range filter value.
    Range {
        id: String,
        from: Option<f32>,
        to: Option<f32>,
    },
}

impl Default for FilterValue {
    fn default() -> Self {
        Self::Select {
            id: String::new(),
            value: String::new(),
        }
    }
}

/// The default value of a sort filter.
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SortFilterDefault {
    pub index: i32,
    pub ascending: bool,
}

/// The kind of a search filter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FilterKind {
    /// A text field.
    Text { placeholder: Option<String> },
    /// A list of sort options.
    Sort {
        #[serde(default = "default_true")]
        can_ascend: bool,
        #[serde(default)]
        options: Vec<String>,
        default: Option<SortFilterDefault>,
    },
    /// A checkbox (tristate when `can_exclude`).
    Check {
        name: Option<String>,
        #[serde(default)]
        can_exclude: bool,
        default: Option<bool>,
    },
    /// A single-choice select.
    Select {
        #[serde(default)]
        is_genre: bool,
        #[serde(default)]
        uses_tag_style: bool,
        #[serde(default)]
        options: Vec<String>,
        ids: Option<Vec<String>>,
        default: Option<String>,
    },
    /// A multiple-choice select.
    MultiSelect {
        #[serde(default)]
        is_genre: bool,
        #[serde(default)]
        can_exclude: bool,
        #[serde(default)]
        uses_tag_style: bool,
        #[serde(default)]
        options: Vec<String>,
        ids: Option<Vec<String>>,
        default_included: Option<Vec<String>>,
        default_excluded: Option<Vec<String>>,
    },
    /// A block of explanatory text.
    Note { text: String },
    /// A numeric range filter.
    Range {
        min: Option<f32>,
        max: Option<f32>,
        #[serde(default)]
        decimal: bool,
    },
}

fn default_true() -> bool {
    true
}

/// A search filter descriptor returned by `get_filters`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Filter {
    pub id: String,
    pub title: Option<String>,
    pub hide_from_header: Option<bool>,
    pub kind: FilterKind,
}

/// One additional title with an explicit, optional language tag.
///
/// `language` is a BCP-47 tag such as `"vi"`, `"en"`, `"ja"` or `"zh-Hans"`
/// when the source can identify it. Use `None` when the source does not know
/// the language; never infer it from the position or field name.
#[derive(Default, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalizedTitle {
    pub language: Option<String>,
    pub title: String,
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
    /// Additional titles with explicit language metadata (or `None` when
    /// the source does not know the language). Locale-agnostic by design.
    #[serde(default)]
    pub titles: Vec<LocalizedTitle>,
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
    /// Identifier of the source this entry belongs to, when the source knows.
    #[serde(default)]
    pub source_id: Option<String>,
    /// Release year as an interactive category link (e.g. filters for `2026`).
    #[serde(default)]
    pub release_year: Option<CategoryLink>,
    /// Genre links with their associated filters.
    #[serde(default)]
    pub genre_links: Option<Vec<CategoryLink>>,
    /// Author links with their associated filters.
    #[serde(default)]
    pub author_links: Option<Vec<CategoryLink>>,
    /// Studio link with its associated filters.
    #[serde(default)]
    pub studio_link: Option<CategoryLink>,
    /// Franchise/season link (the series this entry is a season of).
    #[serde(default)]
    pub season_of: Option<CategoryLink>,
    /// Country links with their associated filters.
    #[serde(default)]
    pub country_links: Option<Vec<CategoryLink>>,
    /// Episode list when the source already included it (e.g. home entries).
    #[serde(default)]
    pub episodes: Option<Vec<Episode>>,
}

/// How a [`Listing`] should be displayed.
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ListingKind {
    #[default]
    Default,
    List,
}

/// A named, filterable listing ("Mới nhất", "Phổ biến", ...).
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Listing {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub kind: ListingKind,
}

/// A link used inside home components. `kind` is `"url"`, `"listing"`,
/// `"anime"`, or `None` when the link has no action.
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HomeLink {
    pub title: String,
    pub subtitle: Option<String>,
    pub image_url: Option<String>,
    #[serde(default)]
    pub kind: Option<String>,
    pub url: Option<String>,
    pub listing: Option<Listing>,
    pub anime: Option<MediaCard>,
}

impl HomeLink {
    /// A link that opens an external url.
    pub fn url(title: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            kind: Some("url".into()),
            url: Some(url.into()),
            ..Default::default()
        }
    }

    /// A link that opens a dynamic listing.
    pub fn listing(title: impl Into<String>, listing: Listing) -> Self {
        Self {
            title: title.into(),
            kind: Some("listing".into()),
            listing: Some(listing),
            ..Default::default()
        }
    }

    /// A link that opens a series/anime card.
    pub fn anime(card: MediaCard) -> Self {
        let subtitle = card
            .authors
            .as_ref()
            .map(|authors| authors.join(", "))
            .filter(|authors| !authors.is_empty())
            .or_else(|| card.synopsis.clone());
        Self {
            title: card.title.clone(),
            subtitle,
            image_url: card.poster.clone().or_else(|| card.backdrop.clone()),
            kind: Some("anime".into()),
            anime: Some(card),
            ..Default::default()
        }
    }
}

/// A link to a filtered listing (an entry of the `Filters` component).
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FilterItem {
    pub title: String,
    pub values: Option<Vec<FilterValue>>,
}

/// A paired anime and episode (an entry of the `AnimeEpisodeList` component).
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnimeWithEpisode {
    pub anime: MediaCard,
    pub episode: Episode,
}

/// Component/layout hints used by [`HomeSection::layout`].
pub mod layout {
    pub const IMAGE_SCROLLER: &str = "image_scroller";
    pub const BIG_SCROLLER: &str = "big_scroller";
    pub const SCROLLER: &str = "scroller";
    pub const ANIME_LIST: &str = "anime_list";
    pub const ANIME_EPISODE_LIST: &str = "anime_episode_list";
    pub const FILTERS: &str = "filters";
    pub const LINKS: &str = "links";
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HomeSection {
    pub id: String,
    pub title: String,
    pub subtitle: Option<String>,
    /// Component kind/layout hint (`image_scroller`, `big_scroller`,
    /// `scroller`, `anime_list`, `anime_episode_list`, `filters`, `links`).
    /// The host falls back to a poster row when absent.
    pub layout: Option<String>,
    /// Cards for card-based components (and the classic `scroller` row).
    pub items: Vec<MediaCard>,
    /// Raw links for `image_scroller`, `scroller`, `anime_list` and `links`.
    #[serde(default)]
    pub links: Vec<HomeLink>,
    /// Recent-update entries for `anime_episode_list`.
    #[serde(default)]
    pub episodes: Vec<AnimeWithEpisode>,
    /// Filter chips for the `filters` component.
    #[serde(default)]
    pub filters: Vec<FilterItem>,
    /// Listing opened by the component's "see all" action.
    #[serde(default)]
    pub listing: Option<Listing>,
    /// Whether `anime_list` rows show rank numbers.
    #[serde(default)]
    pub ranking: bool,
    /// Page size for paged `anime_list` / `anime_episode_list` components.
    #[serde(default)]
    pub page_size: Option<u32>,
    /// Auto-scroll interval in seconds for scroller components.
    #[serde(default)]
    pub auto_scroll_interval: Option<f32>,
    /// Preferred image width for `image_scroller` cards (source pixels/dp).
    #[serde(default)]
    pub width: Option<i32>,
    /// Preferred image height for `image_scroller` cards.
    #[serde(default)]
    pub height: Option<i32>,
}

impl HomeSection {
    /// Classic horizontal poster row.
    pub fn scroller(
        id: impl Into<String>,
        title: impl Into<String>,
        items: Vec<MediaCard>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            layout: Some(layout::SCROLLER.into()),
            items,
            ..Default::default()
        }
    }

    /// Horizontal scroller of images/links.
    pub fn image_scroller(
        id: impl Into<String>,
        title: impl Into<String>,
        links: Vec<HomeLink>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            layout: Some(layout::IMAGE_SCROLLER.into()),
            links,
            ..Default::default()
        }
    }

    /// Large hero carousel.
    pub fn big_scroller(
        id: impl Into<String>,
        title: impl Into<String>,
        entries: Vec<MediaCard>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            layout: Some(layout::BIG_SCROLLER.into()),
            items: entries,
            ..Default::default()
        }
    }

    /// Ranked/plain anime list (vertical when `page_size` is `None`).
    pub fn anime_list(
        id: impl Into<String>,
        title: impl Into<String>,
        entries: Vec<MediaCard>,
        ranking: bool,
        page_size: Option<u32>,
    ) -> Self {
        let links = entries.iter().cloned().map(HomeLink::anime).collect();
        Self {
            id: id.into(),
            title: title.into(),
            layout: Some(layout::ANIME_LIST.into()),
            links,
            items: entries,
            ranking,
            page_size,
            ..Default::default()
        }
    }

    /// Recent updates: anime paired with their latest episode.
    pub fn anime_episode_list(
        id: impl Into<String>,
        title: impl Into<String>,
        entries: Vec<AnimeWithEpisode>,
        page_size: Option<u32>,
    ) -> Self {
        let items = entries
            .iter()
            .map(|entry| {
                let mut card = entry.anime.clone();
                if card.latest_episode.is_none() {
                    card.latest_episode = Some(display_episode_label(&entry.episode));
                }
                card
            })
            .collect();
        Self {
            id: id.into(),
            title: title.into(),
            layout: Some(layout::ANIME_EPISODE_LIST.into()),
            items,
            episodes: entries,
            page_size,
            ..Default::default()
        }
    }

    /// Horizontal filter chips.
    pub fn filters(
        id: impl Into<String>,
        title: impl Into<String>,
        filters: Vec<FilterItem>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            layout: Some(layout::FILTERS.into()),
            filters,
            ..Default::default()
        }
    }

    /// Vertical list of plain links.
    pub fn links(id: impl Into<String>, title: impl Into<String>, links: Vec<HomeLink>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            layout: Some(layout::LINKS.into()),
            links,
            ..Default::default()
        }
    }

    /// True when the section has nothing the UI can render.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
            && self.links.is_empty()
            && self.episodes.is_empty()
            && self.filters.is_empty()
    }
}

impl From<MediaCard> for HomeLink {
    fn from(card: MediaCard) -> Self {
        HomeLink::anime(card)
    }
}

fn display_episode_label(episode: &Episode) -> String {
    match episode.episode_number.as_deref() {
        Some(number) if !number.is_empty() => format!("Tập {number}"),
        _ => episode.label.clone(),
    }
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HomeFeed {
    /// Optional page title reported by the source.
    pub title: Option<String>,
    /// Server timestamp when the feed was assembled.
    pub generated_at_ms: Option<i64>,
    pub sections: Vec<HomeSection>,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchQuery {
    pub text: String,
    pub page: PagedRequest,
    /// Active filter values selected by the viewer.
    #[serde(default)]
    pub filters: Vec<FilterValue>,
}

/// Payload for `get_listing` across the wasm ABI.
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ListingRequest {
    pub listing: Listing,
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
/// [`SourcePlugin::get_update_detail`] with each season's media reference.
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

/// Payload for `get_update_detail` across the wasm ABI.
#[derive(Default, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateDetailRequest {
    pub media: MediaRef,
    /// Refresh the metadata fields of the detail page.
    pub update_details: bool,
    /// Refresh the server groups and episodes folded into the detail.
    pub update_episodes: bool,
}

/// Payload for `get_recommendations` across the wasm ABI.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecommendationsRequest {
    pub media: MediaRef,
    pub limit: u32,
}

/// Identity the source reports for the signed-in viewer (`get_user`).
///
/// Returned only when the source has a usable session; when nobody is signed in
/// the plugin answers `PluginError::AuthRequired` instead.
#[derive(Default, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserProfile {
    /// Display name shown in the plugin settings User section. Required.
    pub name: String,
    /// Avatar url or `data:` uri; optional, the UI falls back to a placeholder.
    #[serde(default)]
    pub avatar: Option<String>,
}

/// Payload for `check_permission` across the wasm ABI.
///
/// `action` is the operation name the host is about to run (`get_home`,
/// `search`, ...), so a plugin can gate them individually.
#[derive(Default, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PermissionRequest {
    pub action: String,
}

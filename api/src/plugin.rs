use crate::dto::*;
use crate::error::Result;

/// The single contract every media source implements.
///
/// Implementors must:
/// - hold no OS handles; all I/O goes through the injected [`crate::HttpTransport`];
/// - be cheap to construct and safe to share across threads;
/// - report failures as [`crate::PluginError`] instead of panicking.
pub trait SourcePlugin: Send + Sync {
    fn meta(&self) -> SourceMeta;

    /// Home page sections (curated rows, latest, etc.).
    fn get_home(&self) -> Result<HomeFeed>;

    fn search(&self, query: SearchQuery) -> Result<SearchPage>;

    /// Fetch the series detail and/or its episodes in one call.
    ///
    /// `media` may point at a season page (see [`MediaSeason::as_media_ref`]).
    /// The returned [`MediaDetail`] folds the server groups and episodes into
    /// `groups`; when `update_details` is false a source may return a sparse
    /// detail carrying only the refreshed episode fields, and when
    /// `update_episodes` is false it may skip building the episode lists.
    fn get_update_detail(
        &self,
        media: MediaRef,
        update_details: bool,
        update_episodes: bool,
    ) -> Result<MediaDetail>;

    fn resolve_stream(&self, request: StreamRequest) -> Result<ResolvedStream>;

    /// Related series for the "you may also like" row.
    ///
    /// Optional: a source without a recommendation surface simply returns an
    /// empty list, so older plugins keep compiling and the UI hides the row.
    fn get_recommendations(&self, _media: MediaRef, _limit: u32) -> Result<Vec<MediaCard>> {
        Ok(Vec::new())
    }

    /// Dynamic listings shown as chips on the source home page.
    ///
    /// Optional: return an empty list when the source has no listings.
    fn get_listings(&self) -> Result<Vec<Listing>> {
        Ok(Vec::new())
    }

    /// One page of a dynamic [`Listing`] returned by [`SourcePlugin::get_listings`].
    fn get_listing(&self, listing: Listing, _page: PagedRequest) -> Result<SearchPage> {
        Ok(SearchPage {
            query: listing.id,
            items: Vec::new(),
            has_more: false,
        })
    }

    /// Search filter descriptors exposed by the source.
    ///
    /// Optional: return an empty list when the source has no dynamic filters.
    fn get_filters(&self) -> Result<Vec<Filter>> {
        Ok(Vec::new())
    }
}

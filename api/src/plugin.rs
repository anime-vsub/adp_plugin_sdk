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

    fn supports(&self, capability: Capability) -> bool {
        self.meta().capabilities.contains(&capability)
    }

    /// Home page sections (curated rows, latest, etc.).
    fn get_home(&self) -> Result<HomeFeed>;

    fn search(&self, query: SearchQuery) -> Result<SearchPage>;

    fn get_detail(&self, media: MediaRef) -> Result<MediaDetail>;

    /// Convenience default: detail already carries the episode lists.
    fn get_episodes(&self, media: MediaRef) -> Result<Vec<ServerGroup>> {
        Ok(self.get_detail(media)?.groups)
    }

    /// Episode list for one season returned by [`SourcePlugin::get_detail`].
    ///
    /// The default handles the two common cases without extra code: a source
    /// that only uses the flat single-season page ignores `season` and returns
    /// its detail groups, while a source whose seasons are independent pages
    /// reuses `get_episodes` with the season's own media reference. Plugins that
    /// pack several seasons into one response should override this.
    fn get_season_episodes(
        &self,
        media: MediaRef,
        season: Option<MediaSeason>,
    ) -> Result<Vec<ServerGroup>> {
        match season {
            Some(season) => {
                let season_ref = season.as_media_ref(&media);
                if season_ref == media {
                    self.get_episodes(media)
                } else {
                    self.get_episodes(season_ref)
                }
            }
            None => self.get_episodes(media),
        }
    }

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

use crate::dto::*;
use crate::error::{PluginError, Result};

/// The single contract every media source implements.
///
/// Implementors must:
/// - hold no OS handles; all I/O goes through the injected [`crate::HttpTransport`];
/// - be cheap to construct and safe to share across threads;
/// - report failures as [`crate::PluginError`] instead of panicking.
pub trait SourcePlugin: Send + Sync {
    /// Source metadata.
    ///
    /// Package metadata is declared once in `Cargo.toml` (`[package]` plus
    /// `[package.metadata.adp]`) and baked into the package `manifest.json` by
    /// the CLI. The host reads that manifest and never calls the guest `meta`
    /// operation, so plugins do not need to implement this method. Host
    /// adapters override it to expose the manifest-backed [`SourceMeta`].
    fn meta(&self) -> SourceMeta {
        SourceMeta::default()
    }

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

    /// Identity of the signed-in viewer.
    ///
    /// Mandatory for any package that declares `login_url`: the host refuses to
    /// load such a package unless it answers this operation.
    ///
    /// Return `Err(PluginError::AuthRequired(_))` when nobody is signed in; the
    /// UI then shows a placeholder avatar with a Login action. A transient
    /// failure (network) means "not signed in" as far as the UI is concerned.
    fn get_user(&self) -> Result<UserProfile> {
        Err(PluginError::Unsupported("get_user".into()))
    }

    /// Gate run by the host before every plugin operation.
    ///
    /// `action` is the operation name (`get_home`, `search`, `resolve_stream`,
    /// ...). `Ok(())` lets the call through; `Err(AuthRequired)` asks the viewer
    /// to sign in; `Err(PermissionDenied)` means signed in but not allowed.
    /// Keeping this on the plugin lets one place hold every access rule
    /// (login required, premium only, region locked, ...).
    ///
    /// Default: allow everything, so packages without rules stay unchanged.
    fn check_permission(&self, _action: &str) -> Result<()> {
        Ok(())
    }
}

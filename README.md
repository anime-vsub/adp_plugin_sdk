# adp_plugin_sdk

Authoring SDK and CLI for **ani_dub** media source plugins.

A plugin is a Rust crate compiled to WebAssembly and packed into a `.adp`
archive. The ani_dub app loads packages from its sources folder through the
`plugin_runtime` host and calls them over a small JSON ABI — no native code, no
webview, no network access except through the host transport.

This repository contains three crates:

| Crate | Kind | Purpose |
| --- | --- | --- |
| `plugin_api` | lib (host-agnostic) | `SourcePlugin` trait, DTOs, HTTP types, manifest and protocol envelopes. Shared with the app. |
| `plugin_sdk` | lib (guest) | `register_plugin!` / `register_source!`, logging, HTTP/cache host bindings, `dom_query` HTML helpers and `boa_engine` JavaScript evaluation linked into the wasm module. |
| `plugin_cli` | bin `adp` | `init`, `build`, `package`, `verify`, `serve`, `repo index`. |

Minimum Rust: **1.86**. Plugin guests always build for `wasm32-unknown-unknown`:

```bash
rustup target add wasm32-unknown-unknown
```

## Quickstart

```bash
# 1. Install the CLI from source
cargo install --git https://github.com/anime-vsub/adp_plugin_sdk plugin_cli

# 2. Scaffold a source
adp init my-source --id my-source --name "My Source" --language vi

# 3. Build, package and check the ABI handshake
cd my-source
adp build
adp package          # produces my-source.adp
adp verify my-source.adp
```

Generated crates track the published repository:

```toml
plugin_sdk = { git = "https://github.com/anime-vsub/adp_plugin_sdk", branch = "main" }
plugin_api = { git = "https://github.com/anime-vsub/adp_plugin_sdk", branch = "main" }
```

Every DTO implements `Default`, so metadata you do not know yet is written as
`..Default::default()` instead of `None`/`Vec::new()` for every field.

When you are hacking on the SDK itself, scaffold with a local checkout instead:

```bash
adp init my-source --sdk-path ../adp_plugin_sdk/crates/plugin_sdk
```

`init` also writes `.cargo/config.toml` setting
`--cfg getrandom_backend="custom"`, which `boa_engine` needs on wasm. `adp build`
adds the same flag to `RUSTFLAGS` automatically, so CI builds work without it.

## Writing a source

This is a complete source: home, search, detail and stream resolution, all
scraped with `dom_query`. Every DTO has defaults, so each function only fills
the fields the site actually publishes.

```rust
use plugin_sdk::prelude::*;

const BASE: &str = "https://example.test";

#[derive(Default)]
struct ExampleSource;

impl SourcePlugin for ExampleSource {
    /// The host overwrites this from `manifest.json`; keeping it in sync makes
    /// local runs and logs report the same metadata.
    fn meta(&self) -> SourceMeta {
        SourceMeta {
            id: "example".into(),
            name: "Example Anime".into(),
            version: "0.1.0".into(),
            homepage: BASE.into(),
            capabilities: vec![
                Capability::Home,
                Capability::Search,
                Capability::Detail,
                Capability::Episodes,
                Capability::ResolveStream,
            ],
            language: Some("vi".into()),
            ..Default::default()
        }
    }

    fn get_home(&self) -> Result<HomeFeed> {
        let page = host::get(format!("{BASE}/danh-sach/moi-nhat"))?;
        if !page.is_success() {
            return Err(PluginError::HttpStatus {
                status: page.status,
                url: page.final_url,
            });
        }
        Ok(HomeFeed {
            sections: vec![HomeSection {
                id: "latest".into(),
                title: "Mới nhất".into(),
                layout: Some("scroller".into()),
                items: scrape_cards(&page.body, BASE),
                ..Default::default()
            }],
            ..Default::default()
        })
    }

    fn search(&self, query: SearchQuery) -> Result<SearchPage> {
        let keyword = query.text.replace(' ', "+");
        let url = format!("{BASE}/tim-kiem?keyword={keyword}&page={}", query.page.page);
        let page = host::get(url)?;
        Ok(SearchPage {
            query: query.text,
            items: scrape_cards(&page.body, &page.final_url),
            has_more: !html::parse(&page.body).select("a.next").is_empty(),
        })
    }

    fn get_detail(&self, media: MediaRef) -> Result<MediaDetail> {
        let page = host::get(&media.url)?;
        let doc = html::parse(&page.body);
        let title = doc.select("h1.title").text_trim();
        if title.is_empty() {
            return Err(PluginError::Parse("missing title".into()));
        }
        let synopsis = html::strip_tags(&doc.select(".description").text());
        let episodes = doc
            .select("ul.episodes li a")
            .elements()
            .into_iter()
            .enumerate()
            .map(|(i, link)| Episode {
                index: (i as u32) + 1,
                label: link.text_trim(),
                episode_number: Some(((i + 1) as u32).to_string()),
                url: link.abs_attr("href", &media.url),
                ..Default::default()
            })
            .collect::<Vec<_>>();
        let playable = episodes.len() as u32;
        Ok(MediaDetail {
            card: MediaCard {
                id: media.id,
                url: media.url.clone(),
                title,
                synopsis: (!synopsis.is_empty()).then_some(synopsis),
                poster: doc
                    .select(".poster img")
                    .attr_trim("src")
                    .map(|src| resolve_url(&media.url, &src)),
                ..Default::default()
            },
            groups: vec![ServerGroup {
                label: "Original".into(),
                language: Some("ja".into()),
                episodes,
                ..Default::default()
            }],
            playable_episode_count: playable,
            ..Default::default()
        })
    }

    fn resolve_stream(&self, request: StreamRequest) -> Result<ResolvedStream> {
        // Flat single-season sources ignore `request.season`; the group and
        // episode indexes refer to the groups returned by `get_detail`.
        let detail = self.get_detail(request.media.clone())?;
        let group = detail
            .groups
            .get(request.group_index as usize)
            .ok_or_else(|| PluginError::Parse("unknown server group".into()))?;
        let episode = group
            .episodes
            .get(request.episode_index as usize)
            .ok_or_else(|| PluginError::Parse("unknown episode".into()))?;
        let episode_url = episode
            .url
            .clone()
            .ok_or_else(|| PluginError::NoStream("episode has no page".into()))?;

        let page = host::get(episode_url.clone())?;
        let doc = html::parse(&page.body);
        // Some sites hide the manifest in an inline script; fall back to Boa.
        let hls = match doc.select("video source").attr_trim("src") {
            Some(src) => resolve_url(&episode_url, &src),
            None => {
                let script = doc
                    .select("script")
                    .texts()
                    .into_iter()
                    .find(|text| text.contains("file:"))
                    .ok_or_else(|| PluginError::NoStream(episode_url.clone()))?;
                let mut js = JsContext::new();
                let value = js.eval_string(&format!("{script}\nfile"))?;
                resolve_url(&episode_url, value.trim().trim_matches('"'))
            }
        };

        Ok(ResolvedStream {
            episode_label: episode.label.clone(),
            group_label: group.label.clone(),
            source: StreamSource {
                kind: StreamKind::Hls,
                url: hls,
                name: Some(group.label.clone()),
                quality: group.quality.clone(),
                language: group.language.clone(),
                referer: Some(episode_url.clone()),
                headers: vec![("Referer".into(), episode_url)],
                ..Default::default()
            },
            alternatives: Vec::new(),
        })
    }
}

/// Shared listing scraper: every card links into a detail page.
fn scrape_cards(html_text: &str, base: &str) -> Vec<MediaCard> {
    let doc = html::parse(html_text);
    doc.select("article.card")
        .elements()
        .into_iter()
        .filter_map(|card| {
            let href = card.select_attr("a", "href")?;
            Some(MediaCard {
                id: href.trim_end_matches('/').to_string(),
                url: resolve_url(base, &href),
                title: card.select_text(".title")?,
                poster: card
                    .select_attr("img", "src")
                    .map(|src| resolve_url(base, &src)),
                latest_episode: card.select_text(".episode"),
                quality_tag: card.select_text(".quality"),
                ..Default::default()
            })
        })
        .collect()
}

register_source!(ExampleSource);
```

Everything a plugin may touch comes from `plugin_sdk`:

- **HTML** — `html::parse` / `html::parse_fragment` (backed by `dom_query`) plus
  the `SelectionExt` helpers `text_trim`, `attr_trim`, `elements`, `texts`,
  `attrs`, `select_text`, `select_attr`, `abs_attr`, and the free functions
  `resolve_url` / `strip_tags`.
- **JavaScript** — `JsContext::eval_json` / `eval_string` / `eval_with_json`
  (backed by `boa_engine`, bounded by loop and recursion limits) for sites that
  compute playback URLs in inline scripts.
- **Network** — `host::get`, `host::post`, `host::post_json`, `host::send` with
  an `HttpRequest`. The host applies timeouts, size caps and caching policies.
  `HttpResponse` carries `status`, `headers`, `body` and `final_url`, so relative
  links keep working after redirects.
- **Cache** — `host::cache_get` / `host::cache_set` for per-plugin key/value
  entries.
- **Time** — `host::now_ms()`.
- **Logging** — `log_info!`, `log_debug!`, `log_warn!`, `log_error!` and
  `println!`, which land in the app's **Logs** tab tagged with the plugin id.

Anything else (filesystem, sockets, threads, `std::process`) is not importable
and is rejected by `adp verify`.

## Capabilities

`manifest.json` declares which surfaces a source provides. The app hides UI for
missing ones instead of failing at call time.

| Capability | Effect in the app |
| --- | --- |
| `home` | A row/tab on the home screen |
| `search` | Appears in search |
| `detail` | Series page metadata |
| `episodes` | Episode lists |
| `seasons` | Multiple seasons/parts |
| `resolve_stream` | Playback URLs |
| `dub_track` | Optional dub/alternate audio track |
| `recommendations` | "You may also like" row |

`resolve_stream` is required for the source to be playable.

## Package format

A `.adp` file is a ZIP archive:

```
manifest.json      required, package metadata
plugin.wasm        required, ABI v1 module
icon.png           optional square icon
locales/en.json    optional display-name/description overrides
locales/vi.json
```

`manifest.json`:

```json
{
  "schema_version": 1,
  "abi_version": 1,
  "id": "my-source",
  "name": "My Source",
  "version": "0.1.0",
  "homepage": "https://example.test",
  "description": "Anime catalogue for example.test",
  "language": "vi",
  "nsfw": false,
  "icon": "icon.png",
  "capabilities": ["home", "search", "detail", "episodes", "resolve_stream"],
  "wasm": "plugin.wasm"
}
```

`id` may contain ascii letters, digits, `-` and `_`. A wasm package can never
shadow the built-in `asup` source.

## ABI v1

The guest exports:

| Export | Signature | Notes |
| --- | --- | --- |
| `memory` | — | Linear memory |
| `adp_abi_version` | `() -> i32` | Must return `1` |
| `adp_alloc` | `(i32) -> i32` | Allocate a request/response buffer |
| `adp_free` | `(i32, i32)` | Free a buffer with its capacity |
| `adp_free_result` | `(i32)` | Free the buffer returned by `adp_call` |
| `adp_call` | `(i32, i32) -> i32` | `(ptr, len)` of the JSON request, returns the result pointer |

The host imports, all under the `adp` module: `http_request`, `log`, `now_ms`,
`cache_get`, `cache_set`. Every import writes a JSON envelope into a
caller-provided guest buffer and returns the byte count, or
`-(required_capacity)` when the buffer is too small. Reserved negative
sentinels report an unavailable capability.

`adp_call` receives a `CallRequest` (`{"op": "search", "payload": {...}}`) and
returns a pointer to `[len: i32 LE][cap: i32 LE]` followed by the JSON
`CallResponse`. Both sides of the contract live in `plugin_api::protocol`.

### Host limits

The app runs every plugin under `PluginLimits` (fuel per call, linear memory,
call timeout, package/entry size, payload and HTTP response caps, cache entry
count/size). A plugin that spins, allocates without bound or returns a malformed
header is stopped and reported in the Logs tab; the app keeps running.

## Repository workflow

`adp` can host a plugin repository:

```bash
adp serve ./packages --port 8787           # static HTTP server for .adp files
adp repo index ./packages --base-url https://example.test/plugins
```

`repo index` writes an `index.json` listing every valid package with its id,
version, capabilities, size and download URL; invalid packages are listed with
an `error` field instead of breaking the index.

In the app, **Settings → Sources → Add repository** accepts that `index.json`
URL: installed packages can be updated in place, and new ones installed with one
tap. `.adp` files copied manually into the sources folder (shown on the same
screen) are picked up by **Reload sources**.

## Development

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

CI runs the same checks on Linux, plus a guest build proving `plugin_sdk`
compiles for `wasm32-unknown-unknown` with the custom `getrandom` backend.

## License

MIT — see [LICENSE](LICENSE).

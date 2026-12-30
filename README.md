# adp_plugin_sdk

Authoring SDK and CLI for **ani_dub** media source plugins.

A plugin is either a Rust crate compiled to WebAssembly, a Rhai script
(raw text, validated AST envelope, or Grain bytecode), or a Luau script
(`main.luau` plus optional sibling `.luau` modules) packed into a `.adp`
archive. The ani_dub app loads packages from its sources folder through the
`plugin_runtime` host and calls them over a compact postcard binary contract — no native
code, no direct filesystem/network access except through host capabilities.

This repository contains four crates:

| Crate | Kind | Purpose |
| --- | --- | --- |
| `api` | lib (host-agnostic) | `SourcePlugin` trait, DTOs, HTTP types, manifest and protocol envelopes. Shared with the app. |
| `sdk` | lib (guest) | `register_plugin!` / `register_source!`, logging, HTTP/cache and host-backed HTML/JavaScript bindings. The wasm module stays tiny: the host runs the HTML parser, DOM selectors and JavaScript engine. |
| `cli` | bin `adp` | `init`, `check`, `build`, `package`, `verify`, `test`, `serve`, `repo init/add/list/check/build/index`; supports Rust wasm and all Rhai/Luau forms. |
| `testkit` | lib (tests) | Fixture JSON loader, `FixtureTransport` mock HTTP backend, partial-result assertions and `run_source_cases` for Rust, Rhai and Luau fixtures. |

Minimum Rust: **1.101**. Plugin guests always build for `wasm32-unknown-unknown`:

```bash
rustup target add wasm32-unknown-unknown
```

## Quickstart

```bash
# 1. Install the CLI from source
cargo install --git https://github.com/anime-vsub/adp_plugin_sdk cli

# 2. Scaffold a source (repeat --language for multiple content languages)
adp init my-source --id my-source --name "My Source" --language vi

# 3. Check metadata/source, build, package and verify the ABI handshake
cd my-source
adp check            # Cargo.toml + `cargo check` (or Rhai compile), no package output
adp build
adp package          # produces my-source.adp; verifies before writing
adp verify my-source.adp
adp test             # run tests/cases.json against the packaged plugin
```

Inside a plugin monorepo (`adp-plugins` layout with `sources/` and `public/`),
use the repo commands:

```bash
# Initialize a repository layout
adp repo init my-plugins

# Add a single plugin under sources/<id>
adp repo add my-source --id my-source --name "My Source" --language vi

# Rhai forms (raw text, AST envelope, or Grain bytecode)
adp repo add my-rhai --id my-rhai --format rhai-text
adp repo add my-rhai-ast --id my-rhai-ast --format rhai-ast
adp repo add my-rhai-bytecode --id my-rhai-bytecode --format rhai-bytecode

# List plugins, check sources, build every source into public/*.adp, regenerate index.json
adp repo list
adp repo check
adp repo build --base-url https://raw.githubusercontent.com/anime-vsub/adp-plugins/main/public
```

Generated plugins always reference the published GitHub SDK
(`https://github.com/anime-vsub/adp_plugin_sdk`, branch `main`). Pass
`--sdk-path ../adp-sdk/sdk` only when developing against a local SDK checkout.

Rhai sources can be scaffolded and packaged directly:

```bash
adp init my-rhai-source --format rhai-text
cd my-rhai-source
adp package                         # main.rhai  -> rhai-text package
adp package --format rhai-ast       # compile to main.ast envelope
adp package --format rhai-bytecode  # compile to main.grain bytecode
adp verify my-rhai-source.adp
```

Luau sources are scaffolded and packaged the same way:

```bash
adp init my-luau-source --format luau
cd my-luau-source
adp package                          # main.luau -> luau package
adp verify my-luau-source.adp
```

Luau scripts use colon method syntax (`page:select("video source"):first():attr("src")`,
`request(url):header("Referer", referer):timeout(5000):send()`). Editor and
`luau-analyze` type definitions live in `luau/adp.d.luau`.

## Testing plugins

`adp test` packages the source (or accepts a `.adp` path), loads it through the
headless `plugin_runtime` host with fixture-backed HTTP transport and runs JSON
cases. `adp init` creates a sample `tests/cases.json` for every format; Rust
templates also wire the same file into `cargo test` through the `testkit` crate.

```bash
adp test                         # uses tests/cases.json from the plugin dir
adp test path/to/source --cases path/to/cases.json
adp test path/to/package.adp --cases path/to/cases.json
```

Fixture file shape:

```json
{
  "fixtures": [
    {
      "url": "https://example.test/watch/42",
      "method": "GET",
      "status": 200,
      "headers": { "content-type": "text/html" },
      "body": "<html><body><video src='/video.m3u8'></video></body></html>"
    }
  ],
  "cases": [
    {
      "name": "home returns a feed",
      "call": "get_home",
      "expect": { "sections": [] }
    },
    {
      "name": "search echoes the query",
      "call": "search",
      "input": {
        "text": "demo",
        "page": { "page": 1, "per_page": 10 },
        "filters": []
      },
      "expect": { "query": "demo", "items": [], "has_more": false }
    }
  ]
}
```

Supported calls: `meta`, `get_home`, `search`, `get_update_detail` (alias
`get_detail`), `resolve_stream`, `get_recommendations`, `get_listings`,
`get_listing` and `get_filters`. `expect` performs partial JSON matching (extra
object fields are allowed; array lengths must match), optionally replaced by
`"expect_error": "substring"`. Fixtures can use `"body_file": "relative.html"`
for large HTML captures.

Rust plugins can use the same suite directly with `testkit`:

```rust
#[test]
fn fixture_cases_pass() {
    let suite = testkit::FixtureSuite::load("tests/cases.json").unwrap();
    let transport = suite.transport();
    let source = MySource::new(Box::new(transport));
    testkit::assert_source_cases(&source, &suite).unwrap();
}
```

Generated crates track the published repository:

```toml
sdk = { git = "https://github.com/anime-vsub/adp_plugin_sdk", branch = "main" }
api = { git = "https://github.com/anime-vsub/adp_plugin_sdk", branch = "main" }
```

Every DTO implements `Default`, so metadata you do not know yet is written as
`..Default::default()` instead of `None`/`Vec::new()` for every field.

When you are hacking on the SDK itself, scaffold with a local checkout instead:

```bash
adp init my-source --sdk-path ../adp_plugin_sdk/sdk
```

`init` also writes `.cargo/config.toml` setting
`--cfg getrandom_backend="custom"` for plugins that need the custom wasm random
backend. `adp build` adds the same flag to `RUSTFLAGS` automatically, so CI
builds work without it.
Package metadata lives under `[package.metadata.adp]` in `Cargo.toml` (with
`version`, `description`, `homepage`, `license` and `authors` under `[package]`);
`manifest.json` is generated by the CLI and gitignored (`adp init` writes a
`.gitignore` for it, `target/`, `*.wasm` and `*.adp`). The host reads metadata
from that manifest, so plugins must not declare a duplicate `fn meta()` in Rust
code. Required `[package.metadata.adp]` keys are `id`, `name`, `languages` and
`nsfw`; unknown keys are rejected by `adp check`, `adp package` and
`adp repo check`.

## Writing a source

This is a complete source: home, search, detail and stream resolution, all
scraped through the host-backed HTML helpers. Every DTO has defaults, so each
function only fills the fields the site actually publishes.

```rust
use sdk::prelude::*;

const BASE: &str = "https://example.test";

#[derive(Default)]
struct ExampleSource;

impl SourcePlugin for ExampleSource {
    // Metadata comes from Cargo.toml (`[package]` and `[package.metadata.adp]`);
    // do not implement `meta()` here.
    fn get_home(&self) -> Result<HomeFeed> {
        let page = host::get(format!("{BASE}/danh-sach/moi-nhat"))?;
        if !page.is_success() {
            return Err(PluginError::HttpStatus {
                status: page.status,
                url: page.final_url,
            });
        }
        let cards = scrape_cards(&page.body, BASE);
        let latest_listing = Listing {
            id: "latest".into(),
            name: "Mới nhất".into(),
            kind: ListingKind::Default,
        };
        let updates = cards
            .iter()
            .take(4)
            .map(|card| AnimeWithEpisode {
                anime: card.clone(),
                episode: Episode {
                    index: 1,
                    label: card.latest_episode.clone().unwrap_or_else(|| "Tập 1".into()),
                    episode_number: Some("1".into()),
                    quality: card.quality_tag.clone(),
                    date_uploaded_ms: Some(host::now_ms()),
                    ..Default::default()
                },
            })
            .collect();
        Ok(HomeFeed {
            sections: vec![
                // Large hero carousel.
                HomeSection::big_scroller(
                    "hero",
                    "Nổi bật",
                    cards.iter().take(5).cloned().collect(),
                ),
                // Horizontal filter chips; tapping one sends `values` back in
                // `SearchQuery::filters`.
                HomeSection::filters(
                    "quick-filters",
                    "Khám phá",
                    vec![
                        FilterItem {
                            title: "Hành động".into(),
                            values: Some(vec![FilterValue::MultiSelect {
                                id: "genre".into(),
                                included: vec!["Hành động".into()],
                                excluded: Vec::new(),
                            }]),
                        },
                        FilterItem {
                            title: "2026".into(),
                            values: Some(vec![FilterValue::Select {
                                id: "year".into(),
                                value: "2026".into(),
                            }]),
                        },
                    ],
                ),
                // Classic poster rail with a "See all" listing.
                HomeSection {
                    id: "latest".into(),
                    title: "Mới nhất".into(),
                    layout: Some(layout::SCROLLER.into()),
                    items: cards.clone(),
                    listing: Some(latest_listing.clone()),
                    ..Default::default()
                },
                // Ranked vertical list; pass `Some(6)` as page_size for a
                // horizontally paged multi-column grid.
                HomeSection::anime_list(
                    "ranking",
                    "Xếp hạng",
                    cards.iter().take(10).cloned().collect(),
                    true,
                    None,
                ),
                // Recent updates with episode + relative upload time.
                HomeSection::anime_episode_list("updates", "Tập mới", updates, None),
                // Bare 3:2 banner strip (links can point at a url, listing or anime).
                HomeSection::image_scroller(
                    "banners",
                    "Sự kiện",
                    vec![HomeLink::url("Sự kiện", format!("{BASE}/su-kien"))],
                ),
                // Vertical title/subtitle link list.
                HomeSection::links(
                    "more",
                    "Khám phá thêm",
                    vec![
                        HomeLink::listing("Xem tất cả", latest_listing),
                        HomeLink::url("Trang chủ", BASE),
                    ],
                ),
            ],
            ..Default::default()
        })
    }

    fn get_listings(&self) -> Result<Vec<Listing>> {
        Ok(vec![Listing {
            id: "latest".into(),
            name: "Mới nhất".into(),
            kind: ListingKind::Default,
        }])
    }

    fn get_listing(&self, listing: Listing, page: PagedRequest) -> Result<SearchPage> {
        let url = format!("{BASE}/danh-sach/{}?page={}", listing.id, page.page);
        let page = host::get(url)?;
        Ok(SearchPage {
            query: listing.name,
            items: scrape_cards(&page.body, &page.final_url),
            has_more: !html::parse(&page.body).select("a.next").is_empty(),
        })
    }

    fn get_filters(&self) -> Result<Vec<Filter>> {
        Ok(vec![
            Filter {
                id: "genre".into(),
                title: Some("Thể loại".into()),
                hide_from_header: None,
                kind: FilterKind::MultiSelect {
                    is_genre: true,
                    can_exclude: false,
                    uses_tag_style: true,
                    options: vec!["Hành động".into(), "Phiêu lưu".into()],
                    ids: None,
                    default_included: None,
                    default_excluded: None,
                },
            },
            Filter {
                id: "sort".into(),
                title: Some("Sắp xếp".into()),
                hide_from_header: Some(true),
                kind: FilterKind::Sort {
                    can_ascend: true,
                    options: vec!["Mới nhất".into(), "Xem nhiều".into()],
                    default: Some(SortFilterDefault {
                        index: 0,
                        ascending: true,
                    }),
                },
            },
        ])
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

    fn get_update_detail(
        &self,
        media: MediaRef,
        update_details: bool,
        update_episodes: bool,
    ) -> Result<MediaDetail> {
        let _ = update_details;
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
            groups: if update_episodes {
                vec![ServerGroup {
                    label: "Original".into(),
                    language: Some("ja".into()),
                    episodes,
                    ..Default::default()
                }]
            } else {
                Vec::new()
            },
            playable_episode_count: if update_episodes { playable } else { 0 },
            ..Default::default()
        })
    }

    fn resolve_stream(&self, request: StreamRequest) -> Result<ResolvedStream> {
        // Flat single-season sources ignore `request.season`; the group and
        // episode indexes refer to the groups returned by `get_update_detail`.
        let detail = self.get_update_detail(request.media.clone(), true, true)?;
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
                source_id: Some("example".into()),
                release_year: card.select_text(".year").map(|year| CategoryLink {
                    filters: vec![FilterValue::Select {
                        id: "year".into(),
                        value: year.clone(),
                    }],
                    name: year,
                }),
                ..Default::default()
            })
        })
        .collect()
}

register_source!(ExampleSource);
```

Everything a plugin may touch comes from `sdk`:

- **HTML** — `html::parse` / `html::parse_fragment` and URI-base variants
  `parse_with_uri` / `parse_fragment_with_uri` (parsed and queried in the host
  via `dom_query`; plugins only hold lightweight handles). `Document`,
  `Elements` (alias `Selection`) and `Element` expose text, inner/outer HTML,
  attribute/id/class metadata, traversal (`first`, `last`, `next`, `previous`,
  `parent`, `children`, `body`), DOM mutations (`set_text`, `set_html`, `append`,
  `prepend`, `remove`, `set_attr`, `remove_attr`, `add_class`, `remove_class`)
  and `escape` / `unescape`. Selector semantics match Aidoku: `select(...)`
  returns an `Elements` collection and `select_one(...)` returns
  `Option<Element>`, so bindings read naturally:

  ```rust
  let titles = doc.select("article.card .title").texts();
  let first_link = doc.select_one("a.watch");
  let poster = doc.select_one("img.poster").and_then(|img| img.abs_attr("src", BASE));
  doc.select("a.watch").set_attr("aria-current", "page");
  ```

  `Elements` also supports iteration, indexing helpers, `.first()`, `.last()`,
  `.get(index)`, `.map(...)`, `.filter_map(...)`, `.find(...)`,
  `.select_text(...)`, `.select_attr(...)` and collection-wide mutations.
  `HttpResponseExt::html()` turns a response into a `Document` using its
  `final_url` as base URI, and `From<HttpResponse>`, `From<&str>`,
  `From<String>` are implemented for `Document`.
- **Request builder** — `Request::get(url).header(...).timeout(...).send()`
  with `.json(&value)`, `.body(...)`, `.method(...)`, `From<&str>` /
  `From<HttpRequest>`, in addition to `host::get` / `host::post` helpers.
  `HttpResponseExt` adds `.html()`, `.text()` and `.json::<T>()`. A typical
  scrape reads like:

  ```rust
  let page = Request::get(url).header("Referer", BASE).send()?.html();
  let src = page.select("div#video").attr("src");
  let sources = page.select("video source").map(|el| el.abs_url("src"));
  ```
- **JavaScript** — `JsContext` is persistent: state on `globalThis` survives
  across calls and named contexts (`JsContext::named("standard")`) persist
  across wasm invocations within one plugin instance. `eval_json` /
  `eval_string` / `eval_with_json` / `set_json` run in the host's bounded
  `boa_engine`, with loop and recursion limits. One-shot `js::eval_json` /
  `js::eval_string` remain available.
- **WebView** — `WebView::get(url).script("...").wait_for_selector("#video").send()`
  (or `webview::get`, `webview::load`) renders pages in the host platform
  WebView through the Flutter shell. Results expose `url`, `html`, `value`,
  `cookies`; `WebViewResponseExt` adds `.html()` and `.json::<T>()`.
- **Network** — `host::get`, `host::post`, `host::post_json`, `host::head`,
  `host::put`, `host::delete`, `host::patch` and `host::send` with an
  `HttpRequest` (`HttpMethod` covers GET/POST/HEAD/PUT/DELETE/PATCH/OPTIONS/
  CONNECT/TRACE). The host applies timeouts, size caps and caching policies.
  `HttpResponse` carries `status`, `headers`, `body` and `final_url`, so relative
  links keep working after redirects.
- **Cache** — `host::cache_get` / `host::cache_set` for per-plugin key/value
  entries.
- **Defaults** — `host::defaults_get` / `defaults_set` / `defaults_delete` (and
  typed `get_default` / `set_default`) for plugin preferences persisted next to
  the installed package.
- **Time** — `host::now_ms()`, `host::now_secs()`, `host::utc_offset_ms()` and
  `host::parse_date(input, format)`.
- **Logging** — `log_info!`, `log_debug!`, `log_warn!`, `log_error!` and
  `println!`, which land in the app's **Logs** tab tagged with the plugin id.
  To debug while developing, run `adp serve`, then set **Settings → Stream logs
  to CLI** to one or more `http://127.0.0.1:8787/logs` URLs (one per line or
  comma separated): the app captures both Rust and Flutter/Dart logs and POSTs
  each entry to every configured CLI server, which prints it live in the
  terminal. Adding or removing URLs applies immediately.

Anything else (filesystem, sockets, threads, `std::process`) is not importable
and is rejected by `adp verify`.

## Package format

A `.adp` file is a ZIP archive:

```
manifest.json            generated package metadata (gitignored in the source crate)
<entry>                  runtime artifact selected by manifest.format:
                           wasm            -> main.wasm
                           rhai-text       -> main.rhai (raw source)
                           rhai-ast        -> main.ast   (JSON AST envelope)
                           rhai-bytecode   -> main.grain (Rhai Grain bytecode)
icon.png                 required square icon
*.rhai                   sibling Rhai modules (raw/text packages)
```

The manifest is generated from `Cargo.toml` (including `[package.metadata.adp]`)
before `adp build` / `adp package`. Rust plugins always build to WebAssembly, so
their `[package.metadata.adp]` omits `format` (the runtime manifest defaults to
`wasm`). Rhai plugins use `format = "text"`, `format = "ast"` or
`format = "bytecode"` (long names `rhai-text` / `rhai-ast` / `rhai-bytecode`
remain accepted) under `[package.metadata.adp]` or `--format` on `adp package` /
`adp init` / `adp repo add`. Rhai is never compiled to wasm.
Rhai entry files are compiled and validated at package/verify time: raw text is
stored as-is, `ast` is a JSON envelope (`{"kind":"rhai-ast","source":...}`)
validated by the CLI/runtime, and `bytecode` is Rhai Grain `Program` bytecode.

Rhai scripts expose the same entry functions as `SourcePlugin` (`get_home`,
`search`, `get_listings`, `get_listing`, `get_filters`, `get_update_detail`,
`resolve_stream`, `get_recommendations`). They can use the built-in chainable
Rhai SDK instead of raw `html_*` functions:

```rhai
fn resolve_stream(request) {
    let page = http_get("https://example.test/watch/" + request.media.id).html();
    let src = page.select("video source").first().attr("src");
    if src == () {
        src = page.select("video").first().attr("src");
    }
    if src == () { throw "video src not found"; }

    let api = request("https://example.test/api")
        .header("Referer", "https://example.test/")
        .timeout(5000)
        .send()
        .json();
    // ...
    #{ episode_label: "1", group_label: "Server 1", source: #{
        kind: "Hls", url: src, name: "Rhai", quality: (),
        language: "vi", video_id: (), referer: (), user_agent: (),
        headers: [], is_content: false, subtitles: (), intro: (), outro: (),
        dub: (), dub_fallback_url: (), hint: #{ speed_segments: [], default_speed: 1.0 }
    }, alternatives: [] }
}
```

The SDK also exposes `parse_html`, `parse_html_with_uri`, `parse_fragment`,
`response.status`/`body`/`final_url`, `response.text()`, `response.header()`,
`response.html()`, `response.json()`, and `Request` builder methods (`method`,
`header`, `headers`, `body`, `timeout`, `send`). Low-level helpers
(`http_request`, `html_parse`/`html_select`/..., `js_eval`/`js_context_*`,
`webview_request`, `cache_get`/`cache_set`, `defaults_*`, `parse_date`, `log`)
remain available.

Rhai sources can split code into sibling `.rhai` files and import them
(`import "lib.rhai" as lib;`). `adp package` bundles every `.rhai` file in the
source directory beside the entry file, and the runtime resolves imports from
the package archive. Rhai is interpreted/bundled as text, AST or Grain
bytecode — it is never compiled to WebAssembly.

`adp verify` validates a built `.adp` package or plugin directory (manifest,
Rhai compilation or wasm exports/imports). For a pre-build source check use
`adp check` (validates `Cargo.toml` + runs `cargo check --target
wasm32-unknown-unknown`, or compiles all Rhai sources/modules) or `adp repo
check` for a whole repository. The same ABI validation runs automatically after
`adp build`, before `adp package` writes a package, and before `adp repo build`
publishes `public/index.json`.

Generated repository CI (`.github/workflows/build.yml`) runs `adp repo check`,
`cargo fmt -- --check`, `cargo clippy --target wasm32-unknown-unknown -- -D
warnings` and `cargo test` for every Rust plugin before building and publishing
to `gh-pages`.

When `icon.png` is missing, the CLI fetches the homepage `favicon.ico` and
converts it to PNG; author-supplied `icon.png` files always take precedence.

Generated `manifest.json`:

```json
{
  "schema_version": 1,
  "abi_version": 1,
  "id": "my-source",
  "name": "My Source",
  "version": "0.1.0",
  "homepage": "https://example.test",
  "description": "Anime catalogue for example.test",
  "languages": ["vi"],
  "nsfw": false,
  "format": "wasm",
  "wasm": "main.wasm"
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
| `adp_call` | `(i32, i32) -> i32` | `(ptr, len)` of the postcard-encoded `PluginCall`, returns the result pointer |

The host imports, all under the `adp` module: `http_request`, `log`, `now_ms`,
`utc_offset_ms`, `parse_date`, `cache_get`, `cache_set`, `defaults_get`,
`defaults_set`, `defaults_delete`, `html_parse`, `html_parse_uri`,
`html_select`, `html_len`, `html_node`, `html_text`, `html_untrimmed_text`,
`html_own_text`, `html_data`, `html_attr`, `html_has_attr`, `html_outer_html`,
`html_inner_html`, `html_tag_name`, `html_id`, `html_class_name`,
`html_has_class`, `html_base_uri`, `html_body`, `html_first`, `html_last`,
`html_next`, `html_previous`, `html_parent`, `html_children`, `html_set_text`,
`html_set_html`, `html_append`, `html_prepend`, `html_remove`,
`html_set_attr`, `html_remove_attr`, `html_add_class`, `html_remove_class`,
`html_escape`, `html_unescape`, `js_eval`, `js_context_new`, `js_context_eval`,
`js_context_set`, `js_context_close`, `webview_request`. Every RPC import writes a JSON
envelope into a caller-provided guest buffer and returns the byte count, or
`-(required_capacity)` when the buffer is too small. Reserved negative sentinels
report an unavailable capability.

`adp_call` receives a postcard-encoded `PluginCall` enum and returns a pointer
to `[len: i32 LE][cap: i32 LE]` followed by a postcard-encoded
`BinaryResponse` (`ok`, `data: Option<Vec<u8>>`, `error`). Operation payloads and
results are encoded once directly from their DTOs, avoiding JSON strings and
intermediate `serde_json::Value` trees inside the guest; legacy JSON replies are
still accepted by the host runtime for older packages. Both sides of the
contract live in `api::protocol`.

Operations are `meta`, `get_home`, `search`, `get_update_detail`,
`resolve_stream`, `get_recommendations`, `get_listings`, `get_listing` and
`get_filters`. `get_update_detail` receives `(media, update_details,
update_episodes)` and folds episodes into `MediaDetail.groups`; season lookups
derive a season `MediaRef`. Home components are expressed
as `HomeSection`s with a `layout` hint (`image_scroller`, `big_scroller`,
`scroller`, `anime_list`, `anime_episode_list`, `filters`, `links`) plus their
`items` / `links` / `episodes` / `filters` payload; unknown layouts fall back to
a poster rail.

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

`adp serve` also exposes `POST /logs` for live plugin debugging. Point the
app's **Settings → Stream logs to CLI** at `http://127.0.0.1:8787/logs` and
the CLI prints incoming entries as `[LEVEL] source: message`.

`repo index` writes an `index.json` listing every valid package with its id,
version, languages, size and download URL; invalid packages are listed with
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

CI runs the same checks on Linux, plus a guest build proving `sdk`
compiles for `wasm32-unknown-unknown` with the custom `getrandom` backend.

## License

MIT — see [LICENSE](LICENSE).

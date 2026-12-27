use std::io::Write;
use std::sync::Arc;

use api::{
    HomeFeed, HttpMethod, HttpRequest, HttpTransport, MediaDetail, MediaRef, PluginError,
    ResolvedStream, Result, SearchPage, SearchQuery, SourceMeta, SourcePlugin, StreamRequest,
};
use testkit::{FixtureSuite, FixtureTransport};

#[derive(Default)]
struct EchoPlugin;

impl SourcePlugin for EchoPlugin {
    fn meta(&self) -> SourceMeta {
        SourceMeta {
            id: "echo".into(),
            name: "Echo".into(),
            ..Default::default()
        }
    }

    fn get_home(&self) -> Result<HomeFeed> {
        Ok(HomeFeed {
            title: Some("Home".into()),
            sections: Vec::new(),
            ..Default::default()
        })
    }

    fn search(&self, query: SearchQuery) -> Result<SearchPage> {
        Ok(SearchPage {
            query: query.text,
            items: Vec::new(),
            has_more: false,
        })
    }

    fn get_update_detail(
        &self,
        _media: MediaRef,
        _update_details: bool,
        _update_episodes: bool,
    ) -> Result<MediaDetail> {
        Err(PluginError::Unsupported("update_detail".into()))
    }

    fn resolve_stream(&self, _request: StreamRequest) -> Result<ResolvedStream> {
        Err(PluginError::Unsupported("resolve_stream".into()))
    }
}

#[test]
fn suite_runs_partial_json_assertions_and_reports_failures() {
    let suite = FixtureSuite::from_json(
        r#"{
          "cases": [
            {"name": "home title", "call": "get_home", "expect": {"title": "Home", "sections": []}},
            {"name": "search echo", "call": "search",
              "input": {"text": "needle", "page": {"page": 1, "per_page": 10}},
              "expect": {"query": "needle", "has_more": false}},
            {"name": "bad expect", "call": "search",
              "input": {"text": "needle", "page": {"page": 1, "per_page": 10}},
              "expect": {"query": "other"}}
          ]
        }"#,
    )
    .unwrap();
    let report = testkit::run_source_cases(&EchoPlugin, &suite);
    assert_eq!(report.passed(), 2);
    assert_eq!(report.failures(), 1);
    assert!(report.results[2]
        .error
        .as_deref()
        .unwrap()
        .contains("expected \"other\""));
}

#[test]
fn fixture_transport_matches_method_url_and_reads_body_files() {
    let dir = std::env::temp_dir().join(format!("testkit-body-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let body_path = dir.join("page.html");
    let mut file = std::fs::File::create(&body_path).unwrap();
    file.write_all(b"<h1>ok</h1>").unwrap();
    let cases_path = dir.join("cases.json");
    std::fs::write(
        &cases_path,
        r#"{
          "fixtures": [
            {"url": "https://example.test/page", "method": "GET", "body_file": "page.html",
             "headers": {"content-type": "text/html"}}
          ]
        }"#,
    )
    .unwrap();
    let suite = FixtureSuite::load(&cases_path).unwrap();
    let transport: Arc<FixtureTransport> = suite.transport();
    let response = transport
        .send(HttpRequest::get("https://example.test/page"))
        .unwrap();
    assert_eq!(response.status, 200);
    assert_eq!(response.body, "<h1>ok</h1>");
    assert_eq!(response.headers[0].0, "content-type");
    assert_eq!(transport.requests().len(), 1);

    let error = transport
        .send(HttpRequest::with_method(
            "https://example.test/page",
            HttpMethod::Post,
        ))
        .unwrap_err();
    assert!(matches!(error, PluginError::Network(_)));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn expect_error_checks_plugin_errors() {
    struct Failing;
    impl SourcePlugin for Failing {
        fn meta(&self) -> SourceMeta {
            SourceMeta::default()
        }
        fn get_home(&self) -> Result<HomeFeed> {
            Err(PluginError::Network("offline".into()))
        }
        fn search(&self, _query: SearchQuery) -> Result<SearchPage> {
            Err(PluginError::Unsupported("search".into()))
        }
        fn get_update_detail(
            &self,
            _media: MediaRef,
            _update_details: bool,
            _update_episodes: bool,
        ) -> Result<MediaDetail> {
            Err(PluginError::Unsupported("update_detail".into()))
        }
        fn resolve_stream(&self, _request: StreamRequest) -> Result<ResolvedStream> {
            Err(PluginError::Unsupported("resolve_stream".into()))
        }
    }
    let suite = FixtureSuite::from_json(
        r#"{
          "cases": [
            {"name": "offline", "call": "get_home", "expect_error": "offline"}
          ]
        }"#,
    )
    .unwrap();
    let report = testkit::run_source_cases(&Failing, &suite);
    assert!(report.is_success());
}

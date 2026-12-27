//! Fixture-driven test helpers for ani_dub source plugins.
//!
//! The crate provides:
//! - [`FixtureSuite`]: loads JSON fixture responses and test cases.
//! - [`FixtureTransport`]: an [`api::HttpTransport`] backed by those fixtures.
//! - [`run_source_cases`] / [`assert_source_cases`]: run cases against any
//!   [`api::SourcePlugin`] implementation (Rust plugins or the runtimes behind
//!   `adp test`).

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};

use api::{
    HttpRequest, HttpResponse, ListingRequest, PluginError, RecommendationsRequest, SearchQuery,
    SourcePlugin, StreamRequest, UpdateDetailRequest,
};
use serde::Deserialize;
use serde_json::Value;

/// A single canned HTTP response returned by [`FixtureTransport`].
#[derive(Debug, Clone, Deserialize)]
pub struct Fixture {
    /// Exact request URL to match.
    pub url: String,
    /// Optional request method to match (case-insensitive).
    #[serde(default)]
    pub method: Option<String>,
    #[serde(default = "default_status")]
    pub status: u16,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
    #[serde(default)]
    pub body: String,
    /// Optional file containing the body, resolved relative to the cases file.
    #[serde(default)]
    pub body_file: Option<String>,
}

fn default_status() -> u16 {
    200
}

/// One test case that invokes a plugin operation and checks its result.
#[derive(Debug, Clone, Deserialize)]
pub struct FixtureCase {
    /// Human-readable case name.
    pub name: String,
    /// Operation name: `meta`, `get_home`, `search`, `get_update_detail`,
    /// `resolve_stream`, `get_recommendations`, `get_listings`, `get_listing`,
    /// or `get_filters`.
    pub call: String,
    /// Operation input matching the DTO JSON shape.
    #[serde(default)]
    pub input: Value,
    /// Expected partial JSON result. Object fields are matched recursively;
    /// array lengths must match.
    #[serde(default)]
    pub expect: Option<Value>,
    /// Assert that the operation fails with an error containing this text.
    #[serde(default)]
    pub expect_error: Option<String>,
}

/// A JSON fixture file consumed by `adp test` and Rust plugin tests.
#[derive(Debug, Clone, Deserialize)]
pub struct FixtureSuite {
    #[serde(default)]
    pub fixtures: Vec<Fixture>,
    #[serde(default)]
    pub cases: Vec<FixtureCase>,
}

impl FixtureSuite {
    /// Load a suite from disk, resolving optional `body_file` paths relative
    /// to the JSON file.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, String> {
        let path = path.as_ref();
        let source = fs::read_to_string(path)
            .map_err(|error| format!("cannot read fixture cases {}: {error}", path.display()))?;
        let mut suite: Self = serde_json::from_str(&source)
            .map_err(|error| format!("invalid fixture cases {}: {error}", path.display()))?;
        let base = path.parent().unwrap_or_else(|| Path::new("."));
        for fixture in &mut suite.fixtures {
            if let Some(file) = &fixture.body_file {
                let body_path = base.join(file);
                fixture.body = fs::read_to_string(&body_path).map_err(|error| {
                    format!("cannot read fixture body {}: {error}", body_path.display())
                })?;
            }
        }
        Ok(suite)
    }

    /// Parse a suite from an in-memory JSON string.
    pub fn from_json(source: &str) -> Result<Self, String> {
        serde_json::from_str(source).map_err(|error| format!("invalid fixture cases: {error}"))
    }

    /// Build an HTTP transport serving the configured fixtures.
    pub fn transport(&self) -> Arc<FixtureTransport> {
        Arc::new(FixtureTransport::new(self.fixtures.clone()))
    }
}

/// In-memory [`api::HttpTransport`] backed by a list of [`Fixture`] entries.
#[derive(Debug, Clone, Default)]
pub struct FixtureTransport {
    fixtures: Arc<Vec<Fixture>>,
    requests: Arc<Mutex<Vec<HttpRequest>>>,
}

impl FixtureTransport {
    pub fn new(fixtures: Vec<Fixture>) -> Self {
        Self {
            fixtures: Arc::new(fixtures),
            requests: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// Requests issued through this transport, in call order.
    pub fn requests(&self) -> Vec<HttpRequest> {
        self.requests
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }
}

impl api::HttpTransport for FixtureTransport {
    fn send(&self, request: HttpRequest) -> api::Result<HttpResponse> {
        if let Ok(mut requests) = self.requests.lock() {
            requests.push(request.clone());
        }
        let fixture = self
            .fixtures
            .iter()
            .find(|fixture| {
                let request_method = format!("{:?}", request.method);
                fixture.url == request.url
                    && fixture
                        .method
                        .as_deref()
                        .is_none_or(|method| method.eq_ignore_ascii_case(&request_method))
            })
            .ok_or_else(|| {
                PluginError::Network(format!(
                    "no HTTP fixture matched {:?} {}",
                    request.method, request.url
                ))
            })?;
        Ok(HttpResponse {
            status: fixture.status,
            headers: fixture
                .headers
                .iter()
                .map(|(name, value)| (name.clone(), value.clone()))
                .collect(),
            body: fixture.body.clone(),
            final_url: request.url,
        })
    }
}

/// Result of one executed fixture case.
#[derive(Debug, Clone)]
pub struct CaseResult {
    pub name: String,
    pub call: String,
    pub passed: bool,
    pub error: Option<String>,
}

/// Outcome of running every case in a suite.
#[derive(Debug, Clone, Default)]
pub struct TestReport {
    pub results: Vec<CaseResult>,
}

impl TestReport {
    pub fn failures(&self) -> usize {
        self.results.iter().filter(|result| !result.passed).count()
    }

    pub fn passed(&self) -> usize {
        self.results.len() - self.failures()
    }

    pub fn is_success(&self) -> bool {
        self.results.iter().all(|result| result.passed)
    }
}

/// Run every case in `suite` against a [`SourcePlugin`], collecting both
/// passing and failing cases instead of stopping at the first failure.
pub fn run_source_cases<P: SourcePlugin + ?Sized>(
    provider: &P,
    suite: &FixtureSuite,
) -> TestReport {
    let mut report = TestReport::default();
    for case in &suite.cases {
        let result = run_case(provider, case);
        report.results.push(CaseResult {
            name: case.name.clone(),
            call: case.call.clone(),
            passed: result.is_ok(),
            error: result.err(),
        });
    }
    report
}

/// Run a suite and return an error if any case failed.
pub fn assert_source_cases<P: SourcePlugin + ?Sized>(
    provider: &P,
    suite: &FixtureSuite,
) -> Result<TestReport, String> {
    let report = run_source_cases(provider, suite);
    if report.is_success() {
        Ok(report)
    } else {
        let failures = report
            .results
            .iter()
            .filter_map(|result| {
                result
                    .error
                    .as_ref()
                    .map(|error| format!("{} [{}]: {error}", result.name, result.call))
            })
            .collect::<Vec<_>>()
            .join("\n");
        Err(failures)
    }
}

fn run_case<P: SourcePlugin + ?Sized>(provider: &P, case: &FixtureCase) -> Result<(), String> {
    let output = execute_case(provider, case);
    match (output, &case.expect_error, &case.expect) {
        (Err(error), Some(expected), _) => {
            let message = error.to_string();
            if message.contains(expected) {
                Ok(())
            } else {
                Err(format!(
                    "expected error containing {expected:?}, got {message:?}"
                ))
            }
        }
        (Err(error), None, _) => Err(format!("plugin call failed: {error}")),
        (Ok(_), Some(expected), _) => Err(format!(
            "expected error containing {expected:?}, but the call succeeded"
        )),
        (Ok(value), None, Some(expected)) => {
            match_json(expected, &value).map_err(|message| format!("{message}; got {value}"))
        }
        (Ok(_), None, None) => Ok(()),
    }
}

fn execute_case<P: SourcePlugin + ?Sized>(provider: &P, case: &FixtureCase) -> api::Result<Value> {
    let call = case.call.as_str();
    let value = match call {
        "meta" => to_value(provider.meta())?,
        "get_home" => to_value(provider.get_home()?)?,
        "search" => {
            let query: SearchQuery = from_input(call, &case.input)?;
            to_value(provider.search(query)?)?
        }
        "get_update_detail" | "get_detail" => {
            let request: UpdateDetailRequest = from_input(call, &case.input)?;
            to_value(provider.get_update_detail(
                request.media,
                request.update_details,
                request.update_episodes,
            )?)?
        }
        "resolve_stream" => {
            let request: StreamRequest = from_input(call, &case.input)?;
            to_value(provider.resolve_stream(request)?)?
        }
        "get_recommendations" => {
            let request: RecommendationsRequest = from_input(call, &case.input)?;
            to_value(provider.get_recommendations(request.media, request.limit)?)?
        }
        "get_listings" => to_value(provider.get_listings()?)?,
        "get_listing" => {
            let request: ListingRequest = from_input(call, &case.input)?;
            to_value(provider.get_listing(request.listing, request.page)?)?
        }
        "get_filters" => to_value(provider.get_filters()?)?,
        other => {
            return Err(PluginError::Unsupported(format!(
                "unknown test case call `{other}`"
            )))
        }
    };
    Ok(value)
}

fn to_value<T: serde::Serialize>(value: T) -> api::Result<Value> {
    serde_json::to_value(value)
        .map_err(|error| PluginError::Internal(format!("encode fixture result: {error}")))
}

fn from_input<T: serde::de::DeserializeOwned>(call: &str, input: &Value) -> api::Result<T> {
    serde_json::from_value(input.clone())
        .map_err(|error| PluginError::Internal(format!("invalid `{call}` test input: {error}")))
}

/// Recursively compare an expected JSON value against an actual one.
///
/// Objects allow extra keys in `actual`; arrays must have the same length and
/// match element by element; scalars must be equal.
pub fn match_json(expected: &Value, actual: &Value) -> Result<(), String> {
    match (expected, actual) {
        (Value::Object(expected), Value::Object(actual)) => {
            for (key, expected_value) in expected {
                let some = actual
                    .get(key)
                    .ok_or_else(|| format!("missing field `{key}` (expected {expected_value})"))?;
                match_json(expected_value, some)
                    .map_err(|message| format!("field `{key}`: {message}"))?;
            }
            Ok(())
        }
        (Value::Array(expected), Value::Array(actual)) => {
            if expected.len() != actual.len() {
                return Err(format!(
                    "array length mismatch: expected {}, got {}",
                    expected.len(),
                    actual.len()
                ));
            }
            for (index, (expected_value, actual_value)) in
                expected.iter().zip(actual.iter()).enumerate()
            {
                match_json(expected_value, actual_value)
                    .map_err(|message| format!("index {index}: {message}"))?;
            }
            Ok(())
        }
        (Value::Number(expected), Value::Number(actual)) => {
            if expected.as_f64() == actual.as_f64() {
                Ok(())
            } else {
                Err(format!("expected {expected}, got {actual}"))
            }
        }
        (expected, actual) if expected == actual => Ok(()),
        (expected, actual) => Err(format!("expected {expected}, got {actual}")),
    }
}

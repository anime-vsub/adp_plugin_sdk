//! HTML parsing and concise DOM helpers backed by `dom_query`.
//!
//! `dom_query` gives plugins a CSS-selector DOM parser inside the wasm module,
//! so scrapers do not need a host round trip for every element.

use dom_query::{Document, Selection};

/// Parse a full HTML page.
pub fn parse(html: &str) -> Document {
    Document::from(html)
}

/// Parse an HTML fragment as a body document.
pub fn parse_fragment(html: &str) -> Document {
    Document::fragment(html)
}

/// Concise helpers layered over `dom_query::Selection`.
pub trait SelectionExt<'a> {
    /// Trimmed text content of the first matched element.
    fn text_trim(&self) -> String;
    /// Trimmed attribute value of the first matched element.
    fn attr_trim(&self, name: &str) -> Option<String>;
    /// Iterate each matched element by value, e.g. `sel.for_each(|el| ...)`.
    fn for_each<F: FnMut(Selection<'a>)>(&self, f: F);
    /// Collect all matched elements (useful for `for` loops).
    fn elements(&self) -> Vec<Selection<'a>>;
    /// Trimmed texts of every matched element.
    fn texts(&self) -> Vec<String>;
    /// Non-empty attribute values of every matched element.
    fn attrs(&self, name: &str) -> Vec<String>;
    /// First descendant's trimmed text for `selector`.
    fn select_text(&self, selector: &str) -> Option<String>;
    /// First descendant's trimmed attribute for `selector`.
    fn select_attr(&self, selector: &str, name: &str) -> Option<String>;
    /// Resolve a relative URL attribute against `base_url`.
    fn abs_attr(&self, name: &str, base_url: &str) -> Option<String>;
}

impl<'a> SelectionExt<'a> for Selection<'a> {
    fn text_trim(&self) -> String {
        self.text().trim().to_string()
    }

    fn attr_trim(&self, name: &str) -> Option<String> {
        self.attr(name)
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
    }

    fn for_each<F: FnMut(Selection<'a>)>(&self, mut f: F) {
        for element in self {
            f(element);
        }
    }

    fn elements(&self) -> Vec<Selection<'a>> {
        self.iter().collect()
    }

    fn texts(&self) -> Vec<String> {
        self.iter()
            .map(|element| element.text_trim())
            .filter(|text| !text.is_empty())
            .collect()
    }

    fn attrs(&self, name: &str) -> Vec<String> {
        self.iter()
            .filter_map(|element| element.attr_trim(name))
            .collect()
    }

    fn select_text(&self, selector: &str) -> Option<String> {
        let selected = self.select(selector);
        if selected.is_empty() {
            None
        } else {
            let text = selected.text_trim();
            (!text.is_empty()).then_some(text)
        }
    }

    fn select_attr(&self, selector: &str, name: &str) -> Option<String> {
        let selected = self.select(selector);
        if selected.is_empty() {
            None
        } else {
            selected.attr_trim(name)
        }
    }

    fn abs_attr(&self, name: &str, base_url: &str) -> Option<String> {
        self.attr_trim(name)
            .map(|value| resolve_url(base_url, &value))
    }
}

/// Resolve an absolute, protocol-relative, root-relative or relative URL.
pub fn resolve_url(base_url: &str, href: &str) -> String {
    let href = href.trim();
    if href.is_empty() {
        return String::new();
    }
    if href.starts_with("http://") || href.starts_with("https://") {
        return href.to_string();
    }
    let (scheme, rest) = match base_url.split_once("://") {
        Some((scheme, rest)) => (scheme, rest),
        None => return href.to_string(),
    };
    if let Some(stripped) = href.strip_prefix("//") {
        return format!("{scheme}://{stripped}");
    }
    let (host, path) = match rest.split_once('/') {
        Some((host, path)) => (host, format!("/{path}")),
        None => (rest, "/".to_string()),
    };
    if href.starts_with('/') {
        return format!("{scheme}://{host}{href}");
    }
    let base_path = path.split(['?', '#']).next().unwrap_or("/");
    let dir = match base_path.rfind('/') {
        Some(index) => &base_path[..=index],
        None => "/",
    };
    format!("{scheme}://{host}{dir}{href}")
}

/// Strip HTML tags from a snippet (for descriptions that arrive as markup).
pub fn strip_tags(input: &str) -> String {
    let doc = Document::from(input);
    doc.body()
        .map(|body| body.text().trim().to_string())
        .unwrap_or_default()
}

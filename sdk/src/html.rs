//! Host-backed HTML parsing and concise DOM helpers.
//!
//! The HTML5 parser and CSS selector engine live in the app host, exposed via
//! `adp::html_*` imports. Plugins therefore stay tiny and do not bundle
//! `dom_query`/`html5ever` into every `.adp` wasm module.
//!
//! `select` returns an [`Elements`] collection; `select_one` returns
//! `Option<Element>` for a single node. Both expose Aidoku-style mutation
//! helpers such as `set_text`, `set_html`, `set_attr` and `remove_attr`.

use api::{HttpResponse, PluginError, Result, WebViewResponse};
use serde::Serialize;

use crate::ffi;

/// A parsed HTML document (or fragment) owned by the host.
#[derive(Debug, Clone)]
pub struct Document {
    handle: u32,
}

impl Document {
    /// Selects every element matching a CSS selector.
    pub fn select(&self, selector: &str) -> Elements {
        if self.handle == 0 {
            return Elements { handle: 0 };
        }
        Elements {
            handle: select_rpc(self.handle, selector).unwrap_or(0),
        }
    }

    /// Selects the first element matching a CSS selector.
    pub fn select_one(&self, selector: &str) -> Option<Element> {
        self.select(selector).first()
    }

    /// Text content of the whole document.
    pub fn text(&self) -> String {
        if self.handle == 0 {
            return String::new();
        }
        text_rpc(self.handle).unwrap_or_default()
    }

    /// Base URL declared by `parse_with_uri` or a `<base href>` element.
    pub fn base_uri(&self) -> Option<String> {
        if self.handle == 0 {
            return None;
        }
        base_uri_rpc(self.handle).ok().flatten()
    }

    /// The document's `<body>` element, when present.
    pub fn body(&self) -> Option<Element> {
        if self.handle == 0 {
            return None;
        }
        body_rpc(self.handle)
            .ok()
            .flatten()
            .map(|handle| Element { handle })
    }
}

/// A collection of matched DOM nodes, similar to a vector of elements.
#[derive(Debug, Clone)]
pub struct Elements {
    handle: u32,
}

/// Alias kept for older plugin code. It now denotes a collection of matches;
/// use [`Element`] for a single node from [`Elements::first`] or
/// [`Document::select_one`].
pub type Selection = Elements;

impl Elements {
    /// Narrows this selection to descendants matching `selector`.
    pub fn select(&self, selector: &str) -> Elements {
        if self.handle == 0 {
            return Elements { handle: 0 };
        }
        Elements {
            handle: select_rpc(self.handle, selector).unwrap_or(0),
        }
    }

    /// First descendant matching `selector`.
    pub fn select_one(&self, selector: &str) -> Option<Element> {
        self.select(selector).first()
    }

    /// Number of matched nodes.
    pub fn length(&self) -> usize {
        if self.handle == 0 {
            return 0;
        }
        len_rpc(self.handle).unwrap_or(0)
    }

    /// Number of matched nodes (`Vec`-style alias).
    pub fn len(&self) -> usize {
        self.length()
    }

    /// True when no node matches.
    pub fn is_empty(&self) -> bool {
        self.length() == 0
    }

    /// Collect each matched node into a Vec of single elements.
    pub fn elements(&self) -> Vec<Element> {
        (0..self.length())
            .filter_map(|index| self.get(index))
            .collect()
    }

    /// Alias for [`elements`](Self::elements) returning an iterator.
    pub fn iter(&self) -> std::vec::IntoIter<Element> {
        self.elements().into_iter()
    }

    /// First matched node.
    pub fn first(&self) -> Option<Element> {
        self.get(0)
    }

    /// Last matched node.
    pub fn last(&self) -> Option<Element> {
        self.length()
            .checked_sub(1)
            .and_then(|index| self.get(index))
    }

    /// Matched node at `index`.
    pub fn get(&self, index: usize) -> Option<Element> {
        if self.handle == 0 || index >= self.length() {
            return None;
        }
        let handle = node_rpc(self.handle, index as u32).ok()?;
        (handle != 0).then_some(Element { handle })
    }

    /// Map every matched node to an arbitrary value.
    pub fn map<R>(&self, mut f: impl FnMut(Element) -> R) -> Vec<R> {
        self.elements().into_iter().map(&mut f).collect()
    }

    /// Filter and map matched nodes.
    pub fn filter_map<R>(&self, mut f: impl FnMut(Element) -> Option<R>) -> Vec<R> {
        self.elements()
            .into_iter()
            .filter_map(|element| f(element))
            .collect()
    }

    /// First matched node satisfying `predicate`.
    pub fn find(&self, mut predicate: impl FnMut(&Element) -> bool) -> Option<Element> {
        self.elements()
            .into_iter()
            .find(|element| predicate(element))
    }

    /// Visit every matched element.
    pub fn for_each<F: FnMut(Element)>(&self, mut f: F) {
        for element in self.elements() {
            f(element);
        }
    }

    /// Combined text content of all matched nodes.
    pub fn text(&self) -> String {
        if self.handle == 0 {
            return String::new();
        }
        text_rpc(self.handle).unwrap_or_default()
    }

    /// Trimmed text content of the first matched node.
    pub fn text_trim(&self) -> String {
        self.text().trim().to_string()
    }

    /// Trimmed, non-empty texts of every matched node.
    pub fn texts(&self) -> Vec<String> {
        self.elements()
            .iter()
            .map(|element| element.text_trim())
            .filter(|text| !text.is_empty())
            .collect()
    }

    /// Attribute value of the first matched node.
    pub fn attr(&self, name: &str) -> Option<String> {
        if self.handle == 0 {
            return None;
        }
        attr_rpc(self.handle, name).ok().flatten()
    }

    /// Trimmed, non-empty attribute value of the first matched node.
    pub fn attr_trim(&self, name: &str) -> Option<String> {
        self.attr(name)
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
    }

    /// Non-empty attribute values of every matched node.
    pub fn attrs(&self, name: &str) -> Vec<String> {
        self.elements()
            .iter()
            .filter_map(|element| element.attr_trim(name))
            .collect()
    }

    /// Trimmed text of the first matched node.
    pub fn first_text(&self) -> Option<String> {
        let text = self.first()?.text_trim();
        (!text.is_empty()).then_some(text)
    }

    /// Outer HTML of the first matched node.
    pub fn html(&self) -> String {
        if self.handle == 0 {
            return String::new();
        }
        outer_html_rpc(self.handle).unwrap_or_default()
    }

    /// Inner HTML of the first matched node.
    pub fn inner_html(&self) -> String {
        if self.handle == 0 {
            return String::new();
        }
        inner_html_rpc(self.handle).unwrap_or_default()
    }

    /// Raw, untrimmed text content.
    pub fn untrimmed_text(&self) -> String {
        if self.handle == 0 {
            return String::new();
        }
        untrimmed_text_rpc(self.handle).unwrap_or_default()
    }

    /// Direct text of the first node, excluding descendants.
    pub fn own_text(&self) -> String {
        if self.handle == 0 {
            return String::new();
        }
        own_text_rpc(self.handle).unwrap_or_default()
    }

    /// Data contents (script/style text or text node data).
    pub fn data(&self) -> String {
        if self.handle == 0 {
            return String::new();
        }
        data_rpc(self.handle).unwrap_or_default()
    }

    /// Tag name of the first matched node.
    pub fn tag_name(&self) -> Option<String> {
        if self.handle == 0 {
            return None;
        }
        tag_name_rpc(self.handle).ok().flatten()
    }

    /// `id` attribute of the first matched element.
    pub fn id(&self) -> Option<String> {
        if self.handle == 0 {
            return None;
        }
        id_rpc(self.handle).ok().flatten()
    }

    /// `class` attribute of the first matched element.
    pub fn class_name(&self) -> Option<String> {
        if self.handle == 0 {
            return None;
        }
        class_name_rpc(self.handle).ok().flatten()
    }

    /// True when the first matched element has the given class.
    pub fn has_class(&self, class: &str) -> bool {
        if self.handle == 0 {
            return false;
        }
        has_class_rpc(self.handle, class).unwrap_or(false)
    }

    /// True when the first matched element has the given attribute.
    pub fn has_attr(&self, name: &str) -> bool {
        if self.handle == 0 {
            return false;
        }
        has_attr_rpc(self.handle, name).unwrap_or(false)
    }

    /// Base URL declared by parsing or a `<base href>` element.
    pub fn base_uri(&self) -> Option<String> {
        if self.handle == 0 {
            return None;
        }
        base_uri_rpc(self.handle).ok().flatten()
    }

    /// Resolve an attribute against this document's base URI.
    pub fn abs_url(&self, name: &str) -> Option<String> {
        let base = self.base_uri().unwrap_or_default();
        self.attr_trim(name)
            .map(|value| resolve_url(&base, &value))
    }

    /// Resolve an attribute against an explicit base URL.
    pub fn abs_attr(&self, name: &str, base_url: &str) -> Option<String> {
        self.attr_trim(name)
            .map(|value| resolve_url(base_url, &value))
    }

    /// First matched node's trimmed text for a descendant selector.
    pub fn select_text(&self, selector: &str) -> Option<String> {
        self.select(selector).first_text()
    }

    /// First descendant's trimmed attribute for `selector`.
    pub fn select_attr(&self, selector: &str, name: &str) -> Option<String> {
        self.select_one(selector)?.attr_trim(name)
    }

    /// Parent of the first matched node.
    pub fn parent(&self) -> Option<Element> {
        self.traverse(ffi::html_parent_call).map(|handle| Element { handle })
    }

    /// Next element sibling of the first matched node.
    pub fn next(&self) -> Option<Element> {
        self.traverse(ffi::html_next_call).map(|handle| Element { handle })
    }

    /// Previous element sibling of the first matched node.
    pub fn previous(&self) -> Option<Element> {
        self.traverse(ffi::html_previous_call)
            .map(|handle| Element { handle })
    }

    /// Element children of the first matched node.
    pub fn children(&self) -> Elements {
        Elements {
            handle: self.traverse(ffi::html_children_call).unwrap_or(0),
        }
    }

    fn traverse(&self, rpc: fn(&[u8], &mut [u8]) -> i32) -> Option<u32> {
        if self.handle == 0 {
            return None;
        }
        let input = handle_args(self.handle).ok()?;
        ffi::call_host::<Option<u32>>(&input, rpc).ok().flatten()
    }

    /// Replace the contents of matched nodes with text.
    pub fn set_text(&self, text: &str) -> Result<()> {
        mutate_str(self.handle, "text", text, ffi::html_set_text_call)
    }

    /// Replace the contents of matched nodes with parsed HTML.
    pub fn set_html(&self, html: &str) -> Result<()> {
        mutate_str(self.handle, "html", html, ffi::html_set_html_call)
    }

    /// Append HTML inside matched nodes.
    pub fn append(&self, html: &str) -> Result<()> {
        mutate_str(self.handle, "html", html, ffi::html_append_call)
    }

    /// Prepend HTML inside matched nodes.
    pub fn prepend(&self, html: &str) -> Result<()> {
        mutate_str(self.handle, "html", html, ffi::html_prepend_call)
    }

    /// Remove matched nodes from their parent.
    pub fn remove(&self) -> Result<()> {
        mutate_no_arg(self.handle, ffi::html_remove_call)
    }

    /// Set an attribute on matched nodes.
    pub fn set_attr(&self, name: &str, value: &str) -> Result<()> {
        mutate_attr(self.handle, name, Some(value), ffi::html_set_attr_call)
    }

    /// Remove an attribute from matched nodes.
    pub fn remove_attr(&self, name: &str) -> Result<()> {
        mutate_attr(self.handle, name, None, ffi::html_remove_attr_call)
    }

    /// Add a class to matched nodes.
    pub fn add_class(&self, class: &str) -> Result<()> {
        mutate_str(self.handle, "class", class, ffi::html_add_class_call)
    }

    /// Remove a class from matched nodes.
    pub fn remove_class(&self, class: &str) -> Result<()> {
        mutate_str(self.handle, "class", class, ffi::html_remove_class_call)
    }
}

impl IntoIterator for Elements {
    type Item = Element;
    type IntoIter = std::vec::IntoIter<Element>;

    fn into_iter(self) -> Self::IntoIter {
        self.elements().into_iter()
    }
}

/// One matched DOM element (or text node) owned by the host.
#[derive(Debug, Clone)]
pub struct Element {
    handle: u32,
}

impl Element {
    /// True when the element handle is empty.
    pub fn is_empty(&self) -> bool {
        self.handle == 0
    }

    /// Atomize this single element into a collection.
    pub fn to_elements(&self) -> Elements {
        Elements {
            handle: self.handle,
        }
    }

    /// Narrows this element to descendants matching `selector`.
    pub fn select(&self, selector: &str) -> Elements {
        self.to_elements().select(selector)
    }

    /// First descendant matching `selector`.
    pub fn select_one(&self, selector: &str) -> Option<Element> {
        self.select(selector).first()
    }

    /// First descendant's trimmed text for `selector`.
    pub fn select_text(&self, selector: &str) -> Option<String> {
        self.select(selector).first_text()
    }

    /// First descendant's trimmed attribute for `selector`.
    pub fn select_attr(&self, selector: &str, name: &str) -> Option<String> {
        self.select_one(selector)?.attr_trim(name)
    }

    /// Combined text content.
    pub fn text(&self) -> String {
        self.to_elements().text()
    }

    /// Trimmed text content.
    pub fn text_trim(&self) -> String {
        self.text().trim().to_string()
    }

    /// Attribute value.
    pub fn attr(&self, name: &str) -> Option<String> {
        self.to_elements().attr(name)
    }

    /// Trimmed, non-empty attribute value.
    pub fn attr_trim(&self, name: &str) -> Option<String> {
        self.to_elements().attr_trim(name)
    }

    /// Outer HTML.
    pub fn html(&self) -> String {
        self.to_elements().html()
    }

    /// Inner HTML.
    pub fn inner_html(&self) -> String {
        self.to_elements().inner_html()
    }

    /// Raw, untrimmed text content.
    pub fn untrimmed_text(&self) -> String {
        self.to_elements().untrimmed_text()
    }

    /// Direct text excluding descendants.
    pub fn own_text(&self) -> String {
        self.to_elements().own_text()
    }

    /// Data contents (script/style text or text node data).
    pub fn data(&self) -> String {
        self.to_elements().data()
    }

    /// Tag name.
    pub fn tag_name(&self) -> Option<String> {
        self.to_elements().tag_name()
    }

    /// `id` attribute.
    pub fn id(&self) -> Option<String> {
        self.to_elements().id()
    }

    /// `class` attribute.
    pub fn class_name(&self) -> Option<String> {
        self.to_elements().class_name()
    }

    /// True when the element has the given class.
    pub fn has_class(&self, class: &str) -> bool {
        self.to_elements().has_class(class)
    }

    /// True when the element has the given attribute.
    pub fn has_attr(&self, name: &str) -> bool {
        self.to_elements().has_attr(name)
    }

    /// Base URL declared by parsing or a `<base href>` element.
    pub fn base_uri(&self) -> Option<String> {
        self.to_elements().base_uri()
    }

    /// Resolve an attribute against this document's base URI.
    pub fn abs_url(&self, name: &str) -> Option<String> {
        self.to_elements().abs_url(name)
    }

    /// Resolve an attribute against an explicit base URL.
    pub fn abs_attr(&self, name: &str, base_url: &str) -> Option<String> {
        self.to_elements().abs_attr(name, base_url)
    }

    /// Parent element.
    pub fn parent(&self) -> Option<Element> {
        self.to_elements().parent()
    }

    /// Next element sibling.
    pub fn next(&self) -> Option<Element> {
        self.to_elements().next()
    }

    /// Previous element sibling.
    pub fn previous(&self) -> Option<Element> {
        self.to_elements().previous()
    }

    /// Element children.
    pub fn children(&self) -> Elements {
        self.to_elements().children()
    }

    /// Replace contents with text.
    pub fn set_text(&self, text: &str) -> Result<()> {
        self.to_elements().set_text(text)
    }

    /// Replace contents with parsed HTML.
    pub fn set_html(&self, html: &str) -> Result<()> {
        self.to_elements().set_html(html)
    }

    /// Append HTML inside this element.
    pub fn append(&self, html: &str) -> Result<()> {
        self.to_elements().append(html)
    }

    /// Prepend HTML inside this element.
    pub fn prepend(&self, html: &str) -> Result<()> {
        self.to_elements().prepend(html)
    }

    /// Remove this element from its parent.
    pub fn remove(&self) -> Result<()> {
        self.to_elements().remove()
    }

    /// Set an attribute.
    pub fn set_attr(&self, name: &str, value: &str) -> Result<()> {
        self.to_elements().set_attr(name, value)
    }

    /// Remove an attribute.
    pub fn remove_attr(&self, name: &str) -> Result<()> {
        self.to_elements().remove_attr(name)
    }

    /// Add a class.
    pub fn add_class(&self, class: &str) -> Result<()> {
        self.to_elements().add_class(class)
    }

    /// Remove a class.
    pub fn remove_class(&self, class: &str) -> Result<()> {
        self.to_elements().remove_class(class)
    }
}

fn mutate_str(
    handle: u32,
    field: &'static str,
    value: &str,
    rpc: fn(&[u8], &mut [u8]) -> i32,
) -> Result<()> {
    if handle == 0 {
        return Ok(());
    }
    let input = serde_json::to_vec(&serde_json::json!({
        "handle": handle,
        field: value,
    }))
    .map_err(|e| PluginError::Internal(format!("encode HTML request: {e}")))?;
    ffi::call_host(&input, rpc)
}

fn mutate_no_arg(handle: u32, rpc: fn(&[u8], &mut [u8]) -> i32) -> Result<()> {
    if handle == 0 {
        return Ok(());
    }
    ffi::call_host(&handle_args(handle)?, rpc)
}

fn mutate_attr(
    handle: u32,
    name: &str,
    value: Option<&str>,
    rpc: fn(&[u8], &mut [u8]) -> i32,
) -> Result<()> {
    if handle == 0 {
        return Ok(());
    }
    let input = match value {
        Some(value) => serde_json::to_vec(&AttrSetArgs {
            handle,
            name,
            value,
        }),
        None => serde_json::to_vec(&AttrArgs { handle, name }),
    }
    .map_err(|e| PluginError::Internal(format!("encode HTML request: {e}")))?;
    ffi::call_host(&input, rpc)
}

impl From<&str> for Document {
    fn from(html: &str) -> Self {
        parse(html)
    }
}

impl From<String> for Document {
    fn from(html: String) -> Self {
        parse(&html)
    }
}

impl From<HttpResponse> for Document {
    fn from(response: HttpResponse) -> Self {
        response.html()
    }
}

impl From<&HttpResponse> for Document {
    fn from(response: &HttpResponse) -> Self {
        response.html()
    }
}

impl From<WebViewResponse> for Document {
    fn from(response: WebViewResponse) -> Self {
        response.html()
    }
}

impl From<&WebViewResponse> for Document {
    fn from(response: &WebViewResponse) -> Self {
        response.html()
    }
}

/// Ergonomic helpers on host HTTP responses.
pub trait HttpResponseExt {
    /// Parse the response body into a host-backed HTML document, using the
    /// final (post-redirect) URL as base URI for relative links.
    fn html(&self) -> Document;

    /// Trimmed response body text.
    fn text(&self) -> String;

    /// Parse the response body as JSON.
    fn json<T: serde::de::DeserializeOwned>(&self) -> Result<T>;
}

impl HttpResponseExt for HttpResponse {
    fn html(&self) -> Document {
        if self.final_url.is_empty() {
            parse(&self.body)
        } else {
            parse_with_uri(&self.body, &self.final_url)
        }
    }

    fn text(&self) -> String {
        self.body.trim().to_string()
    }

    fn json<T: serde::de::DeserializeOwned>(&self) -> Result<T> {
        serde_json::from_str(&self.body)
            .map_err(|error| PluginError::Parse(format!("invalid JSON response: {error}")))
    }
}

/// Ergonomic helpers on WebView results.
pub trait WebViewResponseExt {
    /// Parse the rendered page as a host-backed HTML document.
    fn html(&self) -> Document;

    /// Decode the script result as a typed value.
    fn json<T: serde::de::DeserializeOwned>(&self) -> Option<T>;
}

impl WebViewResponseExt for WebViewResponse {
    fn html(&self) -> Document {
        if self.url.is_empty() {
            parse(&self.html)
        } else {
            parse_with_uri(&self.html, &self.url)
        }
    }

    fn json<T: serde::de::DeserializeOwned>(&self) -> Option<T> {
        self.value::<T>()
    }
}

/// Parse a full HTML page in the host.
pub fn parse(html: &str) -> Document {
    parse_rpc(html, false)
}

/// Parse an HTML fragment in the host.
pub fn parse_fragment(html: &str) -> Document {
    parse_rpc(html, true)
}

/// Parse a full HTML page with an explicit base URL.
pub fn parse_with_uri(html: &str, base_uri: &str) -> Document {
    parse_uri_rpc(html, base_uri, false)
}

/// Parse an HTML fragment with an explicit base URL.
pub fn parse_fragment_with_uri(html: &str, base_uri: &str) -> Document {
    parse_uri_rpc(html, base_uri, true)
}

fn parse_rpc(html: &str, fragment: bool) -> Document {
    let result = ffi::call_host::<u32>(html.as_bytes(), |input, out| {
        ffi::html_parse_call(input, i32::from(fragment), out)
    });
    Document {
        handle: result.unwrap_or(0),
    }
}

fn parse_uri_rpc(html: &str, base_uri: &str, fragment: bool) -> Document {
    let result = ffi::call_host::<u32>(html.as_bytes(), |input, out| {
        ffi::html_parse_uri_call(input, base_uri.as_bytes(), i32::from(fragment), out)
    });
    Document {
        handle: result.unwrap_or(0),
    }
}

/// Escape HTML special characters.
pub fn escape(text: &str) -> String {
    escape_rpc(text).unwrap_or_default()
}

/// Decode common HTML entities.
pub fn unescape(text: &str) -> String {
    unescape_rpc(text).unwrap_or_default()
}

#[derive(Serialize)]
struct SelectArgs<'a> {
    handle: u32,
    selector: &'a str,
}

fn select_rpc(handle: u32, selector: &str) -> Result<u32> {
    let input = serde_json::to_vec(&SelectArgs { handle, selector })
        .map_err(|e| PluginError::Internal(format!("encode select request: {e}")))?;
    ffi::call_host(&input, ffi::html_select_call)
}

#[derive(Serialize)]
struct HandleArgs {
    handle: u32,
}

fn handle_args(handle: u32) -> Result<Vec<u8>> {
    serde_json::to_vec(&HandleArgs { handle })
        .map_err(|e| PluginError::Internal(format!("encode HTML request: {e}")))
}

fn len_rpc(handle: u32) -> Result<usize> {
    ffi::call_host(&handle_args(handle)?, ffi::html_len_call)
}

fn text_rpc(handle: u32) -> Result<String> {
    ffi::call_host(&handle_args(handle)?, ffi::html_text_call)
}

fn outer_html_rpc(handle: u32) -> Result<String> {
    ffi::call_host(&handle_args(handle)?, ffi::html_outer_html_call)
}

#[derive(Serialize)]
struct NodeArgs {
    handle: u32,
    index: u32,
}

fn node_rpc(handle: u32, index: u32) -> Result<u32> {
    let input = serde_json::to_vec(&NodeArgs { handle, index })
        .map_err(|e| PluginError::Internal(format!("encode node request: {e}")))?;
    ffi::call_host(&input, ffi::html_node_call)
}

#[derive(Serialize)]
struct AttrArgs<'a> {
    handle: u32,
    name: &'a str,
}

#[derive(Serialize)]
struct AttrSetArgs<'a> {
    handle: u32,
    name: &'a str,
    value: &'a str,
}

#[derive(Serialize)]
struct ClassArgs<'a> {
    handle: u32,
    class: &'a str,
}

#[derive(Serialize)]
struct ValueArgs<'a> {
    text: &'a str,
}

fn attr_rpc(handle: u32, name: &str) -> Result<Option<String>> {
    let input = serde_json::to_vec(&AttrArgs { handle, name })
        .map_err(|e| PluginError::Internal(format!("encode attr request: {e}")))?;
    ffi::call_host(&input, ffi::html_attr_call)
}

fn inner_html_rpc(handle: u32) -> Result<String> {
    ffi::call_host(&handle_args(handle)?, ffi::html_inner_html_call)
}

fn untrimmed_text_rpc(handle: u32) -> Result<String> {
    ffi::call_host(&handle_args(handle)?, ffi::html_untrimmed_text_call)
}

fn own_text_rpc(handle: u32) -> Result<String> {
    ffi::call_host(&handle_args(handle)?, ffi::html_own_text_call)
}

fn data_rpc(handle: u32) -> Result<String> {
    ffi::call_host(&handle_args(handle)?, ffi::html_data_call)
}

fn tag_name_rpc(handle: u32) -> Result<Option<String>> {
    ffi::call_host(&handle_args(handle)?, ffi::html_tag_name_call)
}

fn id_rpc(handle: u32) -> Result<Option<String>> {
    ffi::call_host(&handle_args(handle)?, ffi::html_id_call)
}

fn class_name_rpc(handle: u32) -> Result<Option<String>> {
    ffi::call_host(&handle_args(handle)?, ffi::html_class_name_call)
}

fn base_uri_rpc(handle: u32) -> Result<Option<String>> {
    ffi::call_host(&handle_args(handle)?, ffi::html_base_uri_call)
}

fn body_rpc(handle: u32) -> Result<Option<u32>> {
    ffi::call_host(&handle_args(handle)?, ffi::html_body_call)
}

fn has_class_rpc(handle: u32, class: &str) -> Result<bool> {
    let input = serde_json::to_vec(&ClassArgs { handle, class })
        .map_err(|e| PluginError::Internal(format!("encode HTML request: {e}")))?;
    ffi::call_host(&input, ffi::html_has_class_call)
}

fn has_attr_rpc(handle: u32, name: &str) -> Result<bool> {
    let input = serde_json::to_vec(&AttrArgs { handle, name })
        .map_err(|e| PluginError::Internal(format!("encode HTML request: {e}")))?;
    ffi::call_host(&input, ffi::html_has_attr_call)
}

fn escape_rpc(text: &str) -> Result<String> {
    let input = serde_json::to_vec(&ValueArgs { text })
        .map_err(|e| PluginError::Internal(format!("encode HTML request: {e}")))?;
    ffi::call_host(&input, ffi::html_escape_call)
}

fn unescape_rpc(text: &str) -> Result<String> {
    let input = serde_json::to_vec(&ValueArgs { text })
        .map_err(|e| PluginError::Internal(format!("encode HTML request: {e}")))?;
    ffi::call_host(&input, ffi::html_unescape_call)
}

/// Backwards-compatible helper trait layered over [`Elements`] and [`Element`].
pub trait SelectionExt {
    fn text_trim(&self) -> String;
    fn attr_trim(&self, name: &str) -> Option<String>;
    fn for_each<F: FnMut(Element)>(&self, f: F);
    fn elements(&self) -> Vec<Element>;
    fn texts(&self) -> Vec<String>;
    fn attrs(&self, name: &str) -> Vec<String>;
    fn first_text(&self) -> Option<String>;
    fn select_text(&self, selector: &str) -> Option<String>;
    fn select_attr(&self, selector: &str, name: &str) -> Option<String>;
    fn abs_attr(&self, name: &str, base_url: &str) -> Option<String>;
}

impl SelectionExt for Elements {
    fn text_trim(&self) -> String {
        Elements::text_trim(self)
    }
    fn attr_trim(&self, name: &str) -> Option<String> {
        Elements::attr_trim(self, name)
    }
    fn for_each<F: FnMut(Element)>(&self, f: F) {
        Elements::for_each(self, f)
    }
    fn elements(&self) -> Vec<Element> {
        Elements::elements(self)
    }
    fn texts(&self) -> Vec<String> {
        Elements::texts(self)
    }
    fn attrs(&self, name: &str) -> Vec<String> {
        Elements::attrs(self, name)
    }
    fn first_text(&self) -> Option<String> {
        Elements::first_text(self)
    }
    fn select_text(&self, selector: &str) -> Option<String> {
        Elements::select_text(self, selector)
    }
    fn select_attr(&self, selector: &str, name: &str) -> Option<String> {
        Elements::select_attr(self, selector, name)
    }
    fn abs_attr(&self, name: &str, base_url: &str) -> Option<String> {
        Elements::abs_attr(self, name, base_url)
    }
}

impl SelectionExt for Element {
    fn text_trim(&self) -> String {
        Element::text_trim(self)
    }
    fn attr_trim(&self, name: &str) -> Option<String> {
        Element::attr_trim(self, name)
    }
    fn for_each<F: FnMut(Element)>(&self, mut f: F) {
        f(self.clone());
    }
    fn elements(&self) -> Vec<Element> {
        vec![self.clone()]
    }
    fn texts(&self) -> Vec<String> {
        let text = self.text_trim();
        (!text.is_empty()).then_some(text).into_iter().collect()
    }
    fn attrs(&self, name: &str) -> Vec<String> {
        self.attr_trim(name).into_iter().collect()
    }
    fn first_text(&self) -> Option<String> {
        let text = self.text_trim();
        (!text.is_empty()).then_some(text)
    }
    fn select_text(&self, selector: &str) -> Option<String> {
        Element::select_text(self, selector)
    }
    fn select_attr(&self, selector: &str, name: &str) -> Option<String> {
        Element::select_attr(self, selector, name)
    }
    fn abs_attr(&self, name: &str, base_url: &str) -> Option<String> {
        Element::abs_attr(self, name, base_url)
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
    parse_fragment(input).text().trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_relative_urls() {
        assert_eq!(
            resolve_url("https://a.test/path/page", "x.html"),
            "https://a.test/path/x.html"
        );
        assert_eq!(
            resolve_url("https://a.test/p", "//cdn.test/a"),
            "https://cdn.test/a"
        );
    }
}

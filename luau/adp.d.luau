-- Type definitions for ani_dub Luau source plugins.
-- Pass this file to `luau-analyze --definitions adp-sdk/luau/adp.d.luau`
-- (or add it to your editor's Luau definitions) for host API completion.

type Html = {
	select: (self: Html, selector: string) -> Html,
	select_one: (self: Html, selector: string) -> Html,
	first: (self: Html) -> Html,
	last: (self: Html) -> Html,
	parent: (self: Html) -> Html,
	next: (self: Html) -> Html,
	previous: (self: Html) -> Html,
	body: (self: Html) -> Html,
	children: (self: Html) -> Html,
	get: (self: Html, index: number) -> Html,
	text: (self: Html) -> string,
	untrimmed_text: (self: Html) -> string,
	own_text: (self: Html) -> string,
	data: (self: Html) -> string,
	html: (self: Html) -> string,
	inner_html: (self: Html) -> string,
	text_trim: (self: Html) -> string,
	first_text: (self: Html) -> string?,
	attr: (self: Html, name: string) -> string?,
	attr_trim: (self: Html, name: string) -> string?,
	has_attr: (self: Html, name: string) -> boolean,
	has_class: (self: Html, className: string) -> boolean,
	tag_name: (self: Html) -> string?,
	id: (self: Html) -> string?,
	class_name: (self: Html) -> string?,
	base_uri: (self: Html) -> string?,
	len: (self: Html) -> number,
	is_empty: (self: Html) -> boolean,
	texts: (self: Html) -> { string },
	attrs: (self: Html, name: string) -> { string },
	select_text: (self: Html, selector: string) -> string?,
	select_attr: (self: Html, selector: string, name: string) -> string?,
	set_text: (self: Html, value: string) -> Html,
	set_html: (self: Html, value: string) -> Html,
	append: (self: Html, value: string) -> Html,
	prepend: (self: Html, value: string) -> Html,
	add_class: (self: Html, value: string) -> Html,
	remove_class: (self: Html, value: string) -> Html,
	set_attr: (self: Html, name: string, value: string) -> Html,
	remove_attr: (self: Html, name: string) -> Html,
	remove: (self: Html) -> Html,
}

type Request = {
	method: (self: Request, method: string) -> Request,
	header: (self: Request, name: string, value: string) -> Request,
	body: (self: Request, body: string) -> Request,
	timeout: (self: Request, timeoutMs: number) -> Request,
	send: (self: Request) -> HttpResponse,
}

type HttpResponse = {
	status: (self: HttpResponse) -> number,
	url: (self: HttpResponse) -> string,
	final_url: (self: HttpResponse) -> string,
	status_ok: (self: HttpResponse) -> boolean,
	is_success: (self: HttpResponse) -> boolean,
	body: (self: HttpResponse) -> string,
	text: (self: HttpResponse) -> string,
	header: (self: HttpResponse, name: string) -> string?,
	html: (self: HttpResponse) -> Html,
	json: (self: HttpResponse) -> any,
	value: (self: HttpResponse) -> any,
}

type Http = {
	get: (url: string) -> HttpResponse,
	request: ((url: string) | (method: string, url: string)) -> Request,
	post: (url: string, body: string?) -> Request,
	send: ((url: string) | (request: { [string]: any })) -> any,
}

type HttpRequest = {
	url: string,
	method: string?,
	headers: { [string]: string }?,
	body: string?,
	timeout_ms: number?,
}

declare http: Http
declare function http_get(url: string): HttpResponse
declare function request(url: string): Request
declare function request(method: string, url: string): Request
declare function http_request(url: string): Request
declare function http_request(request: HttpRequest): any
declare function http_request_method(method: string, url: string): Request

declare function parse_html(html: string): Html
declare function parse_html_with_uri(html: string, uri: string): Html
declare function parse_fragment(html: string): Html
declare function html_escape(text: string): string
declare function html_unescape(text: string): string

declare function log(level: string?, message: string): ()
declare function print(...: any): ()
declare function cache_get(key: string): string?
declare function cache_set(key: string, value: string): ()
declare function defaults_get(key: string): string?
declare function defaults_set(key: string, value: string): ()
declare function defaults_delete(key: string): ()
declare function now_ms(): number
declare function now_secs(): number
declare function parse_date(input: string, format: string?): number?

declare function js_eval(script: string): string
declare function js_context_new(name: string?): number
declare function js_context_eval(handle: number, script: string): string
declare function js_context_set(handle: number, name: string, value: any): ()
declare function js_context_close(handle: number): ()
declare function webview_request(request: { [string]: any }): any

-- Entry points invoked by the host. Implement the ones your source supports.
declare function get_home(): any
declare function search(query: any): any
declare function get_listings(): any
declare function get_listing(listing: any, page: any): any
declare function get_filters(): any
declare function get_update_detail(media: any, updateDetails: boolean, updateEpisodes: boolean): any
declare function get_recommendations(media: any, limit: number): any
declare function resolve_stream(request: any): any

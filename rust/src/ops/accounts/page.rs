//! The one page every accounts screen is: a card signed with the service's name, a heading, a lead,
//! and what the person can do there. The headers follow from what it does.

use axum::{
	http::{HeaderValue, StatusCode, header},
	response::{Html, IntoResponse, Response},
};

/// Palette of `web_std/ev.css`, in hex: the page loads no sheet (CSP), nor a font, so Inter only where installed.
const STYLE: &str = "\
:root{color-scheme:dark light;--bg:#070d18;--card:#16233c;--ink:#e6e1d3;--dim:#a9b3c6;--line:#26375c;--cta:#128377;--cta-hover:#2a9d8f;--on-cta:#fff;--link:#2a9d8f}\
@media(prefers-color-scheme:light){:root{--bg:#eef2f7;--card:#fff;--ink:#0d1526;--dim:#4a5873;--line:#d5dce8;--link:#0f6d63}}\
*{box-sizing:border-box}\
body{margin:0;min-height:100vh;display:flex;align-items:center;justify-content:center;padding:16px;background:var(--bg);color:var(--ink);font:16px/1.5 Inter,system-ui,-apple-system,'Segoe UI',Roboto,sans-serif}\
main{width:100%;max-width:420px;padding:32px 24px;background:var(--card);border:1px solid var(--line);border-radius:16px;text-align:center}\
.brand{margin:0 0 20px;font-size:13px;font-weight:600;letter-spacing:.04em;color:var(--link)}\
h1{margin:0 0 8px;font-size:22px;line-height:1.3;font-weight:600}\
p{margin:0 0 24px;color:var(--dim)}\
button,a.button{width:100%;height:48px;border:0;border-radius:10px;background:var(--cta);color:var(--on-cta);font:inherit;font-weight:600;cursor:pointer}\
button:hover,a.button:hover{background:var(--cta-hover)}\
button:focus-visible,a:focus-visible{outline:2px solid var(--link);outline-offset:2px}\
a{display:inline-block;margin-top:16px;padding:4px 8px;color:var(--link);text-decoration:none}\
a:hover{text-decoration:underline}\
a.button{display:flex;align-items:center;justify-content:center;margin:0;padding:0;text-decoration:none}\
a.button+a.button{margin-top:12px}";

pub struct Page<'a> {
	pub lang: &'a str,
	pub brand: &'a str,
	pub title: &'a str,
	pub lead: &'a [Span<'a>],
	pub act: Act<'a>,
}
impl Page<'_> {
	pub fn render(&self, status: StatusCode) -> Response {
		let lead: String = self
			.lead
			.iter()
			.map(|span| match span {
				Span::Text(text) => escape(text),
				Span::Bold(text) => format!("<b>{}</b>", escape(text)),
			})
			.collect();
		let (act, form_action) = match &self.act {
			Act::Confirm {
				action,
				fields,
				button,
				cancel: (href, label),
				lands,
			} => {
				assert!(lands.bytes().all(|b| b.is_ascii_graphic() && b != b';' && b != b','), "one CSP source: {lands}");
				let hidden: String = fields
					.iter()
					.map(|(name, value)| format!("<input type=\"hidden\" name=\"{}\" value=\"{}\">", escape(name), escape(value)))
					.collect();
				(
					format!(
						"<form method=\"post\" action=\"{}\">{hidden}<button type=\"submit\">{}</button></form>\n<a href=\"{}\">{}</a>",
						escape(action),
						escape(button),
						escape(href),
						escape(label)
					),
					format!("'self' {lands}"),
				)
			}
			Act::Choose(links) => (
				links
					.iter()
					.map(|(href, label)| format!("<a class=\"button\" href=\"{}\">{}</a>", escape(href), escape(label)))
					.collect(),
				"'none'".to_owned(),
			),
			Act::Leave { href, label } => (format!("<a href=\"{}\">{}</a>", escape(href), escape(label)), "'none'".to_owned()),
		};
		let (lang, brand, title) = (escape(self.lang), escape(self.brand), escape(self.title));
		let body = format!(
			"<!doctype html><html lang=\"{lang}\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
			 <meta name=\"color-scheme\" content=\"dark light\"><title>{title}</title><style>{STYLE}</style></head>\n\
			 <body><main><p class=\"brand\">{brand}</p><h1>{title}</h1><p>{lead}</p>\n{act}</main></body></html>"
		);
		// `style-src 'unsafe-inline'` is for the page's own <style>: what a request brings lands only escaped.
		let csp = format!("default-src 'none'; style-src 'unsafe-inline'; form-action {form_action}; frame-ancestors 'none'");
		(
			status,
			[
				(header::CONTENT_SECURITY_POLICY, HeaderValue::from_str(&csp).expect("asserted printable above")),
				(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY")),
				(header::CACHE_CONTROL, HeaderValue::from_static("no-store")),
				(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer")),
			],
			Html(body),
		)
			.into_response()
	}
}

pub enum Span<'a> {
	Text(&'a str),
	Bold(&'a str),
}

pub enum Act<'a> {
	/// A form posting `fields` (hidden) to `action`, and a way back.
	Confirm {
		action: &'a str,
		fields: &'a [(&'a str, &'a str)],
		button: &'a str,
		/// `(href, label)`.
		cancel: (&'a str, &'a str),
		/// The CSP source of where the form's answer redirects: browsers hold that redirect to `form-action` too.
		lands: &'a str,
	},
	/// `(href, label)` links drawn as buttons.
	Choose(&'a [(String, String)]),
	/// A refusal or a notice: one link away.
	Leave { href: &'a str, label: &'a str },
}

/// Text for HTML, a double-quoted attribute's value included.
pub(super) fn escape(raw: &str) -> String {
	let mut out = String::with_capacity(raw.len());
	for c in raw.chars() {
		match c {
			'&' => out.push_str("&amp;"),
			'"' => out.push_str("&quot;"),
			'\'' => out.push_str("&#39;"),
			'<' => out.push_str("&lt;"),
			'>' => out.push_str("&gt;"),
			c => out.push(c),
		}
	}
	out
}

#[cfg(test)]
mod tests {
	#[test]
	fn an_attribute_value_cannot_close_its_quotes() {
		assert_eq!(super::escape(r#"/a"><script>&'"#), "/a&quot;&gt;&lt;script&gt;&amp;&#39;");
	}
}

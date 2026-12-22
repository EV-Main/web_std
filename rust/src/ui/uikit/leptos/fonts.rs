use leptos::prelude::*;

/// Self-hosted brand webfonts (Inter + Playfair Display), the families named by
/// the `--font-sans` / `--font-serif` token chains in `tokens.css`. Render once
/// near the app root: it puts the `@font-face` rules over the WOFF2 subsets into
/// the document head through `leptos_meta` (so the host provides its
/// `MetaContext`, as for any head tag).
///
/// Leptos has no asset pipeline to collect the files the way Dioxus's `asset!`
/// does, so the consumer serves [`FONT_FILES`] under `base` (e.g. `"/fonts"`),
/// and the rules point there.
#[component]
pub fn Fonts(#[prop(into)] base: String) -> impl IntoView {
	let css = crate::ui::uikit::core::font_face_css(|file| format!("{base}/{file}"));
	view! { <leptos_meta::Style>{css}</leptos_meta::Style> }
}

/// The files [`Fonts`] points at, by the name it expects under its `base`.
pub static FONT_FILES: [(&str, &[u8]); 22] = [
	("Inter-latin.woff2", include_bytes!("../core/fonts/Inter-latin.woff2")),
	("Inter-latin-ext.woff2", include_bytes!("../core/fonts/Inter-latin-ext.woff2")),
	("Inter-vietnamese.woff2", include_bytes!("../core/fonts/Inter-vietnamese.woff2")),
	("Inter-cyrillic.woff2", include_bytes!("../core/fonts/Inter-cyrillic.woff2")),
	("Inter-cyrillic-ext.woff2", include_bytes!("../core/fonts/Inter-cyrillic-ext.woff2")),
	("Inter-greek.woff2", include_bytes!("../core/fonts/Inter-greek.woff2")),
	("Inter-greek-ext.woff2", include_bytes!("../core/fonts/Inter-greek-ext.woff2")),
	("Inter-Italic-latin.woff2", include_bytes!("../core/fonts/Inter-Italic-latin.woff2")),
	("Inter-Italic-latin-ext.woff2", include_bytes!("../core/fonts/Inter-Italic-latin-ext.woff2")),
	("Inter-Italic-vietnamese.woff2", include_bytes!("../core/fonts/Inter-Italic-vietnamese.woff2")),
	("Inter-Italic-cyrillic.woff2", include_bytes!("../core/fonts/Inter-Italic-cyrillic.woff2")),
	("Inter-Italic-cyrillic-ext.woff2", include_bytes!("../core/fonts/Inter-Italic-cyrillic-ext.woff2")),
	("Inter-Italic-greek.woff2", include_bytes!("../core/fonts/Inter-Italic-greek.woff2")),
	("Inter-Italic-greek-ext.woff2", include_bytes!("../core/fonts/Inter-Italic-greek-ext.woff2")),
	("PlayfairDisplay-latin.woff2", include_bytes!("../core/fonts/PlayfairDisplay-latin.woff2")),
	("PlayfairDisplay-latin-ext.woff2", include_bytes!("../core/fonts/PlayfairDisplay-latin-ext.woff2")),
	("PlayfairDisplay-vietnamese.woff2", include_bytes!("../core/fonts/PlayfairDisplay-vietnamese.woff2")),
	("PlayfairDisplay-cyrillic.woff2", include_bytes!("../core/fonts/PlayfairDisplay-cyrillic.woff2")),
	("PlayfairDisplay-Italic-latin.woff2", include_bytes!("../core/fonts/PlayfairDisplay-Italic-latin.woff2")),
	("PlayfairDisplay-Italic-latin-ext.woff2", include_bytes!("../core/fonts/PlayfairDisplay-Italic-latin-ext.woff2")),
	("PlayfairDisplay-Italic-vietnamese.woff2", include_bytes!("../core/fonts/PlayfairDisplay-Italic-vietnamese.woff2")),
	("PlayfairDisplay-Italic-cyrillic.woff2", include_bytes!("../core/fonts/PlayfairDisplay-Italic-cyrillic.woff2")),
];

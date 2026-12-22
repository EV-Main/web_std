use dioxus::prelude::*;

/// Self-hosted brand webfonts (Inter + Playfair Display), the families named by
/// the `--font-sans` / `--font-serif` token chains in `tokens.css`. Render once
/// near the app root: it injects the `@font-face` rules over the bundled variable
/// WOFF2 subsets, one per unicode range so a page fetches only the ranges its text
/// uses (collected into the consumer's `dx` asset bundle via `asset!`), so a
/// Dioxus consumer gets the right typography out of the gate — no CDN, no
/// per-project staging, identical offline / behind a CSP.
///
/// The Next.js landing supplies the same families through `next/font`; this is the
/// Rust-side equivalent. Variable fonts, so one face per style and range spans the axis.
///
/// #105 cut this on the argument that brand assets are not a UI kit's business.
/// The argument is sound and the move was not: nothing else shipped the faces, so
/// the `--font-*` chains in `tokens.css` went on naming "Inter" with no
/// `@font-face` behind it and every Dioxus consumer silently fell through to
/// `ui-sans-serif`. It stays here until there is somewhere for it to go.
#[component]
pub fn Fonts() -> Element {
	rsx! { document::Style { {crate::ui::uikit::core::font_face_css(|file| FILES.iter().find(|(name, _)| *name == file).expect("faces.tsv names only the files below").1.to_string())} } }
}

/// One `asset!` each, not a folder: a folder's files keep their names, and a server caching `/assets/` as content-hashed would keep stale ones.
const FILES: [(&str, Asset); 22] = [
	("Inter-cyrillic-ext.woff2", asset!("/src/ui/uikit/core/fonts/Inter-cyrillic-ext.woff2")),
	("Inter-cyrillic.woff2", asset!("/src/ui/uikit/core/fonts/Inter-cyrillic.woff2")),
	("Inter-greek-ext.woff2", asset!("/src/ui/uikit/core/fonts/Inter-greek-ext.woff2")),
	("Inter-greek.woff2", asset!("/src/ui/uikit/core/fonts/Inter-greek.woff2")),
	("Inter-Italic-cyrillic-ext.woff2", asset!("/src/ui/uikit/core/fonts/Inter-Italic-cyrillic-ext.woff2")),
	("Inter-Italic-cyrillic.woff2", asset!("/src/ui/uikit/core/fonts/Inter-Italic-cyrillic.woff2")),
	("Inter-Italic-greek-ext.woff2", asset!("/src/ui/uikit/core/fonts/Inter-Italic-greek-ext.woff2")),
	("Inter-Italic-greek.woff2", asset!("/src/ui/uikit/core/fonts/Inter-Italic-greek.woff2")),
	("Inter-Italic-latin-ext.woff2", asset!("/src/ui/uikit/core/fonts/Inter-Italic-latin-ext.woff2")),
	("Inter-Italic-latin.woff2", asset!("/src/ui/uikit/core/fonts/Inter-Italic-latin.woff2")),
	("Inter-Italic-vietnamese.woff2", asset!("/src/ui/uikit/core/fonts/Inter-Italic-vietnamese.woff2")),
	("Inter-latin-ext.woff2", asset!("/src/ui/uikit/core/fonts/Inter-latin-ext.woff2")),
	("Inter-latin.woff2", asset!("/src/ui/uikit/core/fonts/Inter-latin.woff2")),
	("Inter-vietnamese.woff2", asset!("/src/ui/uikit/core/fonts/Inter-vietnamese.woff2")),
	("PlayfairDisplay-cyrillic.woff2", asset!("/src/ui/uikit/core/fonts/PlayfairDisplay-cyrillic.woff2")),
	("PlayfairDisplay-Italic-cyrillic.woff2", asset!("/src/ui/uikit/core/fonts/PlayfairDisplay-Italic-cyrillic.woff2")),
	("PlayfairDisplay-Italic-latin-ext.woff2", asset!("/src/ui/uikit/core/fonts/PlayfairDisplay-Italic-latin-ext.woff2")),
	("PlayfairDisplay-Italic-latin.woff2", asset!("/src/ui/uikit/core/fonts/PlayfairDisplay-Italic-latin.woff2")),
	("PlayfairDisplay-Italic-vietnamese.woff2", asset!("/src/ui/uikit/core/fonts/PlayfairDisplay-Italic-vietnamese.woff2")),
	("PlayfairDisplay-latin-ext.woff2", asset!("/src/ui/uikit/core/fonts/PlayfairDisplay-latin-ext.woff2")),
	("PlayfairDisplay-latin.woff2", asset!("/src/ui/uikit/core/fonts/PlayfairDisplay-latin.woff2")),
	("PlayfairDisplay-vietnamese.woff2", asset!("/src/ui/uikit/core/fonts/PlayfairDisplay-vietnamese.woff2")),
];

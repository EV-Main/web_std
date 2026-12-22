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
	let dir = asset!("/src/ui/uikit/core/fonts", AssetOptions::folder());
	rsx! { document::Style { {crate::ui::uikit::core::font_face_css(|file| format!("{dir}/{file}"))} } }
}

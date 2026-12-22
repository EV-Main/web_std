const FACES: &str = include_str!("fonts_src/faces.tsv");

/// One `@font-face` per row of `faces.tsv`, each pointing at `url(<stem>-<subset>.woff2)`.
pub(crate) fn font_face_css(url: impl Fn(&str) -> String) -> String {
	FACES
		.lines()
		.map(|row| {
			let [stem, family, style, weight, subset, range] = row.split('\t').collect::<Vec<_>>().try_into().expect("faces.tsv rows have six columns");
			let src = url(&format!("{stem}-{subset}.woff2"));
			format!("@font-face{{font-family:'{family}';font-style:{style};font-weight:{weight};font-display:swap;src:url('{src}') format('woff2');unicode-range:{range}}}")
		})
		.collect()
}

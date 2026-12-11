/// How many an owner holds, in its [`Tone`](crate::Tone): a borderless stadium,
/// tabular figures so a changing count keeps its width.
pub const COUNT: &str = "inline-flex shrink-0 items-center justify-center rounded-full text-caption font-semibold whitespace-nowrap tabular-nums";

/// In a row, beside what it counts.
pub const COUNT_INLINE: &str = "px-2 py-0.5 bg-(color:--tone-ink)/15 text-(color:--tone-ink)";

/// On a glyph's corner (its parent `relative`): the tone's ink as the fill, which
/// holds 4.5:1 against `background` (docs/spec/accents.md).
pub const COUNT_CORNER: &str = "absolute -right-2.5 -top-1.5 h-4 min-w-4 px-1 leading-none bg-(color:--tone-ink) text-background";

/// Above it a count shows `{max}+`, so a neglected inbox cannot widen what holds it.
pub const COUNT_MAX: usize = 99;

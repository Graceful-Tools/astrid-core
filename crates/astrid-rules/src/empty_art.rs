//! How wide Astrid is drawn beside an empty state's speech bubble at the comfortable density
//! (ADEV-1356).
//!
//! The art was a fixed 160 however narrow the phone, so at 375 the bubble's words had 123 and a
//! long German or Russian word split in the middle, on iPhone and on web. **The words come first:**
//! the bubble keeps [`BUBBLE_MIN_WIDTH`] and the art takes what is left, from [`ART`] where there
//! is room down to [`ART_MIN`], the compact density's size. Below that the bubble gives way.
//!
//! Only the width decides, not the message, so Astrid is one size on a screen in every language.
//! The compact density already draws [`ART_MIN`] and does not ask.
//!
//! The numbers are the design tokens' (`layout.comfortable.empty-art`, `empty-art-min`,
//! `empty-bubble-min-width`, `space.12`), held to them by a test in `xtask`, so a client that lays
//! out in CSS writes `clamp(min, 100% - gap - bubble, art)` and gets the same answer.

use serde::Serialize;

/// The art where there is room for it.
pub const ART: f64 = 160.0;
/// The narrowest the art gets.
pub const ART_MIN: f64 = 96.0;
/// The bubble, its 16 padding on each side included. That leaves 184 for the words; the longest
/// one measured, "zusammenzuarbeiten", is 178 at 17 semibold.
pub const BUBBLE_MIN_WIDTH: f64 = 216.0;
/// Between the art and the bubble.
pub const GAP: f64 = 12.0;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct EmptyArt {
    pub art: f64,
}

/// The art's width in a row `row_width` wide: the art, the gap and the bubble, with the empty
/// state's side margins already taken off.
pub fn size(row_width: f64) -> EmptyArt {
    EmptyArt {
        art: (row_width - GAP - BUBBLE_MIN_WIDTH).clamp(ART_MIN, ART),
    }
}

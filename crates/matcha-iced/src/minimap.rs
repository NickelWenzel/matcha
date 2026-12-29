//! Where the minimap sits and which rows it shows, and [`tiles`], which draws
//! them.

#[cfg(feature = "minimap")]
pub(crate) mod tiles;

use std::ops::Range;

use iced::Rectangle;

/// The most columns the map shows.
pub(crate) const MAX_COLS: u32 = 120;

/// Rows per cached image, and the step the map's rows are reported in. Small
/// enough for iced's same-frame upload (below 2 MiB) at any scale, so a
/// repainted tile never flickers.
pub(crate) const TILE_ROWS: u32 = 64;

/// One frame's map: a strip of the document at one tiny cell per character.
///
/// A cell is `cell` physical pixels wide and twice as high, and the map starts
/// and scrolls on whole physical pixels, so nothing is resampled at a
/// fractional scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Minimap {
    pub(crate) bounds: Rectangle,
    /// Physical pixels per logical one.
    scale: f32,
    cell: u32,
    /// Physical pixels of map above `bounds`.
    scrolled: u64,
    scroll: Scroll,
    /// Logical pixels the slider moves per row the editor scrolls.
    slider_step: f64,
}

/// The scroll state a [`Minimap`] follows, in display rows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Scroll {
    pub(crate) top: f64,
    pub(crate) viewport: f64,
    pub(crate) total: u32,
}

impl Scroll {
    /// How far the editor scrolls.
    fn max_top(&self) -> f64 {
        (f64::from(self.total) - self.viewport).max(0.0)
    }
}

impl Minimap {
    /// The map at the right end of `area`, or `None` where not even one column
    /// fits. `code_width` is what the text and the map share: both show the same
    /// number of columns, up to [`MAX_COLS`].
    pub(crate) fn new(area: Rectangle, code_width: f32, advance: f32, scale: f32, scroll: Scroll) -> Option<Self> {
        let cell = scale.round().max(1.0);
        let cell_width = cell / scale;
        let cols = (code_width / (advance + cell_width)).floor().min(MAX_COLS as f32);
        if cols < 1.0 {
            return None;
        }
        let right = area.x + area.width;
        let x = ((right - cols * cell_width) * scale).round() / scale;

        // A document taller than the map scrolls it so that both reach their
        // ends together.
        let row_px = f64::from(2.0 * cell);
        let overflow = f64::from(scroll.total) - f64::from(area.height * scale) / row_px;
        let scrollable = scroll.max_top();
        // Map rows scrolled per row the editor scrolls.
        let pace = if overflow > 0.0 && scrollable > 0.0 { overflow / scrollable } else { 0.0 };
        let first = scroll.top.clamp(0.0, scrollable) * pace;
        Some(Self {
            bounds: Rectangle { x, width: right - x, ..area },
            scale,
            cell: cell as u32,
            scrolled: (first * row_px).round() as u64,
            scroll,
            slider_step: (1.0 - pace) * row_px / f64::from(scale),
        })
    }

    /// The slider: the part of the map the editor shows.
    pub(crate) fn slider(&self) -> Rectangle {
        let row = f64::from(2 * self.cell) / f64::from(self.scale);
        let height = (self.scroll.viewport * row) as f32;
        Rectangle {
            y: self.bounds.y + (self.scroll.top * self.slider_step) as f32,
            height: height.min(self.bounds.height),
            ..self.bounds
        }
    }

    /// The scroll position that puts the slider's top at `y`, the inverse of
    /// [`slider`](Self::slider).
    pub(crate) fn top_for_slider(&self, y: f32) -> f64 {
        if self.slider_step <= 0.0 {
            return self.scroll.top;
        }
        (f64::from(y - self.bounds.y) / self.slider_step).clamp(0.0, self.scroll.max_top())
    }

    /// The scroll position that centers the row drawn at `y`, or the last row
    /// below the end of the text.
    pub(crate) fn top_centering(&self, y: f32) -> f64 {
        let px = self.scrolled as f64 + f64::from((y - self.bounds.y) * self.scale);
        let row = (px / f64::from(2 * self.cell)).floor().min(f64::from(self.scroll.total) - 1.0);
        (row + 0.5 - self.scroll.viewport / 2.0).clamp(0.0, self.scroll.max_top())
    }

    /// The display rows of every tile at least partly on the map.
    pub(crate) fn tile_rows(&self) -> Range<u32> {
        let rows = self.rows();
        if rows.is_empty() {
            return rows;
        }
        let start = rows.start / TILE_ROWS * TILE_ROWS;
        start..rows.end.next_multiple_of(TILE_ROWS).min(self.scroll.total)
    }

    /// The display rows at least partly on the map.
    pub(crate) fn rows(&self) -> Range<u32> {
        let row = u64::from(2 * self.cell);
        let end = self.scrolled + (self.bounds.height * self.scale).ceil() as u64;
        let clamp = |rows: u64| rows.min(u64::from(self.scroll.total)) as u32;
        clamp(self.scrolled / row)..clamp(end.div_ceil(row))
    }
}

#[cfg(all(test, feature = "minimap"))]
mod tests {
    use super::*;

    const AREA: Rectangle = Rectangle { x: 50.0, y: 0.0, width: 938.0, height: 400.0 };

    fn map(scale: f32, top: f64, total: u32) -> Minimap {
        Minimap::new(AREA, 900.0, 8.0, scale, Scroll { top, viewport: 20.0, total }).expect("a map fits")
    }

    #[test]
    fn the_map_shows_as_many_columns_as_the_text_up_to_a_limit() {
        assert_eq!(map(1.0, 0.0, 10).bounds, Rectangle { x: 888.0, y: 0.0, width: 100.0, height: 400.0 });
        let at = |code_width| Minimap::new(AREA, code_width, 8.0, 1.0, Scroll { top: 0.0, viewport: 20.0, total: 10 });
        assert_eq!(at(5000.0).map(|m| m.bounds.width), Some(120.0));
        assert_eq!(at(8.0), None);
    }

    #[test]
    fn a_short_document_does_not_scroll_the_map() {
        assert_eq!(map(1.0, 0.0, 200).rows(), 0..200);
        assert_eq!(map(1.0, 180.0, 200).rows(), 0..200);
    }

    #[test]
    fn a_long_document_and_its_map_reach_both_ends_together() {
        assert_eq!(map(1.0, 0.0, 1000).rows(), 0..200);
        assert_eq!(map(1.0, 490.0, 1000).rows(), 400..600, "halfway");
        assert_eq!(map(1.0, 980.0, 1000).rows(), 800..1000);
    }

    #[test]
    fn the_viewport_is_always_on_the_map() {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            for top in (0..=980).step_by(7) {
                let rows = map(scale, f64::from(top), 1000).rows();
                assert!(rows.start <= top && top + 20 <= rows.end, "{scale} {top}: {rows:?}");
            }
        }
    }

    #[test]
    fn the_slider_covers_the_viewport_and_stays_on_the_map() {
        assert_eq!((map(1.0, 0.0, 1000).slider().y, map(1.0, 0.0, 1000).slider().height), (0.0, 40.0));
        assert_eq!(map(1.0, 980.0, 1000).slider().y, 360.0, "flush with the bottom");
        assert_eq!(map(1.0, 80.0, 100).slider().y, 160.0, "a short map does not scroll under it");
        assert_eq!(map(1.0, 0.0, 5).slider().y, 0.0, "nothing to scroll");
    }

    #[test]
    fn dragging_the_slider_inverts_drawing_it() {
        for (total, top) in [(100, 33.25), (1000, 0.0), (1000, 490.5), (1000, 980.0), (2_000_000, 1_234_567.0)] {
            let map = map(1.5, top, total);
            let back = map.top_for_slider(map.slider().y);
            assert!((back - top).abs() < f64::from(total) * 1e-6, "{total} {top}: {back}");
        }
        assert_eq!(map(1.0, 0.0, 1000).top_for_slider(9999.0), 980.0);
        assert_eq!(map(1.0, 0.0, 1000).top_for_slider(-50.0), 0.0);
        assert_eq!(map(1.0, 0.0, 5).top_for_slider(50.0), 0.0);
    }

    #[test]
    fn a_click_centers_the_row_under_it() {
        assert_eq!(map(1.0, 0.0, 1000).top_centering(200.0), 90.5);
        assert_eq!(map(1.0, 980.0, 1000).top_centering(1.0), 790.5, "on a scrolled map");
        assert_eq!(map(1.0, 0.0, 1000).top_centering(2.0), 0.0);
        assert_eq!(map(1.0, 0.0, 100).top_centering(399.0), 80.0, "below the text");
    }

    #[test]
    fn the_map_starts_on_a_physical_pixel() {
        for scale in [1.0f32, 1.25, 1.5, 1.75, 2.0] {
            let x = map(scale, 0.0, 10).bounds.x * scale;
            assert!((x - x.round()).abs() < 0.001, "{scale}: {x}");
        }
    }
}

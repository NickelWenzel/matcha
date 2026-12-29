//! The map's text and marks, drawn as cached images of [`TILE_ROWS`] rows each.

use std::borrow::Cow;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;

use iced::advanced::image::{FilterMethod, Handle, Image, Renderer as _};
use iced::advanced::Renderer as _;
use iced::Rectangle;
use matcha_core::{display_map, Bias, Buffer, Document, HighlightSpan, Point, Severity};

use super::{Minimap, MAX_COLS, TILE_ROWS};
use crate::editor::visible_selection_span;
use crate::style::{alpha, Style};

const TAB: u32 = display_map::default_tab_size();

/// The bytes of a line that can hold [`MAX_COLS`] characters.
const LINE_BYTES: u32 = MAX_COLS * 4;

/// The images of the tiles drawn last, each with a hash of what it shows.
#[derive(Debug, Default)]
pub(crate) struct Tiles(HashMap<u32, (u64, Handle)>);

type Rgba = [u8; 4];

/// One line of the map: its first [`LINE_BYTES`] and their colors.
struct Line<'a> {
    text: Cow<'a, str>,
    spans: &'a [HighlightSpan],
    /// Byte ranges to shade behind the text, the most important last. One that
    /// runs on past the line ends one byte beyond it.
    marks: Vec<(Range<u32>, Rgba)>,
}

impl Tiles {
    /// Draw the rows on `map`.
    pub(crate) fn draw(&mut self, renderer: &mut iced::Renderer, map: &Minimap, doc: &Document, style: &Style) {
        let rows = map.tile_rows();
        let tiles = rows.start / TILE_ROWS..rows.end.div_ceil(TILE_ROWS);
        self.0.retain(|tile, _| tiles.contains(tile));

        let plain = style.text.into_rgba8();
        let (width, height) = (MAX_COLS * map.cell, TILE_ROWS * 2 * map.cell);
        let logical = |px: f32| px / map.scale;
        let left = (map.bounds.x * map.scale).round();
        let top = f64::from((map.bounds.y * map.scale).round()) - map.scrolled as f64;

        renderer.start_layer(map.bounds);
        for tile in tiles {
            let lines = lines(doc, tile, style);
            let hash = hash(&lines, plain, map.cell);
            let cached = self.0.get(&tile).filter(|(shown, _)| *shown == hash);
            let handle = match cached {
                Some((_, handle)) => handle.clone(),
                None => {
                    let handle = Handle::from_rgba(width, height, paint(&lines, plain, map.cell));
                    self.0.insert(tile, (hash, handle.clone()));
                    handle
                }
            };
            let y = (top + f64::from(tile) * f64::from(height)) as f32;
            let place = |x, y| Rectangle {
                x: logical(x),
                y: logical(y),
                width: logical(width as f32),
                height: logical(height as f32),
            };
            // Clipped to its own area, because iced_tiny_skia paints up to a
            // pixel past an image's edge.
            if let Some(clip) = place(left, y).intersection(&map.bounds) {
                let image = Image::new(handle).filter_method(FilterMethod::Nearest);
                renderer.draw_image(image, place(nudged(left), nudged(y)), clip);
            }
        }
        renderer.end_layer();
    }
}

/// `px` a hair further from zero: iced_tiny_skia truncates an image's position,
/// so a whole number that division left just short would land a pixel off.
fn nudged(px: f32) -> f32 {
    if px == 0.0 {
        px
    } else {
        px + 0.02 * px.signum()
    }
}

fn lines<'a>(doc: &'a Document, tile: u32, style: &Style) -> Vec<Line<'a>> {
    let buffer = doc.buffer();
    let folds = doc.fold_map();
    let start = tile * TILE_ROWS;
    let end = (start + TILE_ROWS).min(folds.display_row_count());
    folds
        .visible_rows(start..end)
        .map(|row| {
            let row = row.buffer_row.0;
            let text = line_start(buffer, row);
            let start = buffer.point_to_offset(Point { row, col: 0 });
            let marks = marks(doc, start..start + text.len() as u32, style);
            Line { text, spans: doc.highlight_line_spans(row).unwrap_or_default(), marks }
        })
        .collect()
}

/// The marks on the line at the byte range `line`: selections, then find
/// matches, then diagnostics by severity. Hints are left out, as they are on
/// the scrollbar.
fn marks(doc: &Document, line: Range<u32>, style: &Style) -> Vec<(Range<u32>, Rgba)> {
    let on_line = |span: Range<u32>| {
        let before = span.end < line.start || span.end == line.start && span.start < line.start;
        let clipped = span.start.max(line.start)..span.end.min(line.end + 1);
        (!before && span.start <= line.end).then(|| clipped.start - line.start..clipped.end - line.start)
    };
    let mut marks = Vec::new();

    let selections = doc.selections().all();
    let selected = &selections[visible_selection_span(selections, line.start, line.end)];
    let color = style.selection.into_rgba8();
    marks.extend(selected.iter().filter(|s| !s.is_empty()).filter_map(|s| Some((on_line(s.start()..s.end())?, color))));

    // One byte more than the line, for what sits at its end.
    let query = line.start..line.end + 1;
    let color = style.find.active.into_rgba8();
    marks.extend(doc.find_matches_in(query.clone()).filter_map(|(span, _)| Some((on_line(span)?, color))));

    let mut diagnostics: Vec<_> = doc
        .diagnostics_in(query)
        .filter(|(_, severity, _)| *severity != Severity::Hint)
        .filter_map(|(span, severity, _)| Some((severity, on_line(span)?)))
        .collect();
    diagnostics.sort_by_key(|(severity, _)| *severity);
    marks.extend(diagnostics.into_iter().map(|(severity, span)| {
        (span, alpha(style.diagnostics.severity(severity), 0.6).into_rgba8())
    }));
    marks
}

/// The start of a line, without copying the rest of a huge one.
fn line_start(buffer: &Buffer, row: u32) -> Cow<'_, str> {
    let start = buffer.point_to_offset(Point { row, col: 0 });
    let end = start + buffer.line_len(row).min(LINE_BYTES);
    buffer.slice(start..buffer.clip_offset(end, Bias::Left))
}

fn hash(lines: &[Line<'_>], plain: Rgba, cell: u32) -> u64 {
    let mut hasher = DefaultHasher::new();
    (plain, cell).hash(&mut hasher);
    for line in lines {
        line.text.hash(&mut hasher);
        line.marks.hash(&mut hasher);
        for span in line.spans.iter().take_while(|span| span.range.start < LINE_BYTES) {
            let fg = span.style.fg;
            (&span.range, fg.r, fg.g, fg.b).hash(&mut hasher);
        }
    }
    hasher.finish()
}

/// The RGBA pixels of a tile, `cell` pixels to a column and twice that to a row.
fn paint(lines: &[Line<'_>], plain: Rgba, cell: u32) -> Vec<u8> {
    let cell = cell as usize;
    let width = MAX_COLS as usize * cell;
    let mut pixels = vec![0; width * TILE_ROWS as usize * 2 * cell * 4];
    // Paint the columns `cols` of a row's upper and lower half.
    let mut fill = |row: usize, cols: Range<u32>, [upper, lower]: [Rgba; 2]| {
        let cols = cols.start.min(MAX_COLS) as usize * cell..cols.end.min(MAX_COLS) as usize * cell;
        for y in 0..2 * cell {
            let color = if y < cell { upper } else { lower };
            let start = (row * 2 * cell + y) * width;
            for pixel in pixels[(start + cols.start) * 4..(start + cols.end) * 4].as_chunks_mut::<4>().0 {
                *pixel = over(color, *pixel);
            }
        }
    };
    for (row, line) in lines.iter().enumerate() {
        // A mark can be a pixel wide, so its line is shaded too.
        if let Some(&(_, [r, g, b, a])) = line.marks.last() {
            fill(row, 0..MAX_COLS, [[r, g, b, a / 2]; 2]);
            let cols = columns(&line.text);
            for (span, color) in &line.marks {
                let col = |byte: u32| cols[(byte as usize).min(cols.len() - 1)];
                let start = col(span.start);
                fill(row, start..col(span.end).max(start + 1), [*color; 2]);
            }
        }

        let mut spans = line.spans.iter().peekable();
        let mut col = 0;
        for (at, c) in line.text.char_indices() {
            if col >= MAX_COLS {
                break;
            }
            if c == '\t' {
                col += TAB - col % TAB;
                continue;
            }
            if !c.is_whitespace() {
                while spans.next_if(|span| span.range.end as usize <= at).is_some() {}
                let [r, g, b] = match spans.peek() {
                    Some(span) if span.range.start as usize <= at => [span.style.fg.r, span.style.fg.g, span.style.fg.b],
                    _ => [plain[0], plain[1], plain[2]],
                };
                fill(row, col..col + 1, ink(c).map(|a| [r, g, b, a]));
            }
            col += 1;
        }
    }
    pixels
}

/// The column each byte of `text` is in, then the one after the text and one
/// more for the line break.
fn columns(text: &str) -> Vec<u32> {
    let mut cols = Vec::with_capacity(text.len() + 2);
    let mut col = 0;
    for c in text.chars() {
        cols.extend(std::iter::repeat_n(col, c.len_utf8()));
        col += if c == '\t' { TAB - col % TAB } else { 1 };
    }
    cols.extend([col, col + 1]);
    cols
}

/// `top` blended onto `below`, both with straight alpha.
fn over(top: Rgba, below: Rgba) -> Rgba {
    if below[3] == 0 || top[3] == 255 {
        return top;
    }
    let (a, b) = (u32::from(top[3]) * 255, u32::from(below[3]) * (255 - u32::from(top[3])));
    let sum = a + b;
    let mix = |i: usize| ((u32::from(top[i]) * a + u32::from(below[i]) * b + sum / 2) / sum) as u8;
    [mix(0), mix(1), mix(2), ((sum + 127) / 255) as u8]
}

/// How dark `c` is in its upper and lower half, as alpha.
fn ink(c: char) -> [u8; 2] {
    match c {
        '.' | ',' | '_' => [0, 90],
        '\'' | '"' | '`' | '^' => [110, 0],
        ':' | ';' | '-' | '=' | '~' => [60, 70],
        'b' | 'd' | 'f' | 'h' | 'i' | 'k' | 'l' | 't' => [130, 150],
        'g' | 'p' | 'q' | 'y' => [120, 170],
        c if c.is_uppercase() || c.is_numeric() => [170, 170],
        c if c.is_alphabetic() => [90, 160],
        _ => [120, 120],
    }
}

#[cfg(test)]
mod tests {
    use super::super::Scroll;
    use super::*;
    use iced::advanced::renderer::{Scale, Settings};
    use iced::{Color, Size};
    use matcha_core::{Diagnostic, FindQuery, Granularity};
    use iced_tiny_skia::graphics::Viewport;

    fn map(scale: f32, top: f64, doc: &Document) -> Minimap {
        // The right edge isn't on a physical pixel at a fractional scale.
        let area = Rectangle { x: 0.0, y: 0.0, width: 187.0, height: 160.0 };
        let total = doc.fold_map().display_row_count();
        Minimap::new(area, 5000.0, 8.0, scale, Scroll { top, viewport: 8.0, total }).expect("a map fits")
    }

    /// Every pixel of the map equals the tile pixel it stands for, at whole and
    /// fractional scales and across tile seams.
    #[test]
    fn tiles_land_on_physical_pixels() {
        let text: String = (0..400).map(|i| format!("{}let x{i} = \"é{i}\";\n", " ".repeat(i % 9))).collect();
        let doc = Document::new(&text).expect("doc fits");
        let mut style = Style::dark();
        style.text = Color::from_rgb8(0xC0, 0x40, 0x20);
        for scale in [1.0f32, 1.25, 1.5, 2.0] {
            for top in [0.0, 0.4, 61.0, 200.0, 393.0] {
                let map = map(scale, top, &doc);
                let mut skia = iced_tiny_skia::Renderer::new(Settings::default());
                skia.reset(Rectangle::INFINITE);
                let mut renderer = iced_renderer::fallback::Renderer::Secondary(skia);
                Tiles::default().draw(&mut renderer, &map, &doc, &style);
                let iced_renderer::fallback::Renderer::Secondary(skia) = &mut renderer else { unreachable!() };
                let size = Size::new((187.0 * scale) as u32, (160.0 * scale) as u32);
                let viewport = Viewport::with_physical_size(size, Scale { window: 1.0, application: scale });
                let shot = iced_tiny_skia::window::compositor::screenshot(skia, &viewport, Color::BLACK);

                let left = (map.bounds.x * scale).round() as u32;
                let tiles: Vec<_> = (0..7).map(|t| paint(&lines(&doc, t, &style), style.text.into_rgba8(), map.cell)).collect();
                let (width, height) = (MAX_COLS * map.cell, TILE_ROWS * 2 * map.cell);
                let mut inked = 0;
                for y in 0..size.height {
                    let at = map.scrolled as u32 + y;
                    for x in 0..(size.width - left).min(width) {
                        let want = &tiles[(at / height) as usize][((at % height * width + x) * 4) as usize..][..4];
                        let got = &shot[((y * size.width + left + x) * 4) as usize..][..3];
                        inked += u32::from(want[3] > 0);
                        for (got, want_channel) in got.iter().zip(want) {
                            let want = f32::from(*want_channel) * f32::from(want[3]) / 255.0;
                            assert!((f32::from(*got) - want).abs() <= 3.0, "scale {scale} top {top} at {x},{y}: {got} vs {want}");
                        }
                    }
                }
                assert!(inked > 100, "the map shows text");
            }
        }
    }

    /// Scrolling and unrelated edits reuse a tile's image; its own lines changing
    /// replaces it.
    #[test]
    fn only_a_changed_tile_is_painted_again() {
        let mut doc = Document::new(&"abc\n".repeat(400)).expect("doc fits");
        let mut tiles = Tiles::default();
        let mut draw = |doc: &Document, top| {
            let mut renderer =
                iced_renderer::fallback::Renderer::Secondary(iced_tiny_skia::Renderer::new(Settings::default()));
            tiles.draw(&mut renderer, &map(1.0, top, doc), doc, &Style::dark());
            let id = |tile| tiles.0.get(&tile).map(|(_, handle)| handle.id());
            (id(0), id(1))
        };
        let first = draw(&doc, 0.0);
        assert!(first.0.is_some() && first.1.is_some(), "the map spans both tiles");
        assert_eq!(draw(&doc, 5.0), first);
        doc.type_char('x');
        let edited = draw(&doc, 5.0);
        assert_ne!(edited.0, first.0);
        assert_eq!(edited.1, first.1);
    }

    #[test]
    fn a_collapsed_block_takes_one_row() {
        let mut doc = Document::new("a {\n  b\n}\nc\n").expect("doc fits");
        let texts = |doc: &Document| lines(doc, 0, &Style::dark()).iter().map(|line| line.text.to_string()).collect::<Vec<_>>();
        assert_eq!(texts(&doc), ["a {", "  b", "}", "c", ""]);
        doc.toggle_fold_opener(2);
        assert_eq!(texts(&doc), ["a {", "c", ""]);
    }

    /// The marks of each line of `doc`, without their colors.
    fn spans(doc: &Document) -> Vec<Vec<(u32, u32)>> {
        lines(doc, 0, &Style::dark()).into_iter().map(|line| line.marks.into_iter().map(|(span, _)| (span.start, span.end)).collect()).collect()
    }

    #[test]
    fn a_selection_marks_the_part_of_each_line_it_covers() {
        let mut doc = Document::new("abc\n\nxyz\nend").expect("doc fits");
        assert!(spans(&doc).iter().all(Vec::is_empty), "a caret is not marked");
        doc.drag_select(Granularity::Char, 1, 7);
        assert_eq!(spans(&doc), [vec![(1, 4)], vec![(0, 1)], vec![(0, 2)], vec![]]);
        doc.drag_select(Granularity::Char, 1, 5);
        assert_eq!(spans(&doc), [vec![(1, 4)], vec![(0, 1)], vec![], vec![]], "nothing of the third line is selected");
    }

    #[test]
    fn errors_are_marked_over_warnings_over_matches() {
        let mut doc = Document::new("let a = b;\nlet c").expect("doc fits");
        doc.set_find_query(Some(FindQuery::new("let".to_owned())), 0);
        let diagnostic = |range, severity| Diagnostic::new(range, severity, String::new());
        let end = doc.buffer().len();
        doc.set_diagnostics(doc.revision(), vec![
            diagnostic(4..5, Severity::Error),
            diagnostic(8..9, Severity::Warning),
            diagnostic(0..9, Severity::Hint),
            diagnostic(end..end, Severity::Info),
        ]);
        assert_eq!(spans(&doc), [vec![(0, 3), (8, 9), (4, 5)], vec![(0, 3), (5, 5)]]);
    }

    /// The marked columns are shaded fully, the rest of their line lightly, and
    /// the text stays on top.
    #[test]
    fn a_mark_shades_its_columns_and_its_line() {
        let red = [255, 0, 0, 100];
        let line = |marks| Line { text: "\ta b".into(), spans: &[], marks };
        let pixels = paint(&[line(vec![(2..3, red)]), line(vec![(4..5, red)]), line(vec![])], [255; 4], 1);
        let at = |x: usize, row: usize| pixels[(row * 2 * MAX_COLS as usize + x) * 4..][..4].to_vec();
        assert_eq!(at(0, 0), [255, 0, 0, 50]);
        assert_eq!(at(5, 0), over(red, [255, 0, 0, 50]), "the space after the tab and `a`");
        assert_eq!(at(6, 0), over([255, 255, 255, ink('b')[0]], [255, 0, 0, 50]));
        assert_eq!(at(7, 1), over(red, [255, 0, 0, 50]), "the line break");
        assert_eq!(at(0, 2), [0; 4]);
    }

    #[test]
    fn a_long_line_is_cut_on_a_character() {
        let doc = Document::new(&"€".repeat(1000)).expect("doc fits");
        assert_eq!(line_start(doc.buffer(), 0).chars().count() as u32, LINE_BYTES / 3);
    }
}

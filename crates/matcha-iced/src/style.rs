//! The colors of the editor's interface: everything it draws except syntax
//! tokens, which a [`TokenTheme`](matcha_core::TokenTheme) colors.
//!
//! [`Style::from_theme`] follows an [`iced::Theme`], light or dark. For a
//! custom look, start from it or from a preset, assign the colors to change, and
//! pass the function to [`CodeEditor::style`](crate::CodeEditor::style) or
//! [`Editor::style`](crate::Editor::style):
//!
//! ```
//! use iced::{color, Theme};
//! use matcha_iced::{CodeEditor, Style};
//!
//! fn paper(theme: &Theme) -> Style {
//!     let mut style = Style::from_theme(theme);
//!     style.popup.surface = color!(0xFFFBF0);
//!     style.brackets = [color!(0x0431FA), color!(0x319331), color!(0x7B3814)];
//!     style
//! }
//!
//! let editor = CodeEditor::new("fn main() {}\n").theme(matcha_iced::matcha_light_theme()).style(paper);
//! ```

use iced::theme::palette::Background;
use iced::{Color, Theme};
use matcha_core::{CompletionKind, Severity};

/// Computes the [`Style`] for the theme being drawn.
pub(crate) type StyleFn<'a> = dyn Fn(&Theme) -> Style + 'a;

/// The colors of the editor's interface.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Style {
    /// Behind the text and the gutter.
    pub background: Color,
    /// Text the syntax theme doesn't color, and the active line's number.
    pub text: Color,
    /// Line numbers, fold chevrons, and the `…` of a collapsed fold.
    pub muted: Color,
    /// The carets.
    pub caret: Color,
    /// Behind selected text.
    pub selection: Color,
    /// Across the caret's line.
    pub line_highlight: Color,
    /// Behind the other occurrences of the word at the caret.
    pub occurrence: Color,
    /// The marks for spaces and tabs.
    pub whitespace: Color,
    /// Indentation guides.
    pub guide: Color,
    /// The indentation guide of the caret's block.
    pub guide_active: Color,
    /// Bracket pairs by nesting depth, repeating from the first.
    pub brackets: [Color; 3],
    /// A bracket without a partner.
    pub unmatched_bracket: Color,
    /// The outline of the bracket pair at the caret.
    pub bracket_match: Color,
    /// Collapsed folds and inlay hints.
    pub chip: Chip,
    /// Find results.
    pub find: Find,
    /// Diagnostic underlines and their scrollbar marks.
    pub diagnostics: Diagnostics,
    /// The hover, signature, completion and fold-preview popups.
    pub popup: Popup,
    /// The scrollbars.
    pub scrollbar: Scrollbar,
    /// The minimap.
    pub minimap: Minimap,
    /// The find and rename bars.
    pub bar: Bar,
}

/// The pills drawn in a line of text: collapsed folds and inlay hints.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Chip {
    /// The pill.
    pub background: Color,
    /// Drawn over the pill under the pointer.
    pub hover: Color,
    /// An inlay hint's label.
    pub inlay: Color,
}

/// Find results. All are drawn behind the text, so they need some transparency
/// to layer over each other.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Find {
    /// Behind every match.
    pub result: Color,
    /// Behind the active match, and the matches' scrollbar marks.
    pub active: Color,
    /// Behind the range a find in selection searches.
    pub scope: Color,
}

/// One color per diagnostic severity.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Diagnostics {
    /// Errors.
    pub error: Color,
    /// Warnings.
    pub warning: Color,
    /// Information.
    pub info: Color,
    /// Hints.
    pub hint: Color,
}

/// The floating popups.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Popup {
    /// The panel.
    pub surface: Color,
    /// The panel's edge and the separators in it.
    pub border: Color,
    /// The panel's drop shadow.
    pub shadow: Color,
    /// Text. Secondary text is this color at a lower opacity.
    pub text: Color,
    /// Behind the selected completion.
    pub selected: Color,
    /// Behind inline code in a hover.
    pub code: Color,
    /// The active parameter in a signature.
    pub parameter: Color,
    /// Completion labels.
    pub completion: Completion,
}

/// Completion labels, by the [`CompletionKind`]
/// they color.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Completion {
    /// `Keyword` and `Construct`.
    pub keyword: Color,
    /// `Type`.
    pub ty: Color,
    /// `Param` and `Field`.
    pub field: Color,
    /// `Value` and `Event`.
    pub value: Color,
    /// `Symbol` and `Method`.
    pub symbol: Color,
}

/// The scrollbars, the hover popup's included.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Scrollbar {
    /// The thumb.
    pub thumb: Color,
    /// The thumb while it is dragged.
    pub thumb_active: Color,
}

/// The minimap.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Minimap {
    /// Over the part of the map the editor shows, while the pointer is on it.
    pub slider: Color,
    /// The slider while it is dragged.
    pub slider_active: Color,
}

/// The find and rename bars.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Bar {
    /// The panel.
    pub surface: Color,
    /// The panel's edge.
    pub border: Color,
    /// The panel's drop shadow.
    pub shadow: Color,
    /// Input text, button icons, and the match count.
    pub text: Color,
    /// An empty input's placeholder.
    pub placeholder: Color,
    /// The match count when nothing matches or the regex is invalid.
    pub error: Color,
    /// Behind an input.
    pub field: Color,
    /// Around the focused input and the options that are on.
    pub focus: Color,
    /// Behind selected input text.
    pub selection: Color,
    /// Behind a button that is on or under the pointer.
    pub button: Color,
}

impl Style {
    /// The style for `theme`: [`dark`](Self::dark) or [`light`](Self::light) to
    /// match it, with the theme's own background and text colors.
    #[must_use]
    pub fn from_theme(theme: &Theme) -> Self {
        let palette = theme.palette();
        if palette.is_dark {
            Self::dark_on(palette.background)
        } else {
            Self::light_on(palette.background)
        }
    }

    /// The dark preset, made to go with
    /// [`matcha_dark_theme`](crate::matcha_dark_theme).
    #[must_use]
    pub fn dark() -> Self {
        Self::dark_on(Background::new(hex(0x1C1E24), hex(0xDFE1E6)))
    }

    /// The light preset, made to go with
    /// [`matcha_light_theme`](crate::matcha_light_theme).
    #[must_use]
    pub fn light() -> Self {
        Self::light_on(Background::new(hex(0xFFFFFF), hex(0x24272E)))
    }

    fn dark_on(background: Background) -> Self {
        let text = background.base.text;
        let find = hex(0xFCE566);
        Self {
            background: background.base.color,
            text,
            muted: background.strong.color,
            caret: text,
            selection: background.strong.color,
            line_highlight: alpha(text, 0.05),
            occurrence: alpha(hex(0xF7F1FF), 0.09),
            whitespace: alpha(text, 0.22),
            guide: alpha(text, 0.14),
            guide_active: alpha(text, 0.42),
            brackets: [hex(0xFFD700), hex(0xDA70D6), hex(0x179FFF)],
            unmatched_bracket: alpha(hex(0xFF1212), 0.8),
            bracket_match: alpha(text, 0.45),
            chip: Chip { background: hex(0x37373D), hover: alpha(text, 0.10), inlay: alpha(text, 0.6) },
            find: Find { result: alpha(find, 0.22), active: alpha(find, 0.48), scope: alpha(find, 0.07) },
            diagnostics: Diagnostics {
                error: hex(0xFF6169),
                warning: hex(0xFCE566),
                info: hex(0x5AD4E6),
                hint: hex(0x948AE3),
            },
            popup: Popup {
                surface: hex(0x252526),
                border: alpha(hex(0xCCCCCC), 0.2),
                shadow: alpha(Color::BLACK, 0.36),
                text,
                selected: hex(0x37373D),
                code: alpha(hex(0x0A0A0A), 0.4),
                parameter: hex(0x66D9EF),
                completion: Completion {
                    keyword: hex(0xFF618D),
                    ty: hex(0x66D9EF),
                    field: hex(0xFD971F),
                    value: hex(0xA6E22E),
                    symbol: hex(0xAE81FF),
                },
            },
            scrollbar: Scrollbar { thumb: alpha(hex(0x797979), 0.4), thumb_active: alpha(hex(0xBFBFBF), 0.4) },
            minimap: Minimap { slider: alpha(hex(0x797979), 0.2), slider_active: alpha(hex(0xBFBFBF), 0.2) },
            bar: Bar {
                surface: hex(0x252526),
                border: hex(0x454545),
                shadow: alpha(Color::BLACK, 0.36),
                text: hex(0xCCCCCC),
                placeholder: hex(0xA6A6A6),
                error: hex(0xF48771),
                field: hex(0x3C3C3C),
                focus: hex(0x007FD4),
                selection: hex(0x264F78),
                button: alpha(hex(0x5A5D5E), 0.314),
            },
        }
    }

    fn light_on(background: Background) -> Self {
        let text = background.base.text;
        let find = hex(0xE0A000);
        Self {
            background: background.base.color,
            text,
            muted: alpha(text, 0.6),
            caret: text,
            selection: background.strong.color,
            line_highlight: alpha(text, 0.05),
            occurrence: alpha(text, 0.12),
            whitespace: alpha(text, 0.3),
            guide: alpha(text, 0.16),
            guide_active: alpha(text, 0.45),
            brackets: [hex(0x0431FA), hex(0x319331), hex(0x7B3814)],
            unmatched_bracket: hex(0xD01515),
            bracket_match: alpha(text, 0.45),
            chip: Chip { background: hex(0xE4E6EB), hover: alpha(text, 0.10), inlay: alpha(text, 0.75) },
            find: Find { result: alpha(find, 0.28), active: alpha(find, 0.6), scope: alpha(find, 0.09) },
            diagnostics: Diagnostics {
                error: hex(0xD32F2F),
                warning: hex(0x9A6700),
                info: hex(0x0B6BCB),
                hint: hex(0x7A5FC0),
            },
            popup: Popup {
                surface: hex(0xF6F6F7),
                border: alpha(Color::BLACK, 0.18),
                shadow: alpha(Color::BLACK, 0.16),
                text,
                selected: hex(0xE2E5EB),
                code: alpha(Color::BLACK, 0.07),
                parameter: hex(0x006A80),
                completion: Completion {
                    keyword: hex(0xB8174F),
                    ty: hex(0x006A80),
                    field: hex(0x9A4600),
                    value: hex(0x3A6B00),
                    symbol: hex(0x6F42C1),
                },
            },
            scrollbar: Scrollbar { thumb: alpha(hex(0x646464), 0.4), thumb_active: alpha(Color::BLACK, 0.5) },
            minimap: Minimap { slider: alpha(hex(0x646464), 0.2), slider_active: alpha(Color::BLACK, 0.25) },
            bar: Bar {
                surface: hex(0xF6F6F7),
                border: hex(0xC8C8C8),
                shadow: alpha(Color::BLACK, 0.16),
                text: hex(0x3B3B3B),
                placeholder: hex(0x6F6F6F),
                error: hex(0xB5200D),
                field: hex(0xFFFFFF),
                focus: hex(0x0078D4),
                selection: hex(0xADD6FF),
                button: alpha(hex(0xB8B8B8), 0.31),
            },
        }
    }
}

impl Style {
    /// The color of a bracket nested `depth` pairs deep.
    pub(crate) fn bracket(&self, depth: usize, matched: bool) -> Color {
        if matched {
            self.brackets[depth % self.brackets.len()]
        } else {
            self.unmatched_bracket
        }
    }
}

impl Diagnostics {
    pub(crate) fn severity(&self, severity: Severity) -> Color {
        match severity {
            Severity::Error => self.error,
            Severity::Warning => self.warning,
            Severity::Info => self.info,
            Severity::Hint => self.hint,
        }
    }
}

impl Completion {
    pub(crate) fn kind(&self, kind: CompletionKind) -> Color {
        match kind {
            CompletionKind::Keyword | CompletionKind::Construct => self.keyword,
            CompletionKind::Type => self.ty,
            CompletionKind::Param | CompletionKind::Field => self.field,
            CompletionKind::Value | CompletionKind::Event => self.value,
            CompletionKind::Symbol | CompletionKind::Method => self.symbol,
        }
    }
}

const fn hex(rgb: u32) -> Color {
    Color::from_packed_rgb8(rgb)
}

pub(crate) const fn alpha(color: Color, a: f32) -> Color {
    Color { a, ..color }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The WCAG contrast ratio of `fg`, blended onto an opaque `bg`.
    fn contrast(fg: Color, bg: Color) -> f32 {
        let mix = |f: f32, b: f32| f * fg.a + b * (1.0 - fg.a);
        let fg = Color::from_rgb(mix(fg.r, bg.r), mix(fg.g, bg.g), mix(fg.b, bg.b));
        let (a, b) = (fg.relative_luminance(), bg.relative_luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn interface_text_is_readable_on_its_surface_in_both_presets() {
        for (name, s) in [("dark", Style::dark()), ("light", Style::light())] {
            let c = s.popup.completion;
            let mut pairs = vec![
                ("text", s.text, s.background),
                ("inlay", s.chip.inlay, s.chip.background),
                ("popup text", s.popup.text, s.popup.surface),
                ("parameter", s.popup.parameter, s.popup.surface),
                ("bar text", s.bar.text, s.bar.field),
                ("bar count", s.bar.text, s.bar.surface),
                ("placeholder", s.bar.placeholder, s.bar.field),
                ("bar error", s.bar.error, s.bar.surface),
            ];
            for (kind, color) in
                [("keyword", c.keyword), ("type", c.ty), ("field", c.field), ("value", c.value), ("symbol", c.symbol)]
            {
                pairs.push((kind, color, s.popup.surface));
                pairs.push((kind, color, s.popup.selected));
            }
            for (what, fg, bg) in pairs {
                let ratio = contrast(fg, bg);
                assert!(ratio >= 4.0, "{name} {what}: {ratio:.2}");
            }
        }
    }

    #[test]
    fn light_line_numbers_brackets_and_diagnostics_stand_out() {
        let s = Style::light();
        let d = s.diagnostics;
        for color in [&s.brackets[..], &[s.muted, s.unmatched_bracket, d.error, d.warning, d.info, d.hint]].concat() {
            let ratio = contrast(color, s.background);
            assert!(ratio >= 3.0, "{color:?}: {ratio:.2}");
        }
    }

    #[test]
    fn the_light_syntax_theme_is_readable_on_the_light_preset() {
        let theme = crate::matcha_light_theme();
        let mut styled = 0;
        for capture in matcha_core::TokenTheme::vocabulary() {
            let Some(span) = theme.resolve(capture) else { continue };
            styled += 1;
            for surface in [Style::light().background, Style::light().popup.surface] {
                let ratio = contrast(Color::from_rgb8(span.fg.r, span.fg.g, span.fg.b), surface);
                assert!(ratio >= 4.5, "{capture}: {ratio:.2}");
            }
        }
        assert!(styled >= 20, "only {styled} captures styled");
    }

    #[test]
    fn a_theme_picks_the_preset_and_supplies_the_base_colors() {
        for (theme, preset) in [(Theme::Dracula, Style::dark()), (Theme::SolarizedLight, Style::light())] {
            let style = Style::from_theme(&theme);
            assert_eq!(style.background, theme.palette().background.base.color);
            assert_eq!(style.popup.text, theme.palette().background.base.text);
            assert_eq!(style.popup.surface, preset.popup.surface);
            assert_eq!(style.bar, preset.bar);
        }
    }
}

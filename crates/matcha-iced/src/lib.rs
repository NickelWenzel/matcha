//! `matcha-iced` — the iced 0.15 integration for the matcha code editor.
//!
//! Turns [`matcha_core`] into an on-screen widget: a direct
//! `iced::advanced::Widget` (deliberately *not* a `canvas::Program`, because
//! only the low-level widget API exposes the `operate()` hook needed to join
//! iced's focus/operation protocol), with a gutter, N-caret selections, syntect
//! or tree-sitter (the `tree-sitter` feature) highlighting, diagnostic
//! squiggles, a completion popup, and hover.
//!
//! # Two tiers
//!
//! - [`CodeEditor`] — **start here.** The batteries-included tier: it owns a
//!   [`matcha_core::Document`] and runs the highlighting, find, focus, and
//!   language-intelligence plumbing internally, so integrating is three wires
//!   ([`update`](CodeEditor::update), [`view`](CodeEditor::view),
//!   [`subscription`](CodeEditor::subscription)) plus registering
//!   [`required_fonts`] at startup. Highlighting is coloured at load with no
//!   scroll needed; the find bar, selection, undo, and folding are on by default.
//!   See `examples/minimal`.
//! - [`Editor`] — the low-level *controlled* widget: it renders a `Document` and
//!   emits semantic [`Action`]s the application applies by hand. Full control,
//!   all the plumbing on you.
//!
//! The minimal integration:
//!
//! ```no_run
//! use iced::time::Instant;
//! use iced::{Element, Subscription, Task};
//! use matcha_iced::{CodeEditor, Event};
//!
//! struct App { editor: CodeEditor }
//!
//! #[derive(Debug, Clone)]
//! enum Message { Editor(Event) }
//!
//! impl App {
//!     fn new() -> Self { Self { editor: CodeEditor::new("fn main() {}\n") } }
//!     // `now` comes from iced: run the app with `iced::application::timed`.
//!     fn update(&mut self, m: Message, now: Instant) -> Task<Message> {
//!         match m { Message::Editor(e) => self.editor.update(e, now).map(Message::Editor) }
//!     }
//!     fn view(&self) -> Element<'_, Message> { self.editor.view().map(Message::Editor) }
//!     fn subscription(&self) -> Subscription<Message> {
//!         self.editor.subscription().map(Message::Editor)
//!     }
//! }
//! ```
//!
//! # iced's features
//!
//! This crate turns on no renderer, executor or window backend. The app names them in its own
//! `iced` entry. `x11` and `wayland` are the Linux window backends:
//!
//! ```toml
//! iced = { version = "0.15.0-dev", default-features = false, features = ["wgpu", "crisp", "web-colors", "thread-pool", "x11", "wayland"] }
//! ```
//!
//! Add `linux-theme-detection` if the app follows the system theme. Without it, iced's default
//! theme on Linux is always light.
//!
//! # Highlighting
//!
//! [`CodeEditor::language`] takes either backend's grammar, and the cargo
//! features of the same names forward to `matcha-core`:
//!
//! | feature | default | grammar | adds |
//! |---------|---------|---------|------|
//! | `syntect` | on | `matcha_core::SyntaxDef` (`.sublime-syntax`) | documents of 2 MiB or more tokenize on worker threads, natively |
//! | `tree-sitter` | off | `matcha_core::TreeSitterDef` (grammar crate + highlights query) | the parse runs on the UI thread, a budgeted slice per frame |
//! | `lsp` | off | | `matcha_iced::lsp`, the language-server client |
//! | `lsp-websocket` | off | | `lsp`, plus the client's WebSocket transport |
//! | `minimap` | off | | `CodeEditor::minimap`, through iced's image support |
//!
//! ```no_run
//! # #[cfg(feature = "syntect")]
//! # fn syntect(sublime_syntax: &str) -> Result<(), Box<dyn std::error::Error>> {
//! use matcha_core::SyntaxDef;
//! use matcha_iced::CodeEditor;
//!
//! let editor = CodeEditor::new("fn main() {}\n").language(SyntaxDef::from_sublime_syntax(sublime_syntax)?);
//! # Ok(())
//! # }
//! ```
//!
//! ```no_run
//! # #[cfg(feature = "tree-sitter")]
//! # fn tree_sitter() -> Result<(), Box<dyn std::error::Error>> {
//! use matcha_core::TreeSitterDef;
//! use matcha_iced::CodeEditor;
//!
//! let grammar = TreeSitterDef::new(tree_sitter_rust::LANGUAGE, tree_sitter_rust::HIGHLIGHTS_QUERY)?;
//! let editor = CodeEditor::new("fn main() {}\n").language(grammar);
//! # Ok(())
//! # }
//! ```
//!
//! [`matcha_dark_theme`] is the default theme in every build. A host's own
//! [`TokenTheme`](matcha_core::TokenTheme), from a `.tmTheme` or
//! `TokenTheme::builder()`, goes to [`CodeEditor::theme`] and colors either
//! backend. [`matcha_light_theme`] is its counterpart for a light background.
//!
//! The rest of the interface follows the app's [`iced::Theme`], light or dark;
//! [`CodeEditor::style`] customizes it, color by color. See [`style`].

#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod clipboard;
pub mod code_editor;
mod comment_marker;
pub mod editor;
mod geo;
#[cfg(test)]
mod headless;
#[cfg(feature = "syntect")]
mod highlight_pool;
pub mod keymap;
pub mod metrics;
mod minimap;
pub mod popup;
pub mod style;

pub use code_editor::{CodeEditor, Event};
pub use editor::{default_autoscroll_margin, Action, Editor, Wake, SCROLLBAR_WIDTH};
pub use metrics::Metrics;
pub use style::Style;

/// The Language Server Protocol client, re-exported so a host names one crate:
/// `matcha_iced::lsp::Client`, `matcha_iced::lsp::client::Events`, `matcha_iced::lsp::update`.
/// Needs the `lsp` feature.
#[cfg(feature = "lsp")]
pub use matcha_lsp as lsp;

/// The bundled [Codicon](https://github.com/microsoft/vscode-codicons) icon font
/// (v0.0.45) — VS Code's own UI glyph set. The host application **must** load
/// these bytes into iced's font system at startup (e.g.
/// `iced::application(..).fonts([matcha_iced::CODICON_FONT])`); after that the
/// widget's fold-gutter chevrons and any app chrome can draw glyphs in the
/// [`CODICON`] font. Icons © Microsoft, CC BY 4.0 (see `assets/CODICON-LICENSE.md`).
pub const CODICON_FONT: &[u8] = include_bytes!("../assets/codicon.ttf");

/// The [`iced::Font`] handle for the bundled [`CODICON_FONT`] (family `"codicon"`).
pub const CODICON: iced::Font = iced::Font::new("codicon");

/// Fira Code, the editor's text font on wasm32: a browser gives iced no system
/// fonts, so [`Font::MONOSPACE`](iced::Font::MONOSPACE) would resolve to
/// nothing there. Its programming ligatures (`->`, `=>`, `!=`, …) render within
/// a highlight token. [`required_fonts`] includes it on wasm32 only. SIL Open
/// Font License 1.1 (see `assets/FIRA-CODE-LICENSE.md`).
pub const FIRA_CODE_FONT: &[u8] = include_bytes!("../assets/fira-code.ttf");

/// The editor's default text font: [`iced::Font::MONOSPACE`] natively, the
/// bundled [`FIRA_CODE_FONT`] on wasm32.
pub const DEFAULT_FONT: iced::Font =
    if cfg!(target_arch = "wasm32") { iced::Font::new("Fira Code") } else { iced::Font::MONOSPACE };

/// Every font the widget needs registered in iced's font system at startup —
/// register them all and the fold-gutter chevrons and find-bar icons render;
/// omit one and its glyphs fall back to per-machine tofu. One owner so an
/// integrator can load the whole set instead of enumerating it by hand
/// ([`CODICON_FONT`], plus the [`FIRA_CODE_FONT`] text font on wasm32):
/// `app.fonts(matcha_iced::required_fonts().iter().copied())`.
#[must_use]
pub fn required_fonts() -> &'static [&'static [u8]] {
    #[cfg(target_arch = "wasm32")]
    return &[CODICON_FONT, FIRA_CODE_FONT];
    #[cfg(not(target_arch = "wasm32"))]
    &[CODICON_FONT]
}

/// The bundled **Matcha Dark** syntax theme — an original, MIT-licensed dark
/// theme (the one that shipped with 0.1.0). It is the sensible default so a host
/// gets colored text from a grammar alone, without supplying a `.tmTheme`: the
/// batteries-included editor tier applies it unless the host overrides it with
/// another [`TokenTheme`](matcha_core::TokenTheme).
///
/// The theme is compiled in, so parsing it cannot fail at runtime — a malformed
/// asset is a packaging bug the crate's own tests catch, not a caller error.
/// That is why this returns the theme directly rather than a `Result`. Without
/// the `syntect` feature the same colors are built in code, as capture styles.
#[must_use]
pub fn matcha_dark_theme() -> matcha_core::TokenTheme {
    #[cfg(feature = "syntect")]
    return matcha_core::TokenTheme::from_tm_theme(include_str!("../assets/matcha-dark.tmTheme"))
        .expect("bundled Matcha Dark theme parses");
    #[cfg(not(feature = "syntect"))]
    captures(&MATCHA_DARK)
}

/// The bundled **Matcha Light** syntax theme: [`matcha_dark_theme`]'s
/// counterpart for a light background, with the same hue for each kind of
/// token. Pass it to [`CodeEditor::theme`], and to [`CodeEditor::set_theme`]
/// when the app turns light: the editor's interface follows the app's
/// [`iced::Theme`] by itself, but its syntax colors don't.
#[must_use]
pub fn matcha_light_theme() -> matcha_core::TokenTheme {
    #[cfg(feature = "syntect")]
    return matcha_core::TokenTheme::from_tm_theme(include_str!("../assets/matcha-light.tmTheme"))
        .expect("bundled Matcha Light theme parses");
    #[cfg(not(feature = "syntect"))]
    captures(&MATCHA_LIGHT)
}

/// A bundled theme's colors, for the build that can't parse the `.tmTheme`s.
/// Tests keep them equal to the assets.
#[cfg(any(test, not(feature = "syntect")))]
struct Tokens {
    foreground: u32,
    comment: u32,
    keyword: u32,
    ty: u32,
    function: u32,
    string: u32,
    constant: u32,
    attribute: u32,
    punctuation: u32,
}

#[cfg(any(test, not(feature = "syntect")))]
const MATCHA_DARK: Tokens = Tokens {
    foreground: 0xDFE1E6,
    comment: 0x6A6F7A,
    keyword: 0xEC6A88,
    ty: 0x4FB6C7,
    function: 0xE0B658,
    string: 0xA3C76D,
    constant: 0xB08CE0,
    attribute: 0xC99668,
    punctuation: 0x9AA0AB,
};

#[cfg(any(test, not(feature = "syntect")))]
const MATCHA_LIGHT: Tokens = Tokens {
    foreground: 0x24272E,
    comment: 0x6B707B,
    keyword: 0xB8174F,
    ty: 0x006A80,
    function: 0x855800,
    string: 0x3A6B00,
    constant: 0x6F42C1,
    attribute: 0x9A4600,
    punctuation: 0x5A606B,
};

#[cfg(any(test, not(feature = "syntect")))]
fn captures(tokens: &Tokens) -> matcha_core::TokenTheme {
    use matcha_core::{Rgba, SpanStyle};
    let rgba = |hex: u32| Rgba { r: (hex >> 16) as u8, g: (hex >> 8) as u8, b: hex as u8, a: 0xff };
    // Every styled vocabulary capture, spelled out rather than left to prefix
    // fallback, so the comparison with the asset covers each one.
    let captures = [
        ("attribute", tokens.attribute),
        ("comment", tokens.comment),
        ("constant.builtin", tokens.constant),
        ("constructor", tokens.function),
        ("escape", tokens.constant),
        ("function", tokens.function),
        ("function.builtin", tokens.function),
        ("function.macro", tokens.function),
        ("function.method", tokens.function),
        ("keyword", tokens.keyword),
        ("number", tokens.constant),
        ("operator", tokens.keyword),
        ("punctuation", tokens.punctuation),
        ("punctuation.bracket", tokens.punctuation),
        ("punctuation.delimiter", tokens.punctuation),
        ("string", tokens.string),
        ("string.escape", tokens.constant),
        ("string.special", tokens.string),
        ("type", tokens.ty),
        ("type.builtin", tokens.ty),
    ];
    captures
        .into_iter()
        .fold(matcha_core::TokenTheme::builder().foreground(rgba(tokens.foreground)), |b, (capture, hex)| {
            b.capture(capture, SpanStyle { fg: rgba(hex), bold: false, italic: capture == "comment" })
        })
        .build()
}

/// Codicon glyph codepoints matcha draws. Names and values are from the codicon
/// `mapping.json` (verified against v0.0.45); the private-use-area codepoints are
/// only meaningful rendered in the [`CODICON`] font.
pub mod icon {
    /// `chevron-right` (U+EAB6) — the collapsed-fold gutter indicator, and the
    /// find bar's collapsed replace-row toggle.
    pub const CHEVRON_RIGHT: char = '\u{eab6}';
    /// `chevron-down` (U+EAB4) — the expanded-fold gutter indicator, and the
    /// find bar's expanded replace-row toggle.
    pub const CHEVRON_DOWN: char = '\u{eab4}';
    /// `arrow-up` (U+EAA1) — find "previous match".
    pub const ARROW_UP: char = '\u{eaa1}';
    /// `arrow-down` (U+EA9A) — find "next match".
    pub const ARROW_DOWN: char = '\u{ea9a}';
    /// `close` (U+EA76) — find "close".
    pub const CLOSE: char = '\u{ea76}';
    /// `replace` (U+EB3D) — find "replace this match".
    pub const REPLACE: char = '\u{eb3d}';
    /// `replace-all` (U+EB3C) — find "replace every match".
    pub const REPLACE_ALL: char = '\u{eb3c}';
    /// `case-sensitive` (U+EAB1) — the find bar's `Aa` option toggle.
    pub const CASE_SENSITIVE: char = '\u{eab1}';
    /// `preserve-case` (U+EB2E) — the replace bar's `AB` option toggle.
    pub const PRESERVE_CASE: char = '\u{eb2e}';
    /// `whole-word` (U+EB7E) — the find bar's `ab|` option toggle.
    pub const WHOLE_WORD: char = '\u{eb7e}';
    /// `regex` (U+EB38) — the find bar's `.*` option toggle.
    pub const REGEX: char = '\u{eb38}';
    /// `list-selection` (U+EB85) — the find bar's "find in selection" toggle.
    /// The codicon set names this glyph `list-selection`; `selection` is an
    /// alias for it, and is what VS Code calls the same button.
    pub const SELECTION: char = '\u{eb85}';
}

#[cfg(test)]
mod tests {
    /// The compiled-in themes must parse — the `expect`s would otherwise panic
    /// in every host that takes one. This is the packaging guard
    /// [`super::matcha_dark_theme`]'s doc comment promises.
    #[test]
    fn bundled_themes_parse() {
        let _ = super::matcha_dark_theme();
        let _ = super::matcha_light_theme();
    }

    #[cfg(feature = "syntect")]
    #[test]
    fn the_built_in_captures_match_the_tm_themes() {
        for (name, asset, tokens) in [
            ("dark", super::matcha_dark_theme(), &super::MATCHA_DARK),
            ("light", super::matcha_light_theme(), &super::MATCHA_LIGHT),
        ] {
            let built = super::captures(tokens);
            for capture in matcha_core::TokenTheme::vocabulary() {
                assert_eq!(built.resolve(capture), asset.resolve(capture), "{name} {capture}");
            }
            assert_eq!(built.foreground(), asset.foreground(), "{name}");
        }
    }
}

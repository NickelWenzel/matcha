# matcha

[![CI](https://github.com/NickelWenzel/matcha/actions/workflows/ci.yml/badge.svg)](https://github.com/NickelWenzel/matcha/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/matcha-iced)](https://crates.io/crates/matcha-iced)
[![docs.rs](https://img.shields.io/docsrs/matcha-iced)](https://docs.rs/matcha-iced)

A batteries-included code-editor widget for [iced](https://iced.rs) consisting of a
headless editing engine plus an `iced::advanced::Widget` that renders it.

matcha began as a fork of [scrive](https://github.com/robbym/scrive) by Robby Madruga.

![The matcha editor: syntax highlighting, multi-cursor rename, find and replace with match navigation and replace-all, code folding, and language-server features (inlay hints, hover, completion, signature help, diagnostics, goto definition and rename), then the whitespace marks](https://raw.githubusercontent.com/NickelWenzel/matcha/master/docs/showcase.gif)

<sub>The demo renders itself headlessly, with no external tools, and every run on the same machine gives the same recording:
`cargo run -p scratch --features capture --bin record_showcase --release -- docs/showcase.gif`</sub>

There are three crates:

- **`matcha-core`** is the headless engine. It has the rope-backed buffer,
  transactions with undo/redo, selections and multi-cursor, decorations that
  follow the text (diagnostics, find matches, snippet stops), an incremental
  syntax-highlight cache, folding, and the language-intelligence controllers.
  It imports no GUI crate.
- **`matcha-iced`** is the widget. It draws the text, gutter, carets,
  selections, bracket-pair colors, indent guides, diagnostic squiggles and fold
  chevrons, plus the completion, hover and signature-help popups. It depends on
  `matcha-core`, never the other way around.
- **`matcha-lsp`** is a Language Server Protocol client. It owns the connection
  to the server (a child process, TCP, a WebSocket, or an in-process server),
  keeps the server's copy of each open document in sync, and turns its replies
  into per-document updates. It depends on `matcha-core` and no GUI crate.
  `matcha-iced` pulls it in behind its `lsp` feature.

## Features

- **Rope-backed buffer.** Background work gets an O(1) snapshot. Text offsets
  are `u32`, and that is the only limit on document size.
- **Atomic transactions.** Every edit is one transaction, and matcha derives its
  inverse from the edit itself. Undo and redo update the view through the same
  code as forward edits.
- **Multi-cursor editing**, with column (box) selection and word-wise motion.
- **Syntax highlighting** from [syntect](https://github.com/trishume/syntect)
  `.sublime-syntax` grammars or [tree-sitter](https://tree-sitter.github.io)
  grammars, picked per editor. It is incremental and only covers the viewport.
  The app supplies the grammar. `matcha-iced` comes with a default theme, and
  `matcha-core` with none.
- **Bracket-pair colors, bracket matching and indent guides.** Per language, you
  can opt in to skipping brackets inside line comments, strings and char
  literals. That check looks at one line at a time.
- **Code folding** with gutter chevrons, nested folds, folds within a line, and
  caret movement that respects them.
- **Visible whitespace** (optional). Spaces are drawn as `·` and tabs as `→`.
- **Find and replace** by literal text, whole word or regex, with `$1` capture
  groups in the replacement. You can search within a selection and preserve case
  when replacing. Replace-all is a single undo step. Each edit repairs the match
  set around it, so highlighted matches stay current. The editor highlights at
  most 10,000 matches, but replace-all covers every one.
- **Language intelligence.** Your application answers completion, signature help
  and hover, either by implementing a trait or by replying to a request later.
  Completions can insert snippets.
- **Language servers** (the `lsp` feature). One client per server handles many
  documents, with incremental sync (including undo), diagnostics, completion, signature help,
  hover, goto definition, rename across files, formatting and inlay hints. If
  the text moved while a reply was in flight, the client drops the reply. It
  also restarts a server that crashes.
- **Diagnostics** as squiggles, hover text and scrollbar marks.

On each keystroke, carets, find matches, diagnostics and snippet stops move
through a windowed or O(log n) update, so typing doesn't slow down as the
document grows. Starting a search and replace-all still scan the whole text.

## Design

Each fact has one owner. Every derived position moves through a single mapping
function on every edit, and every change is one atomic transaction with an
inverse derived from it. Two copies of the same fact therefore can't drift
apart, whether you are editing or undoing.

The editor is an `iced::advanced::Widget` rather than a `canvas::Program`,
because only the low-level widget API takes part in iced's focus and operation
protocol. The low-level `Editor` is a controlled widget. It borrows the
`Document` immutably to draw it and emits actions such as `Type`, `Move` and
`Undo`. Your application owns the `Document` and applies them. `CodeEditor`
wraps that widget, owns the `Document` itself, and does the plumbing for you.

## Quick start

`matcha-iced` isn't on crates.io yet, because it needs iced 0.15, which isn't
released. Until then, take matcha and iced from git. The patch has to be in your
own `Cargo.toml`, with the iced `rev` that matcha's workspace `Cargo.toml` uses:

```toml
[dependencies]
iced = { version = "0.15.0-dev", default-features = false, features = ["wgpu", "crisp", "web-colors", "thread-pool", "x11", "wayland"] }
matcha-iced = { git = "https://github.com/NickelWenzel/matcha" }
matcha-core = { git = "https://github.com/NickelWenzel/matcha" } # for grammars and themes

[patch.crates-io]
iced = { git = "https://github.com/iced-rs/iced", rev = "10e9b995eb5af74dbac08ed62b01971fe7e495b2" }
```

`matcha-iced` turns on no renderer, executor or window backend, so the `iced`
entry names them: `wgpu`, `thread-pool`, and `x11` and `wayland` for Linux. Add
`linux-theme-detection` if your app follows the system theme. Without it, iced's
default theme on Linux is always light.

`CodeEditor` owns the document and runs highlighting, find, focus and language
intelligence itself. You wire up `update`, `view` and `subscription`, and
register the bundled font:

```rust
use iced::time::Instant;
use iced::{Element, Subscription, Task};
use matcha_iced::{CodeEditor, Event};

struct App { editor: CodeEditor }

#[derive(Debug, Clone)]
enum Message { Editor(Event) }

impl App {
    fn new() -> Self { Self { editor: CodeEditor::new("fn main() {}\n") } }
    // `now` comes from iced: run the app with `iced::application::timed`.
    fn update(&mut self, m: Message, now: Instant) -> Task<Message> {
        match m { Message::Editor(e) => self.editor.update(e, now).map(Message::Editor) }
    }
    fn view(&self) -> Element<'_, Message> { self.editor.view().map(Message::Editor) }
    fn subscription(&self) -> Subscription<Message> {
        self.editor.subscription().map(Message::Editor)
    }
}
```

Attach a grammar with `.language(grammar)` (the text is colored as soon as it
loads) and override defaults with `.theme(..)`, `.find(..)`,
`.completions(..)`, `.hover(..)`, and `.signature(..)`. For full control, use
the low-level `Editor` widget.

Ctrl+/ toggles line comments, Ctrl+K Ctrl+C adds them and Ctrl+K Ctrl+U removes
them. The marker comes from the grammar's language name (`//` for Rust, `#` for
Python). For a language the editor doesn't know, or to use another marker, call
`.line_comment(Some(".."))`.

You **must** register the bundled font with
`iced::application(..).fonts([matcha_iced::CODICON_FONT])`. Without it, the fold
chevrons and find-bar icons don't render.

## Syntax highlighting

Highlighting has two backends, each behind a cargo feature of the same name.
You pick one per editor, both produce the same spans, and one `TokenTheme`
colors both.

| feature       | default | grammar                      | the app supplies                                    |
|---------------|---------|------------------------------|-----------------------------------------------------|
| `syntect`     | on      | `matcha_core::SyntaxDef`     | a `.sublime-syntax` file                            |
| `tree-sitter` | off     | `matcha_core::TreeSitterDef` | a grammar crate's `LANGUAGE` and a highlights query |

Both features can be on at once. `matcha-iced` forwards them to `matcha-core`.
With `syntect`, a document of 2 MiB or more tokenizes on worker threads
(natively). A tree-sitter parse runs on the UI thread, a budgeted slice per
frame, and the parse tree stays in memory while the document is open. With
tree-sitter-rust it measured 28 times the text's size on matcha's own sources
and 36 times on a denser generated corpus.

```rust
use matcha_core::{SyntaxDef, TreeSitterDef};
use matcha_iced::CodeEditor;

// syntect
let grammar = SyntaxDef::from_sublime_syntax(include_str!("rust.sublime-syntax"))?;
let editor = CodeEditor::new(source).language(grammar);

// tree-sitter
let grammar = TreeSitterDef::new(tree_sitter_rust::LANGUAGE, tree_sitter_rust::HIGHLIGHTS_QUERY)?;
let editor = CodeEditor::new(source).language(grammar);
```

`tree_sitter_rust::LANGUAGE` goes in as it is, with no `.into()`. `.language`
takes anything that converts into a `matcha_core::Grammar`, and so does
`Document::set_syntax` when you drive the core without the widget. For a
tree-sitter-only build with no syntect in the dependency tree, change the
dependencies from the quick start and keep the patch:

```toml
[dependencies]
iced = { version = "0.15.0-dev", default-features = false, features = ["wgpu", "crisp", "web-colors", "thread-pool", "x11", "wayland"] }
matcha-iced = { git = "https://github.com/NickelWenzel/matcha", default-features = false, features = ["tree-sitter"] }
matcha-core = { git = "https://github.com/NickelWenzel/matcha", default-features = false }
tree-sitter-rust = "0.24"
```

The default theme is the bundled Matcha Dark. `matcha_light_theme()` is its
counterpart for light backgrounds. `.theme(..)` takes one of those or your own
`TokenTheme`, parsed from a `.tmTheme` (`TokenTheme::from_tm_theme`, which
needs `syntect`) or built in code:

```rust
use matcha_core::{Rgba, SpanStyle, TokenTheme};

let rgb = |r, g, b| Rgba { r, g, b, a: 0xff };
let plain = |fg| SpanStyle { fg, bold: false, italic: false };
let theme = TokenTheme::builder()
    .foreground(rgb(0xdf, 0xe1, 0xe6))
    .capture("keyword", plain(rgb(0xec, 0x6a, 0x88)))
    .capture("function", plain(rgb(0xe0, 0xb6, 0x58)))
    .build();
```

Capture names are tree-sitter's, and a dotted name falls back to its prefix:
`function.method` takes `function`'s style unless it has its own.
`TokenTheme::vocabulary()` lists the standard names. Each maps to TextMate
scopes, so a builder theme colors syntect too, and a `.tmTheme` colors
tree-sitter captures. `resolve(name)` returns the style a capture gets, and
`foreground()` the plain-text color.

### Interface colors, light and dark

Everything but the syntax tokens (background, selection, brackets, popups, the
find bar) follows your app's `iced::Theme`, light or dark. `.style(..)`
customizes it. Start from `Style::from_theme`, `Style::light()` or
`Style::dark()` and assign the colors to change.

```rust
use iced::{color, Theme};
use matcha_iced::{matcha_light_theme, CodeEditor, Style};

let editor = CodeEditor::new(source)
    .language(grammar)
    .theme(matcha_light_theme())
    .style(|theme: &Theme| {
        let mut style = Style::from_theme(theme);
        style.popup.surface = color!(0xFFFBF0);
        style
    });
```

The syntax theme doesn't follow the app's. When the app switches between light
and dark, call `set_theme` with the matching `TokenTheme`.

### Tree-sitter on wasm32

The `tree-sitter` feature builds for `wasm32-unknown-unknown`, but a grammar
crate compiles C. Grammars generated with the tree-sitter CLI 0.26 template or
later build as they are. Older ones, such as tree-sitter-rust 0.24, fail on
`stdlib.h` unless their C compiler sees the libc headers that
`tree-sitter-language` ships. In this repository, run
`eval "$(scripts/wasm-cflags.sh)"` first. Elsewhere, set
`CFLAGS_wasm32_unknown_unknown="-isystem <tree-sitter-language source dir>/wasm/include"`.

## Examples

```bash
cargo run -p minimal   # the CodeEditor quick start above
cargo run -p scratch   # rust-analyzer, on a scratch crate
cargo run -p tree_sitter   # the quick start with a tree-sitter grammar
```

`scratch` is a working editor on rust-analyzer, over a sample Rust document. You
can type, select, find (Ctrl+F), fold and undo, with hover, completion and inlay
hints. It needs rust-analyzer on `PATH`, and runs a demo server without it.

## License

MIT.

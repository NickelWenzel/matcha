# matcha

[![CI](https://github.com/NickelWenzel/matcha/actions/workflows/ci.yml/badge.svg)](https://github.com/NickelWenzel/matcha/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/matcha-iced)](https://crates.io/crates/matcha-iced)
[![docs.rs](https://img.shields.io/docsrs/matcha-iced)](https://docs.rs/matcha-iced)

<p align="center"><img src="docs/assets/logo.svg" width="160" alt="matcha logo"></p>

A batteries-included code-editor widget for [iced](https://iced.rs) consisting of a
headless editing engine plus an `iced::advanced::Widget` that renders it.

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
- **A minimap** (the `minimap` feature) left of the scrollbar, with the syntax
  colors, selections, find matches and diagnostics. Click it to jump, or drag
  its slider to scroll.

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
| ------------- | ------- | ---------------------------- | --------------------------------------------------- |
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

## Language servers

Enable the `lsp` feature and `matcha_iced::lsp` re-exports the client. An
`lsp::Client` talks to one server over a connection it owns, and the builder's
last call picks the transport:

| call                   | transport                                                                              | targets            |
| ---------------------- | -------------------------------------------------------------------------------------- | ------------------ |
| `.stdio(command)`      | spawns the server and talks over its stdin and stdout                                  | native             |
| `.connect(address)`    | TCP: dials a server that listens                                                       | native             |
| `.listen(socket_addr)` | TCP: waits for the server to dial in                                                   | native             |
| `.websocket(url)`      | `ws://` or `wss://`, one JSON-RPC message per text frame (the `lsp-websocket` feature) | native and browser |
| `.memory(connection)`  | an in-process server on an `lsp::lsp_server::Connection`                               | every target       |

The call returns the client and a stream of events. Run the stream as a task
and hand each event back to the client:

```rust
// Boot: one client per server, one open_lsp per editor.
let (mut client, events) = lsp::Client::builder()
    .root(lsp::uri::from_path(&workspace).expect("an absolute path"))
    .stdio(Command::new("rust-analyzer"))?;
editor.open_lsp(&mut client, &uri, "rust")?;
let task = Task::run(events, Message::Lsp);

// After every editor update: sync. The client sends what the edit needs.
let task = editor.update(event, now).map(Message::Editor);
let synced = editor.sync_lsp(&mut client);
// synced.jump: a hint's label part in another tab, so call that editor's jump().

// For every event from the stream.
for update in client.receive(event) {
    match update {
        lsp::Update::Document(document) => {
            // Route to the editor whose document().doc_id() == document.doc_id().
            let applied = editor.apply_lsp(&mut client, document);
            // applied.jump: a definition in another tab, so call that editor's jump().
        }
        lsp::Update::Status(status) => {}   // Starting, Running, Restarting, Stopped
        lsp::Update::Log(entry) => {}       // stderr, window/logMessage, window/showMessage
        lsp::Update::Error(error) => {}     // a reply that didn't decode, a failed request
        lsp::Update::FileEdits(edits) => {} // a rename's edits to a file that isn't open
        lsp::Update::Notification(_) | lsp::Update::Trace(_) => {}
    }
}
```

When the server crashes or the connection drops, requests in flight settle
empty at once, and the client brings the server back with the editors still
attached: stdio spawns it again, `connect` and `websocket` dial again. By
default it gives up when a fifth loss falls within 3 minutes. `.restart(..)`
changes that, and `client.restart()` tries again by hand. An in-process server
and a `listen` client are never brought back.

`client.shutdown()` sends `shutdown` and `exit`. Over stdio, TCP and WebSocket
the client then gives the server a grace period to go before it kills the
process or closes the connection. An in-process server gets both messages
without any wait. Hand the documents `shutdown()` returns to `apply_lsp`, and
exit the app on `Status::Stopped(Reason::Shutdown)`. Dropping the client sends
the same goodbye. Over stdio, TCP and WebSocket a worker thread runs it, and
the process exit can cut it short.

Inlay hints are opt-in per editor: `.inlay_hints(true)`, or `set_inlay_hints` at
runtime. The editor schedules the fetches itself, and `sync_lsp` sends them.
Hovering a hint shows its tooltip, Ctrl+click on a part jumps, and a
double-click inserts the hint's text. The library binds no toggle key.

`examples/lsp` runs two tabs against a scripted in-process server and shows
the traffic. `crates/matcha-lsp/README.md` covers the client in depth.

## Minimap

Enable the `minimap` feature and call `.minimap(true)`, or `set_minimap` at
runtime. The map is off until then, and the library binds no toggle key. It is
drawn as images, so the feature also turns on iced's image support.

The map takes its width from the text. If you float something over the top
right corner of the editor, `Action::MinimapResized` tells you how much room to
leave. `Style::minimap` holds the slider's colors.

## Examples

```bash
cargo run -p minimal   # the CodeEditor quick start above
cargo run -p scratch   # rust-analyzer, on a scratch crate
cargo run -p scratch -- path/to/file.rs   # …or on your file
cargo run -p tree_sitter   # the quick start with a tree-sitter grammar
cargo run -p lsp   # two tabs on a scripted language server
```

`scratch` is a working editor on rust-analyzer. You can type, select, find
(Ctrl+F), fold and undo, with hover, completion, signature help, goto definition
(F12) and rename (F2). Without a path it opens a sample Rust document in a
scratch crate that it writes to the temp directory.

It needs rust-analyzer on `PATH`. Without it, the window runs an in-process demo
server and the status line says why. The server's status and latest log line sit
under the editor. `scratch` restarts the server if it crashes and shuts it down
when the window closes.

Ctrl+S (Cmd+S on macOS) saves, which also refreshes rust-analyzer's `cargo check`
diagnostics. The button by the status line turns check-on-save off and on. Ctrl+I
toggles the inlay hints, Ctrl+Shift+W the whitespace marks, and Ctrl+Shift+T
switches between the dark and the light theme. Ctrl+Shift+M shows
or hides the map.

`lsp` shows the traffic panel next to the editor. Press F12 on `greet` to jump to
its definition, F2 to rename it across both files, or Shift+Alt+F to format. Its
main.rs shows inlay hints. Ctrl+click `name:` to jump to the parameter,
double-click `: String` to insert it, and press Ctrl+I to turn the hints off and
on.

## Web (wasm32)

All three crates build for `wasm32-unknown-unknown`, and the examples above run
in the browser, where `scratch` talks to the demo server.

The web has no system fonts, so on wasm32 the editor defaults to the bundled Fira
Code (`FIRA_CODE_FONT`),
ligatures included, and `required_fonts()` contains it. Enable iced's `fira-sans` feature for
UI text such as the find bar.

The example pages draw with WebGPU only. In a browser without it, a line of text
says so. For those browsers, build an example with `--features webgl`, or enable
iced's `webgl` feature in your own app. Safari 26 shows iced pages black
([wgpu issue 10460](https://github.com/gfx-rs/wgpu/issues/10460)). `webgl` doesn't
help there, because iced prefers WebGPU wherever the browser has it.

There are no threads, so matcha highlights a large document on the UI thread
instead of the background pool. The LSP client works in the browser over a WebSocket
(`lsp-websocket`) or against an in-process server. Stdio and TCP are native
only.

Tree-sitter grammars build for the browser too, but older grammar crates need
extra C flags. See [Tree-sitter on wasm32](#tree-sitter-on-wasm32).

Serve an example as a web app with [Trunk](https://trunkrs.dev) (it fetches
the matching `wasm-bindgen` itself):

```bash
cd examples/scratch   # or lsp, minimal, tree_sitter
eval "$(../../scripts/wasm-cflags.sh)"   # tree-sitter-rust needs the wasm libc headers
trunk serve   # add --features webgl for browsers without WebGPU
```

`trunk build --release` builds the small page to ship.

The `wasm-bindgen` that Trunk downloads is slower than one compiled on your machine. This
makes rebuilds about 40 % faster:

```bash
cargo install wasm-bindgen-cli --version 0.2.108 --locked
```

The version must match `wasm-bindgen` in your `Cargo.lock`. Otherwise Trunk downloads its
own without saying so.

## Fast rebuilds and small pages

### iced's features

iced's default features don't fit every app, so turn them off and name the ones you
need. An app that runs natively and in the browser has three entries:

```toml
[dependencies]
iced = { version = "0.15.0-dev", default-features = false, features = ["wgpu", "crisp", "web-colors"] }

[target.'cfg(not(target_family = "wasm"))'.dependencies]
iced = { version = "0.15.0-dev", default-features = false, features = ["thread-pool", "x11", "wayland"] }

[target.'cfg(target_family = "wasm")'.dependencies]
iced = { version = "0.15.0-dev", default-features = false, features = ["fira-sans"] }
```

What happens when you leave one out:

| feature                 | without it                                                                                |
| ----------------------- | ----------------------------------------------------------------------------------------- |
| `wgpu`                  | with no other renderer, a dev build draws nothing and a release build stops with an error |
| `thread-pool`           | without `tokio` or `smol` instead, a native build stops with an error                     |
| `x11`, `wayland`        | with neither, a Linux build stops: winit calls the platform unsupported                   |
| `crisp`                 | edges aren't snapped to pixels                                                            |
| `web-colors`            | colors blend differently                                                                  |
| `linux-theme-detection` | iced's default theme on Linux is always light                                             |
| `tiny-skia`             | the app has no fallback on a machine without a GPU                                        |
| `fira-sans`             | in the browser, labels such as the find bar's match count disappear                       |

### Profiles

Cargo takes profiles from your workspace only, never from a library. These come
from matcha's own, to copy into your root `Cargo.toml`:

```toml
# Backtraces keep file and line. For a debugger, `CARGO_PROFILE_DEV_DEBUG=full` brings variables back.
[profile.dev]
debug = "line-tables-only"

# A web page while editing. wasm-bindgen's time grows with the number of functions, and optimized
# dependencies have less than half as many.
[profile.web-dev]
inherits = "dev"
debug = false

[profile.web-dev.package."*"]
opt-level = 1

# A web page as shipped.
[profile.web]
inherits = "release"
opt-level = "z"
lto = true
codegen-units = 1

# Highlighting a file takes 1.7 times as long when these are built for size.
[profile.web.package]
fancy-regex = { opt-level = 3 }
matcha-core = { opt-level = 3 }
memchr = { opt-level = 3 }
regex-automata = { opt-level = 3 }
ropey = { opt-level = 3 }
syntect = { opt-level = 3 }
```

Name only crates your app has. With the `tree-sitter` feature, add `tree-sitter` and
each of your grammar crates at `opt-level = 3`. Without `syntect`, drop `syntect` and
`fancy-regex`.

Trunk picks the two web profiles from your `index.html`, so `trunk serve` and
`trunk build --release` need no flags:

```html
<link data-trunk rel="rust" href="Cargo.toml"
      data-cargo-profile-dev="web-dev" data-cargo-profile-release="web" data-wasm-opt="z" />
```

### kache

If you compile through [kache](https://github.com/kunobi-ninja/kache), put this in your
`.cargo/config.toml`. It keeps every workspace crate incremental, where kache would go
back to its cache every few builds:

```toml
[env]
KACHE_PRESERVE_INCREMENTAL = "1"
```

## Acknowledgements

matcha began as a fork of [scrive](https://github.com/robbym/scrive) by Robby Madruga.

## License

MIT.

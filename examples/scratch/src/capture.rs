//! Headless render-to-PNG — the self-validation capture path.
//!
//! Renders one frame of an iced view without a window, with the renderer the
//! window uses, and writes it to a PNG. That needs a graphics adapter. On a
//! machine with only OpenGL, set `WGPU_BACKEND=gl`.

use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

use iced::advanced::{mouse, renderer, shell};
use iced::time::Instant;
use iced::{Element, Font, Pixels, Point, Size, Theme};
use iced_runtime::user_interface::{Cache, UserInterface};
use matcha_core::Granularity;
use matcha_iced::{lsp, Action, Event};

use super::{light_requested, long_sample, App, Message, LARGE_DOC};

/// The `--capture-whitespace` document: every way whitespace lands in a row.
/// `fold_all` collapses both bracket pairs, so marks sit on the block header's
/// `} // end` tail and on both sides of the inline `[ … ]` chip.
const WHITESPACE_SAMPLE: &str = concat!(
    "// Whitespace marks: a dot per space, an arrow per tab.\n",
    "\tafter 0 cells\n",
    "a\tafter 1 cell\n",
    "ab\tafter 2 cells\n",
    "abc\tafter 3 cells\n",
    "let  spaced   out    = 4;\n",
    "let trailing = 1;   \n",
    "fn folded() {\n",
    "    let hidden = 2;\n",
    "} // end  \n",
    "let list = [1,  2,\t3];  \n",
    "\t \tmixed \t indent\n",
);

/// Renders what a `--capture*` flag in `args` asks for. False without such a flag.
pub fn run(args: &[String]) -> bool {
    // Headless: no iced runtime stamps the messages, so one fixed instant
    // stands in for all of them.
    let now = Instant::now();
    if let Some(i) = args.iter().position(|a| a == "--capture") {
        let path = args.get(i + 1).map_or("scratch.png", String::as_str);
        let (app, events) = headless(&long_sample(), now);
        save(app, events, now, path);
        return true;
    }

    // Fold-geometry verification harness (see the docs of `main.rs`): collapse every
    // collapsible pair, then render one frame — maximal fold geometry on screen.
    if let Some(i) = args.iter().position(|a| a == "--capture-folds") {
        let path = args.get(i + 1).map_or("scratch-folds.png", String::as_str);
        let (mut app, events) = headless(&long_sample(), now);
        app.editor.fold_all();
        save(app, events, now, path);
        return true;
    }

    // Find+replace layout harness (see the docs of `main.rs`): open the bar with the
    // replace row expanded over a live query and an active match, then render one
    // frame — chevron, both inputs, the match count, and every button on screen.
    if let Some(i) = args.iter().position(|a| a == "--capture-find") {
        let path = args.get(i + 1).map_or("scratch-find.png", String::as_str);
        let (mut app, events) = headless(&long_sample(), now);
        let ev = |e| Message::Editor(e);
        let _ = app.update(ev(Event::OpenReplace), now); // find + the replace row out
        let _ = app.update(ev(Event::FindQuery("self".into())), now);
        let _ = app.update(ev(Event::ReplaceText("this".into())), now);
        // Latch two of the three options, so both the engaged and the resting
        // toggle style are on screen to compare.
        let _ = app.update(ev(Event::ToggleCase), now);
        let _ = app.update(ev(Event::ToggleWholeWord), now);
        let _ = app.update(ev(Event::TogglePreserveCase), now); // latch the replace box's AB
        // Scope find to a block of the sample, so the scope wash + its latched
        // toggle are on screen too.
        let _ = app.update(ev(Event::Editor(Action::DragSelect {
            granularity: Granularity::Char,
            origin: 0,
            head: 600,
        })), now);
        let _ = app.update(ev(Event::ToggleFindInSelection), now);
        let _ = app.update(ev(Event::FindNext), now); // activate a match ⇒ a real "N of M"
        save(app, events, now, path);
        return true;
    }

    // Whitespace-mark harness (see the docs of `main.rs`): the dedicated sample with
    // every pair folded and the marks on.
    if let Some(i) = args.iter().position(|a| a == "--capture-whitespace") {
        let path = args.get(i + 1).map_or("scratch-whitespace.png", String::as_str);
        let (mut app, events) = App::demo(WHITESPACE_SAMPLE, now);
        app.editor.fold_all();
        let _ = app.update(Message::ToggleWhitespace, now);
        save(app, Some(events), now, path);
        return true;
    }
    false
}

/// The app a capture renders, at `now`: `--large`'s corpus without a server, else the demo
/// server on `text`, with the stream [`App::settle`] needs.
fn headless(text: &str, now: Instant) -> (App, Option<lsp::client::Events>) {
    match LARGE_DOC.get() {
        Some(large) => (App::large(large), None),
        None => {
            let (app, events) = App::demo(text, now);
            (app, Some(events))
        }
    }
}

/// Settle `app` and render its editor to `path`.
fn save(mut app: App, events: Option<lsp::client::Events>, now: Instant, path: &str) {
    if let Some(mut events) = events {
        app.settle(&mut events, now);
    }
    if light_requested() {
        let _ = app.update(Message::ToggleTheme, now);
    }
    let (w, h) = render_to_png(app.editor_view(), 900, 560, &app.theme(), path);
    eprintln!("captured {w}x{h} -> {path}");
}

/// Render `view` at `width`×`height` logical pixels under `theme` and write the
/// result to `path` as an RGBA PNG. Returns the PNG's pixel dimensions.
fn render_to_png<Message>(
    view: Element<'_, Message, Theme, iced::Renderer>,
    width: u32,
    height: u32,
    theme: &Theme,
    path: impl AsRef<Path>,
) -> (u32, u32) {
    // Match the interactive app: load the bundled Codicon font into the global
    // font system so captured frames render the fold chevrons / find-bar glyphs
    // (otherwise cosmic-text would draw missing-glyph boxes). Idempotent.
    iced::advanced::graphics::text::font_system()
        .write()
        .expect("font system lock")
        .load_font(std::borrow::Cow::Borrowed(matcha_iced::CODICON_FONT));
    let settings = renderer::Settings {
        font: Font::default(),
        text_size: Pixels(14.0),
        ..renderer::Settings::default()
    };
    let mut renderer =
        iced::futures::executor::block_on(<iced::Renderer as renderer::Headless>::new(settings, None))
            .expect("a graphics adapter to render on");
    let logical = Size::new(width as f32, height as f32);
    let cursor = mouse::Cursor::Available(Point::new(width as f32 / 2.0, height as f32 / 2.0));

    // Build → update (RedrawRequested) → draw.
    let mut ui: UserInterface<'_, Message, Theme, iced::Renderer> =
        UserInterface::build(view, logical, Cache::new(), &mut renderer);
    let events = [iced::Event::Window(iced::window::Event::RedrawRequested(Instant::now()))];
    let mut published = shell::Bus::new();
    ui.update(
        &iced::window::Headless,
        &shell::Waker::noop(),
        &events,
        cursor,
        &mut renderer,
        &mut published,
    );
    ui.draw(&mut renderer, theme, &renderer::Style::default(), cursor);

    let rgba = renderer::Headless::screenshot(
        &mut renderer,
        Size::new(width, height),
        1.0,
        theme.palette().background.base.color,
    );

    encode_png(&rgba, width, height, path);
    (width, height)
}

/// Encode raw RGBA bytes to a PNG file.
fn encode_png(rgba: &[u8], width: u32, height: u32, path: impl AsRef<Path>) {
    let file = File::create(&path).expect("create PNG file");
    let mut encoder = png::Encoder::new(BufWriter::new(file), width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .expect("write PNG header")
        .write_image_data(rgba)
        .expect("write PNG data");
}

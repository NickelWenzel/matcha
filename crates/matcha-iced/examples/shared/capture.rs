//! Headless render-to-PNG — the self-validation capture path.
//!
//! Renders one frame of an iced view without a window, with the renderer the
//! window uses, and writes it to a PNG. That needs a graphics adapter. On a
//! machine with only OpenGL, set `WGPU_BACKEND=gl`. Lives in `examples/shared/`
//! (a subdirectory, so cargo does not treat it as a standalone example) and is
//! pulled into examples via `#[path = "shared/capture.rs"] mod capture;`, so any
//! example can screenshot its widget for review.

use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

use iced::advanced::{mouse, renderer, shell};
use iced::{Element, Font, Pixels, Point, Size, Theme};
use iced_runtime::user_interface::{Cache, UserInterface};

/// Render `view` at `width`×`height` logical pixels under `theme` and write the
/// result to `path` as an RGBA PNG. Returns the PNG's pixel dimensions.
///
/// `events` are dispatched to the widget tree before drawing (after an implicit
/// `RedrawRequested`), with the cursor at the viewport center — enough to
/// exercise wheel scrolling and other input-driven widget state in a single
/// headless frame. (Cross-frame flows like autoscroll need a real app loop; the
/// arithmetic for those is unit-tested instead.)
#[allow(dead_code)] // static-scene helper; used by the example capture scenes
pub fn render_to_png<Message>(
    view: Element<'_, Message, Theme, iced::Renderer>,
    width: u32,
    height: u32,
    theme: &Theme,
    events: &[iced::Event],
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

    // Build → update (RedrawRequested + caller events) → draw.
    let mut ui: UserInterface<'_, Message, Theme, iced::Renderer> =
        UserInterface::build(view, logical, Cache::new(), &mut renderer);
    let mut all = vec![iced::Event::Window(iced::window::Event::RedrawRequested(
        iced::time::Instant::now(),
    ))];
    all.extend_from_slice(events);
    let mut published = shell::Bus::new();
    ui.update(
        &iced::window::Headless,
        &shell::Waker::noop(),
        &all,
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

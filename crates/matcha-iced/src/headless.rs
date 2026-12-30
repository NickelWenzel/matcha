//! A renderer for tests that needs no window and no GPU.

use iced::advanced::renderer::{Headless, Settings};
use iced::futures::FutureExt as _;

/// Draws with tiny-skia, even in a build that also has wgpu.
pub fn renderer(settings: Settings) -> iced::Renderer {
    <iced::Renderer as Headless>::new(settings, Some("tiny-skia"))
        .now_or_never()
        .flatten()
        .expect("tiny-skia needs no device")
}

//! Deterministic, headless demo recorder for the README GIF.
//!
//! Renders the REAL `scratch` editor frame-by-frame without a window, with the
//! renderer the window uses, while a scripted timeline drives it with genuine
//! keyboard events and app messages: multi-cursor editing, find & replace,
//! folding, the language-server features, and the whitespace marks. The editor talks
//! to scratch's in-process demo language server, and every beat settles the
//! conversation before its frame. Each beat renders one frame,
//! held for its own delay; identical consecutive frames are coalesced. The
//! frames are encoded straight to an animated GIF with the pure-Rust `gif`
//! crate, so the recorder needs no external tools. Same script, same GIF, every
//! run on the same machine.
//!
//! It needs a graphics adapter. On a machine with only OpenGL, set
//! `WGPU_BACKEND=gl`.
//!
//! Run:
//! ```text
//! cargo run -p matcha-iced --features lsp,tree-sitter,minimap --example record_showcase --release -- docs/showcase.gif
//! ```
//!
//! `--light` after the path records it in the light theme.

#[path = "scratch.rs"]
#[allow(dead_code)]
mod scratch;

use std::fs::File;
use std::task::{Context, Poll, Waker};

use iced::advanced::widget::Operation;
use iced::advanced::{mouse, renderer, shell};
use iced::keyboard::key::{Key, Named, NativeCode, Physical};
use iced::keyboard::{Event as KeyboardEvent, Location, Modifiers};
use iced::time::Instant;
use iced::{Event, Font, Pixels, Point, Size, Theme};
use iced_runtime::user_interface::{Cache, UserInterface};
use iced_runtime::{task, Action};

use scratch::{App, Message};
use matcha_iced::{Action as EditorAction, Event as CeEvent};

const W: u32 = 900;
const H: u32 = 560;

/// One thing the script does before a frame is rendered.
enum Step {
    /// A real widget event (a key press), dispatched through the UI.
    Ev(Event),
    /// An app message, fed straight into `App::update` (the chrome the widget
    /// does not own — find bar open/close, query, navigation).
    Msg(Message),
}

/// A KeyPressed carrying `text` (what the editor types) and modifiers.
fn key_event(key: Key, text: Option<&str>, modifiers: Modifiers) -> Event {
    Event::Keyboard(KeyboardEvent::KeyPressed {
        key: key.clone(),
        modified_key: key,
        physical_key: Physical::Unidentified(NativeCode::Unidentified),
        location: Location::Standard,
        modifiers,
        text: text.map(Into::into),
        repeat: false,
    })
}

/// Type one character at the caret.
fn typed(c: &str) -> Step {
    Step::Ev(key_event(Key::Character(c.into()), Some(c), Modifiers::empty()))
}

/// Press a named key (optionally with modifiers).
fn press(named: Named, modifiers: Modifiers) -> Step {
    Step::Ev(key_event(Key::Named(named), None, modifiers))
}

/// A `Ctrl+<char>` chord (fold, unfold, …).
fn chord(c: &str, modifiers: Modifiers) -> Step {
    Step::Ev(key_event(Key::Character(c.into()), None, modifiers | Modifiers::CTRL))
}

/// `n` copies of a step, applied in one beat.
fn repeat(step: impl FnMut() -> Step, n: usize) -> Vec<Step> {
    std::iter::repeat_with(step).take(n).collect()
}

/// The demo timeline: `(steps, hold)` — apply the steps, render one frame, hold
/// it for `hold` centiseconds. The single source of truth for what the GIF shows.
fn script() -> Vec<(Vec<Step>, u16)> {
    let mut t: Vec<(Vec<Step>, u16)> = Vec::new();
    let mut beat = |steps: Vec<Step>, hold: u16| t.push((steps, hold));

    // Open on the sample.
    beat(vec![], 110);

    // Drop the caret to the `values` field and into the word itself.
    for _ in 0..7 {
        beat(vec![press(Named::ArrowDown, Modifiers::empty())], 9);
    }
    for _ in 0..6 {
        beat(vec![press(Named::ArrowRight, Modifiers::empty())], 8);
    }
    beat(vec![], 45);

    // Multi-cursor: select `values`, then Ctrl+D each next occurrence — a caret
    // and selection appear on every one.
    for _ in 0..7 {
        beat(vec![chord("d", Modifiers::empty())], 27);
    }
    beat(vec![], 85);
    // Type once, edit everywhere: rename every selected occurrence at the same time.
    for c in ["b", "u", "f", "f", "e", "r"] {
        beat(vec![typed(c)], 14);
    }
    beat(vec![], 100);
    // Collapse back to a single caret.
    beat(vec![press(Named::Escape, Modifiers::empty())], 45);

    // Find & replace: open the replace bar (Ctrl+H), search a word, step a
    // match, then replace every occurrence at once.
    beat(vec![press(Named::Home, Modifiers::CTRL)], 20);
    beat(vec![Step::Msg(Message::Editor(CeEvent::OpenReplace))], 34);
    for q in ["r", "re", "rea", "read", "readi", "readin", "reading"] {
        beat(vec![Step::Msg(Message::Editor(CeEvent::FindQuery(q.into())))], 11);
    }
    beat(vec![], 55);
    // Walk the matches — the active one brightens, the count updates.
    beat(vec![Step::Msg(Message::Editor(CeEvent::FindNext))], 46);
    beat(vec![Step::Msg(Message::Editor(CeEvent::FindNext))], 46);
    beat(vec![], 30);
    // Type the replacement into the second row.
    for r in ["s", "sa", "sam", "samp", "sampl", "sample"] {
        beat(vec![Step::Msg(Message::Editor(CeEvent::ReplaceText(r.into())))], 12);
    }
    beat(vec![], 55);
    // Replace all — every `reading` becomes `sample` in one step.
    beat(vec![Step::Msg(Message::Editor(CeEvent::ReplaceAll))], 85);
    // Close to a clean view of the replaced text — the payoff — then hold.
    beat(vec![Step::Msg(Message::Editor(CeEvent::CloseFind))], 18);
    beat(vec![], 120);
    // Undo the replace so the rest of the tour runs on the original text (Undo
    // goes to the editor now the bar has handed focus back).
    beat(vec![chord("z", Modifiers::empty())], 55);
    beat(vec![], 35);

    // Fold a block from inside it, then unfold it.
    beat(vec![press(Named::Home, Modifiers::CTRL)], 25);
    for _ in 0..12 {
        beat(vec![press(Named::ArrowDown, Modifiers::empty())], 7);
    }
    beat(vec![], 35);
    beat(vec![chord("[", Modifiers::empty())], 95);
    beat(vec![chord("]", Modifiers::empty())], 80);
    beat(vec![], 55);

    // Language server: everything below comes from scratch's demo server over
    // the LSP client, the same requests a real server answers.
    let sample = scratch::long_sample();
    // `main` comes into view with its inlay hints: the binding's type and the
    // call's parameter name.
    beat(vec![press(Named::End, Modifiers::CTRL)], 140);
    // Hover `average`: its declaration and doc comment. The widget asks after the
    // pointer rests on a word; the frozen clock never gets there, so the script
    // sends the request the widget would.
    let average = sample.find("window.average()").expect("the sample calls average") as u32 + 9;
    beat(vec![Step::Msg(Message::Editor(CeEvent::Editor(EditorAction::HoverQuery(average))))], 170);
    beat(vec![Step::Msg(Message::Editor(CeEvent::Editor(EditorAction::HoverDismiss)))], 20);

    // Completion from the document's own items, then signature help: on a new
    // line in the loop, `window.pus` offers `push`, and accepting it inserts the
    // call with its parameter selected and shows the signature.
    beat(repeat(|| press(Named::ArrowUp, Modifiers::empty()), 4), 20);
    beat(vec![press(Named::End, Modifiers::empty()), press(Named::Enter, Modifiers::empty())], 25);
    for c in ["w", "i", "n", "d", "o", "w", "."] {
        beat(vec![typed(c)], 9);
    }
    beat(vec![], 90);
    for c in ["p", "u", "s"] {
        beat(vec![typed(c)], 30);
    }
    beat(vec![press(Named::Enter, Modifiers::empty())], 190);
    beat(vec![press(Named::Escape, Modifiers::empty())], 25);

    // Diagnostics: the server flags a FIXME as an error.
    beat(vec![press(Named::End, Modifiers::empty()), press(Named::Enter, Modifiers::empty())], 20);
    for chunk in ["//", " FIX", "ME", ": smooth", " spikes"] {
        beat(chunk.split("").filter(|c| !c.is_empty()).map(typed).collect(), 14);
    }
    beat(vec![], 150);
    // Delete both demo lines again (Ctrl+Shift+K): the FIXME line, then the
    // `push` line above it.
    beat(vec![chord("k", Modifiers::SHIFT)], 25);
    beat(vec![press(Named::ArrowUp, Modifiers::empty()), chord("k", Modifiers::SHIFT)], 40);

    // Goto definition: F12 on `Samples` in `main` selects its struct.
    beat(vec![press(Named::End, Modifiers::CTRL)], 20);
    let mut to_samples = repeat(|| press(Named::ArrowUp, Modifiers::empty()), 6);
    to_samples.extend(repeat(|| press(Named::ArrowRight, Modifiers::empty()), 23));
    beat(to_samples, 60);
    beat(vec![press(Named::F12, Modifiers::empty())], 150);

    // Rename: F2 on `window` renames it everywhere through the server.
    beat(vec![press(Named::End, Modifiers::CTRL)], 20);
    let mut to_window = repeat(|| press(Named::ArrowUp, Modifiers::empty()), 6);
    to_window.extend(repeat(|| press(Named::ArrowRight, Modifiers::empty()), 14));
    beat(to_window, 50);
    beat(vec![press(Named::F2, Modifiers::empty())], 60);
    for r in ["r", "re", "rec", "rece", "recen", "recent"] {
        beat(vec![Step::Msg(Message::Editor(CeEvent::RenameText(r.into())))], 12);
    }
    beat(vec![], 50);
    beat(vec![Step::Msg(Message::Editor(CeEvent::SubmitRename))], 160);
    beat(vec![chord("z", Modifiers::empty())], 30);

    // Whitespace marks: a dot per space, an arrow per tab.
    beat(vec![press(Named::Home, Modifiers::CTRL)], 25);
    beat(vec![Step::Msg(Message::ToggleWhitespace)], 170);
    beat(vec![Step::Msg(Message::ToggleWhitespace)], 150);

    t
}

/// Drain a `Task` synchronously: ready message outputs go back into the inbox,
/// widget operations (focus, scroll) queue for the next UI build.
fn drain(task: iced::Task<Message>, inbox: &mut Vec<Message>, ops: &mut Vec<Box<dyn Operation>>) {
    let Some(mut stream) = task::into_stream(task) else {
        return;
    };
    let waker = Waker::noop();
    let mut cx = Context::from_waker(waker);
    loop {
        match stream.as_mut().poll_next(&mut cx) {
            Poll::Ready(Some(Action::Output(msg))) => inbox.push(msg),
            Poll::Ready(Some(Action::Widget(op))) => ops.push(op),
            Poll::Ready(Some(_)) => {}
            Poll::Ready(None) | Poll::Pending => break,
        }
    }
}

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "showcase.gif".into());

    // Load every font the widget needs (fold chevrons + find-bar icons) into the
    // headless font system, or they render as tofu.
    let mut fs = iced::advanced::graphics::text::font_system()
        .write()
        .expect("font system lock");
    for font in matcha_iced::required_fonts() {
        fs.load_font(std::borrow::Cow::Borrowed(font));
    }
    drop(fs);

    let settings = renderer::Settings {
        font: Font::default(),
        text_size: Pixels(14.0),
        ..renderer::Settings::default()
    };
    let mut renderer =
        iced::futures::executor::block_on(<iced::Renderer as renderer::Headless>::new(settings, None))
            .expect("a graphics adapter to render on");
    let logical = Size::new(W as f32, H as f32);
    let cursor = mouse::Cursor::Available(Point::new(W as f32 / 2.0, H as f32 / 2.0));

    // One fixed instant stamps every message and frame: no runtime drives this
    // loop, and a frozen clock keeps time-based state (caret blink) identical on
    // every run.
    let now = Instant::now();
    let (mut app, mut lsp_events) = App::demo(&scratch::long_sample(), now);
    // The recording is too narrow for the map.
    let _ = app.update(Message::ToggleMinimap, now);
    if std::env::args().any(|arg| arg == "--light") {
        let _ = app.update(Message::ToggleTheme, now);
    }
    let theme: Theme = app.theme();
    let mut cache = Cache::new();
    let mut inbox: Vec<Message> = Vec::new();
    let mut ops: Vec<Box<dyn Operation>> = Vec::new();

    // Encode frames as we go: (rgba, delay). Coalesce identical frames.
    let file = File::create(&out).expect("create GIF file");
    let mut encoder =
        gif::Encoder::new(std::io::BufWriter::new(file), W as u16, H as u16, &[]).expect("gif encoder");
    encoder.set_repeat(gif::Repeat::Infinite).expect("gif repeat");
    let mut pending: Option<(Vec<u8>, u16)> = None;
    let mut frames = 0u32;

    // Prime highlighting before the first recorded frame. The editor reports its
    // viewport (`ViewportChanged`) during `update`, and the app tokenizes the
    // visible rows only when it processes that message — which, in the frame
    // loop below, happens AFTER the draw. So the very first frame would paint in
    // the fallback (unhighlighted) style. Run one throwaway update+settle here,
    // discarding the draw, so the doc's highlight cache is warm when frame 1 is
    // drawn.
    {
        let events = [Event::Window(iced::window::Event::RedrawRequested(now))];
        let mut ui: UserInterface<'_, Message, Theme, iced::Renderer> =
            UserInterface::build(app.editor_view(), logical, cache, &mut renderer);
        let mut published = shell::Bus::new();
        let _ = ui.update(
            &iced::window::Headless,
            &shell::Waker::noop(),
            &events,
            cursor,
            &mut renderer,
            &mut published,
        );
        cache = ui.into_cache();
        inbox.extend(published);
        while !inbox.is_empty() {
            for m in std::mem::take(&mut inbox) {
                drain(app.update(m, now), &mut inbox, &mut ops);
            }
        }
        app.settle(&mut lsp_events, now);
    }

    for (steps, hold) in script() {
        let mut events: Vec<Event> = vec![Event::Window(iced::window::Event::RedrawRequested(now))];
        for step in steps {
            match step {
                Step::Ev(e) => events.push(e),
                Step::Msg(m) => inbox.push(m),
            }
        }

        // Settle any queued messages first (find open focuses via a Task, etc.).
        while !inbox.is_empty() {
            for m in std::mem::take(&mut inbox) {
                drain(app.update(m, now), &mut inbox, &mut ops);
            }
        }
        app.settle(&mut lsp_events, now);

        // Build → apply queued widget ops → dispatch events → draw.
        let mut ui: UserInterface<'_, Message, Theme, iced::Renderer> =
            UserInterface::build(app.editor_view(), logical, cache, &mut renderer);
        for mut op in ops.drain(..) {
            ui.operate(&renderer, op.as_mut());
        }
        let mut published = shell::Bus::new();
        let _ = ui.update(
            &iced::window::Headless,
            &shell::Waker::noop(),
            &events,
            cursor,
            &mut renderer,
            &mut published,
        );
        ui.draw(&mut renderer, &theme, &renderer::Style::default(), cursor);
        cache = ui.into_cache();

        // Feed back what the widget published (editor Actions), and settle.
        inbox.extend(published);
        while !inbox.is_empty() {
            for m in std::mem::take(&mut inbox) {
                drain(app.update(m, now), &mut inbox, &mut ops);
            }
        }
        app.settle(&mut lsp_events, now);

        // Rasterize offscreen.
        let rgba = renderer::Headless::screenshot(
            &mut renderer,
            Size::new(W, H),
            1.0,
            theme.palette().background.base.color,
        );

        // Coalesce a frame identical to the previous one into extra delay.
        match &mut pending {
            Some((prev, d)) if *prev == rgba => *d = d.saturating_add(hold),
            _ => {
                if let Some((prev, d)) = pending.take() {
                    write_frame(&mut encoder, prev, d);
                    frames += 1;
                }
                pending = Some((rgba, hold));
            }
        }
    }
    if let Some((prev, d)) = pending.take() {
        write_frame(&mut encoder, prev, d);
        frames += 1;
    }
    drop(encoder);
    eprintln!("wrote {out} ({frames} frames, {W}x{H})");
}

fn write_frame<W: std::io::Write>(encoder: &mut gif::Encoder<W>, mut rgba: Vec<u8>, delay: u16) {
    let mut frame = gif::Frame::from_rgba_speed(W as u16, H as u16, &mut rgba, 10);
    frame.delay = delay;
    encoder.write_frame(&frame).expect("write gif frame");
}

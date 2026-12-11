//! GlassToast: news that arrives in the window. A toast comes up from 80% past its size and
//! settles; toasts pile up behind the newest, a press on the pile opens it into a list, and each
//! leaves by itself, from its close button, from its action or swiped off to either side. As one
//! arrives the page leans in towards where it will stand, and ripples as it lets go
//! (`GlassToaster::gather(false)` leaves the page still).
//!
//! Put one [`GlassToaster`] near the root of the window, then from anywhere:
//!
//! ```ignore
//! vetro::toast(cx, Toast::new("Modifiche salvate").description("Venerdì alle 10").success());
//! ```

use std::rc::Rc;
use web_time::{Duration, Instant};

use gpui::{
    App, BoxShadow, DispatchPhase, Global, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, RenderOnce,
    SharedString, Window, anchored, canvas, deferred, div, point, prelude::*, px,
};
use vetro_core::{Motion, Rgb, ToastMotion, dark_tone, popup::toast as numbers, surface_style};

use crate::gather::{Gather, gather_layer};
use crate::knob::{FrameClock, hsla};
use crate::layer::{GlassPage, paint_glass};

type Handler = Rc<dyn Fn(&mut Window, &mut App)>;

/// What a toast says it is: its icon's colour.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ToastKind {
    #[default]
    Plain,
    Success,
    Warning,
    Error,
    Info,
}

impl ToastKind {
    fn mark(self) -> Option<(Rgb, &'static str)> {
        match self {
            ToastKind::Plain => None,
            ToastKind::Success => Some((Rgb::hex(0x34c759), "✓")),
            ToastKind::Warning => Some((Rgb::hex(0xff9500), "!")),
            ToastKind::Error => Some((Rgb::hex(0xff3b30), "×")),
            ToastKind::Info => Some((Rgb::hex(0x0088ff), "i")),
        }
    }
}

/// One toast.
#[derive(Clone)]
pub struct Toast {
    title: SharedString,
    description: Option<SharedString>,
    kind: ToastKind,
    action: Option<(SharedString, Handler)>,
    duration: Duration,
}

impl Toast {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            description: None,
            kind: ToastKind::Plain,
            action: None,
            duration: Duration::from_secs_f32(numbers::DURATION),
        }
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn kind(mut self, kind: ToastKind) -> Self {
        self.kind = kind;
        self
    }

    pub fn success(self) -> Self {
        self.kind(ToastKind::Success)
    }

    pub fn error(self) -> Self {
        self.kind(ToastKind::Error)
    }

    /// A button on the toast (Undo); pressing it closes the toast.
    pub fn action(mut self, label: impl Into<SharedString>, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.action = Some((label.into(), Rc::new(handler)));
        self
    }

    /// How long it stays by itself (4 s). `Duration::MAX` keeps it until it is closed.
    pub fn duration(mut self, duration: Duration) -> Self {
        self.duration = duration;
        self
    }

    fn height(&self) -> f32 {
        if self.description.is_some() { 68. } else { 52. }
    }
}

struct Item {
    id: u64,
    toast: Toast,
    since: Instant,
    motion: ToastMotion,
    drag: Option<Drag>,
    /// It comes up once the page has leant in half way for it.
    shows_at: Instant,
}

/// A press on a toast, which becomes a swipe once it moves sideways.
#[derive(Clone, Copy)]
struct Drag {
    start: f32,
    last: f32,
    at: Instant,
    v: f32,
    swiping: bool,
}

/// The toasts of the app, newest last.
#[derive(Default)]
pub struct Toasts {
    items: Vec<Item>,
    next: u64,
    expanded: bool,
    /// A swipe just ended: the click it makes does not open the pile.
    swiped: bool,
    clock: FrameClock,
    /// The page leaning in for the newest toast.
    gather: Option<Gather>,
    gathered: Option<u64>,
    /// The toaster leaves the page still.
    still: bool,
    pub reduced: bool,
}

impl Global for Toasts {}

impl Toasts {
    /// How many are in the window, leaving ones included.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// The pile is open into a list.
    pub fn expanded(&self) -> bool {
        self.expanded
    }
}

/// Shows a toast in the window's [`GlassToaster`].
pub fn toast(cx: &mut App, toast: Toast) {
    let toasts = cx.default_global::<Toasts>();
    let id = toasts.next;
    toasts.next += 1;
    let now = Instant::now();
    let leans = !toasts.still && !toasts.reduced;
    let wait = if leans { vetro_core::gather::TOAST_LEAD + vetro_core::gather::TOAST_WAIT * vetro_core::gather::IN } else { 0. };
    toasts.items.push(Item {
        id,
        toast,
        since: now,
        motion: ToastMotion::arrive(),
        drag: None,
        shows_at: now + Duration::from_secs_f32(wait),
    });
    cx.refresh_windows();
}

fn press(id: u64, x: f32, cx: &mut App) {
    let toasts = cx.default_global::<Toasts>();
    toasts.swiped = false;
    if let Some(item) = toasts.items.iter_mut().find(|i| i.id == id && !i.motion.leaving) {
        item.drag = Some(Drag { start: x - item.motion.swipe.x, last: x, at: Instant::now(), v: 0., swiping: false });
    }
}

fn pull(x: f32, cx: &mut App) {
    let toasts = cx.default_global::<Toasts>();
    let Some(item) = toasts.items.iter_mut().find(|i| i.drag.is_some()) else { return };
    let Some(drag) = item.drag.as_mut() else { return };
    let dt = drag.at.elapsed().as_secs_f32();
    if dt > 0.001 {
        // Smoothed, so one late event does not read as a flick.
        drag.v = 0.6 * (x - drag.last) / dt + 0.4 * drag.v;
    }
    drag.last = x;
    drag.at = Instant::now();
    let dx = x - drag.start;
    drag.swiping |= dx.abs() >= numbers::SWIPE_SLOP;
    if drag.swiping {
        item.motion.pull(dx, drag.v);
        toasts.swiped = true;
    }
    cx.refresh_windows();
}

fn let_go(cx: &mut App) {
    let toasts = cx.default_global::<Toasts>();
    for item in toasts.items.iter_mut() {
        if let Some(drag) = item.drag.take()
            && drag.swiping
        {
            // A pointer that stopped before letting go has no flick left.
            if drag.at.elapsed().as_secs_f32() > 0.1 {
                item.motion.swipe.v = 0.;
            }
            item.motion.release();
        }
    }
    cx.refresh_windows();
}

fn dismiss(id: u64, cx: &mut App) {
    if let Some(item) = cx.default_global::<Toasts>().items.iter_mut().find(|i| i.id == id) {
        item.motion.leaving = true;
    }
    cx.refresh_windows();
}

/// Where the toasts appear: the top right corner of the window, `offset` px in.
#[derive(IntoElement)]
pub struct GlassToaster {
    offset: f32,
    gather: bool,
}

impl GlassToaster {
    pub fn new() -> Self {
        Self { offset: 16., gather: true }
    }

    /// Whether the page leans in towards a toast as it arrives (on by default).
    pub fn gather(mut self, gather: bool) -> Self {
        self.gather = gather;
        self
    }

    pub fn offset(mut self, offset: f32) -> Self {
        self.offset = offset;
        self
    }
}

impl Default for GlassToaster {
    fn default() -> Self {
        Self::new()
    }
}

/// Where toast `i` of the pile (0 the newest) lies: its top and its scale.
fn placed(place: f32, expanded: bool, heights: &[f32], front: f32) -> (f32, f32) {
    if expanded {
        let i = place.max(0.) as usize;
        let above: f32 = heights.iter().take(i).map(|h| h + numbers::GAP).sum();
        let frac = place - i as f32;
        let next = heights.get(i).map_or(0., |h| h + numbers::GAP);
        (above + frac * next, 1.)
    } else {
        // Behind the newest: lower by a little and smaller, peeking out under it.
        let scale = 1. - numbers::BEHIND_SCALE * place.max(0.);
        (front * (1. - scale) + numbers::BEHIND_OFFSET * place.max(0.), scale)
    }
}

impl RenderOnce for GlassToaster {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let page = GlassPage::get(cx);
        let style = surface_style(numbers::CORNER);
        let dark = dark_tone(&style, page);
        let text = if dark { Rgb::WHITE } else { Rgb::hex(0x171717) };

        // Expired toasts leave; gone ones are dropped.
        let now = Instant::now();
        let viewport = window.viewport_size();
        let toasts = cx.default_global::<Toasts>();
        toasts.still = !self.gather;
        for item in toasts.items.iter_mut() {
            if !toasts.expanded && item.drag.is_none() && now.duration_since(item.since) >= item.toast.duration {
                item.motion.leaving = true;
            }
        }
        toasts.items.retain(|i| !i.motion.gone());
        if toasts.items.is_empty() {
            toasts.clock.stop();
            toasts.expanded = false;
            return div().into_any_element();
        }
        let dt = toasts.clock.tick();
        let expanded = toasts.expanded;
        let reduced = toasts.reduced;
        // The page leans in for the newest toast a moment after it is shown; the toast comes up
        // once it has leant in half way.
        let waiting = toasts.items.iter().any(|i| i.shows_at > now);
        if self.gather
            && !reduced
            && let Some(newest) = toasts.items.iter().rev().find(|i| !i.motion.leaving)
        {
            let lean_at = newest.since + Duration::from_secs_f32(vetro_core::gather::TOAST_LEAD);
            let fresh = toasts.gathered != Some(newest.id) && now.saturating_duration_since(lean_at).as_secs_f32() < 1.;
            if now >= lean_at && fresh {
                toasts.gathered = Some(newest.id);
                let x = f32::from(viewport.width) - self.offset - numbers::WIDTH / 2.;
                let y = self.offset + newest.toast.height() / 2.;
                toasts.gather = Some(Gather::new(x, y).haze(vetro_core::gather::TOAST_HAZE));
            }
        }
        if toasts.gather.is_some_and(|g| !g.running()) {
            toasts.gather = None;
        }
        let gathering = toasts.gather;
        // Newest first; leaving ones keep their place, and those still to come up are not there yet.
        let mut order: Vec<usize> = (0..toasts.items.len()).rev().collect();
        order.retain(|&i| !toasts.items[i].motion.leaving && toasts.items[i].shows_at <= now);
        let mut moving = false;
        for (rank, &i) in order.iter().enumerate() {
            moving |= toasts.items[i].motion.step(rank as f32, dt, reduced);
        }
        for item in toasts.items.iter_mut().filter(|i| i.motion.leaving) {
            let place = item.motion.place.x;
            moving |= item.motion.step(place, dt, reduced);
        }
        let heights: Vec<f32> = order.iter().map(|&i| toasts.items[i].toast.height()).collect();
        let front = heights.first().copied().unwrap_or(52.);
        let total = if expanded { heights.iter().map(|h| h + numbers::GAP).sum::<f32>() } else { front + 2. * numbers::BEHIND_OFFSET };
        let mut cards = vec![];
        // Back to front, so the newest is painted last, over the pile.
        let mut drawn: Vec<usize> = (0..toasts.items.len()).filter(|&i| toasts.items[i].shows_at <= now).collect();
        drawn.sort_by(|&a, &b| toasts.items[b].motion.place.x.total_cmp(&toasts.items[a].motion.place.x));
        for i in drawn {
            let item = &toasts.items[i];
            let m = item.motion;
            if !expanded && m.place.x > numbers::MAX_VISIBLE as f32 - 0.01 && !m.leaving {
                continue;
            }
            let (top, scale) = placed(m.place.x, expanded, &heights, front);
            let height = item.toast.height();
            // Behind the newest only the glass shows: its words would read through the frost.
            let shown = (m.alpha * if expanded { 1. } else { 1. - m.place.x.clamp(0., 1.) }).clamp(0., 1.);
            let glass_scale = scale * m.scale.x;
            let id = item.id;
            let glass = canvas(
                |_, _, _| (),
                move |bounds, _, window, cx| {
                    let body = gpui::Bounds::centered_at(bounds.center(), bounds.size.map(|v| v * glass_scale));
                    paint_glass(body, &surface_style(numbers::CORNER * glass_scale), GlassPage::get(cx), &Motion::default(), window);
                },
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full();
            let mut row = div().relative().flex().items_center().gap(px(12.)).h_full().pl(px(16.)).pr(px(12.)).opacity(shown);
            if let Some((color, glyph)) = item.toast.kind.mark() {
                row = row.child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size(px(20.))
                        .rounded(px(10.))
                        .bg(hsla(color, 1.))
                        .text_color(gpui::white())
                        .text_size(px(12.))
                        .font_weight(gpui::FontWeight::BOLD)
                        .child(glyph),
                );
            }
            let mut words =
                div().flex().flex_col().flex_1().min_w_0().child(
                    div().text_size(px(14.)).font_weight(gpui::FontWeight::SEMIBOLD).text_ellipsis().child(item.toast.title.clone()),
                );
            if let Some(description) = &item.toast.description {
                words = words.child(div().text_size(px(13.)).opacity(0.65).text_ellipsis().child(description.clone()));
            }
            row = row.child(words);
            if let Some((label, handler)) = &item.toast.action {
                let handler = handler.clone();
                row = row.child(
                    div()
                        .id(SharedString::from(format!("toast-action-{id}")))
                        .flex()
                        .flex_none()
                        .items_center()
                        .h(px(32.))
                        .px(px(14.))
                        .rounded(px(16.))
                        .bg(hsla(text, 0.1))
                        .text_size(px(13.))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .cursor_pointer()
                        .child(label.clone())
                        .on_click(move |_, window, cx| {
                            handler(window, cx);
                            dismiss(id, cx);
                            cx.stop_propagation();
                        }),
                );
            }
            row = row.child(
                div()
                    .id(SharedString::from(format!("toast-close-{id}")))
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(22.))
                    .rounded(px(11.))
                    .text_size(px(13.))
                    .opacity(0.5)
                    .cursor_pointer()
                    .hover(|s| s.opacity(0.9))
                    .child("×")
                    .on_click(move |_, _, cx| {
                        dismiss(id, cx);
                        cx.stop_propagation();
                    }),
            );
            cards.push(
                div()
                    .id(SharedString::from(format!("toast-{id}")))
                    .absolute()
                    .left(px(m.swipe.x))
                    .top(px(top))
                    .w(px(numbers::WIDTH))
                    .h(px(height))
                    .rounded(px(numbers::CORNER))
                    .text_color(hsla(text, 1.))
                    .shadow(vec![BoxShadow {
                        color: gpui::hsla(0., 0., 0., 0.1 * m.alpha),
                        offset: point(px(0.), px(10.)),
                        blur_radius: px(15.),
                        spread_radius: px(0.),
                        inset: false,
                    }])
                    .on_mouse_down(MouseButton::Left, move |event: &MouseDownEvent, _, cx| {
                        press(id, f32::from(event.position.x), cx);
                    })
                    .child(glass)
                    .child(row),
            );
        }
        if moving || waiting || toasts.items.iter().any(|i| i.toast.duration != Duration::MAX) {
            window.request_animation_frame();
        }

        // While a toast is held, the pointer is followed wherever it goes in the window.
        let held = toasts.items.iter().any(|i| i.drag.is_some());
        let follow = canvas(
            |_, _, _| (),
            move |_, _, window, _| {
                if !held {
                    return;
                }
                window.on_mouse_event(|event: &MouseMoveEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture {
                        pull(f32::from(event.position.x), cx);
                    }
                });
                window.on_mouse_event(|event: &MouseUpEvent, phase, _, cx| {
                    if phase == DispatchPhase::Bubble && event.button == MouseButton::Left {
                        let_go(cx);
                    }
                });
            },
        )
        .absolute()
        .size_0();

        let stack =
            div().id("vetro-toasts").relative().w(px(numbers::WIDTH)).h(px(total)).occlude().children(cards).child(follow).on_click(
                |_, _, cx| {
                    let toasts = cx.default_global::<Toasts>();
                    if std::mem::take(&mut toasts.swiped) {
                        return;
                    }
                    toasts.expanded = !toasts.expanded;
                    cx.refresh_windows();
                },
            );
        let at = point(viewport.width - px(numbers::WIDTH + self.offset), px(self.offset));
        let toasts_layer = deferred(anchored().position(at).child(stack)).with_priority(3);
        // The page leaning in, over everything but the toasts.
        let lean = gathering.map(|g| {
            deferred(
                anchored().position(point(px(0.), px(0.))).child(div().w(viewport.width).h(viewport.height).child(gather_layer(g, window))),
            )
            .with_priority(2)
        });
        div().children(lean).child(toasts_layer).into_any_element()
    }
}

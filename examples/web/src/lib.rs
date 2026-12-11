#![cfg(target_family = "wasm")]

use std::{borrow::Cow, cell::RefCell, time::Duration};

use gpui::{
    App, ApplicationHandle, Context, Div, FocusHandle, FontWeight, Global, KeyBinding, KeyDownEvent, Window, WindowOptions, actions, div,
    prelude::*, px, rgb,
};
use gpui_platform::WebBackendPreference;
use vetro::{ButtonSize, GlassButton, GlassCard, GlassPage, Rgb};
use wasm_bindgen::prelude::*;
use web_time::Instant;

mod actions;
mod controls;
mod fields;
mod overlays;
mod surfaces;

actions!(web_demo, [FocusNext]);

thread_local! {
    static PREVIEW_APP: RefCell<Option<ApplicationHandle>> = const { RefCell::new(None) };
}

struct Theme {
    dark: bool,
    stage: u32,
    stripe: u32,
    blue_orb: u32,
    amber_orb: u32,
    text: u32,
    feedback: u32,
    panel: u32,
    focus: u32,
}

impl Global for Theme {}

impl Theme {
    fn for_mode(dark: bool) -> Self {
        if dark {
            Self {
                dark,
                stage: 0x171b2e,
                stripe: 0x343b59,
                blue_orb: 0x3c53b2,
                amber_orb: 0x9d5738,
                text: 0xe9edff,
                feedback: 0x282e47,
                panel: 0x22283df2,
                focus: 0xb5c4ff,
            }
        } else {
            Self {
                dark,
                stage: 0xe7eaf4,
                stripe: 0xb2bedc,
                blue_orb: 0x5278ef,
                amber_orb: 0xf29971,
                text: 0x26314f,
                feedback: 0xe7eaf4,
                panel: 0xf8faffef,
                focus: 0x233d9b,
            }
        }
    }

    fn apply(cx: &mut App, dark: bool) {
        if cx.try_global::<Self>().is_some_and(|theme| theme.dark == dark) {
            return;
        }

        let theme = Self::for_mode(dark);
        cx.set_global(GlassPage(Rgb::hex(theme.stage)));
        cx.set_global(theme);
        cx.refresh_windows();
    }
}

fn feedback_pill(cx: &App) -> Div {
    let theme = cx.global::<Theme>();
    div().rounded_full().px(px(14.)).py(px(6.)).bg(rgb(theme.feedback)).text_size(px(14.)).text_color(rgb(theme.text))
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = window, js_name = vetroPreviewStatus)]
    fn preview_status(ready: bool, message: &str);
}

#[derive(PartialEq, Eq)]
enum Preview {
    Gallery,
    Card,
    Button,
    Component { story: String, group: DemoGroup },
}

#[derive(PartialEq, Eq)]
enum DemoGroup {
    Actions,
    Controls,
    Fields,
    Overlays,
    Surfaces,
}

impl Preview {
    fn from_story(story: &str) -> Self {
        let group = match story {
            "card" => return Self::Card,
            "button" => return Self::Button,
            "action-button" | "badge" | "button-group" | "slide-to-confirm" => DemoGroup::Actions,
            "switch" | "checkbox" | "slider" | "tabs" => DemoGroup::Controls,
            "input" | "search" | "date-reel" => DemoGroup::Fields,
            "menu" | "select" | "popover" | "dialog" | "toast" => DemoGroup::Overlays,
            "accordion" | "pill-accordion" | "sweep" => DemoGroup::Surfaces,
            _ => return Self::Gallery,
        };
        Self::Component { story: story.into(), group }
    }
}

struct Demo {
    preview: Preview,
    embedded: bool,
    focus: FocusHandle,
    elapsed: Duration,
    playing_since: Option<Instant>,
    activations: u32,
    actions: actions::State,
    fields: fields::State,
    overlays: overlays::State,
    surfaces: surfaces::State,
}

impl Demo {
    fn activate(&mut self, cx: &mut Context<Self>) {
        if self.preview == Preview::Button {
            self.activations += 1;
            preview_status(true, &format!("Activations: {}", self.activations));
        } else if let Some(started) = self.playing_since.take() {
            self.elapsed += started.elapsed();
            preview_status(true, "Background paused.");
        } else {
            self.playing_since = Some(Instant::now());
            preview_status(true, "Background moving.");
        }
        cx.notify();
    }

    fn control(&self, label: &'static str, size: ButtonSize, cx: &Context<Self>) -> impl IntoElement {
        let focus_color = cx.global::<Theme>().focus;
        div()
            .id("preview-control")
            .track_focus(&self.focus)
            .tab_stop(true)
            .rounded_full()
            .focus_visible(move |style| style.border_1().border_color(rgb(focus_color)))
            .on_key_down(cx.listener(|demo, event: &KeyDownEvent, _, cx| {
                if !event.is_held && matches!(event.keystroke.key.as_str(), "enter" | "space") {
                    demo.activate(cx);
                    cx.stop_propagation();
                }
            }))
            .child(GlassButton::new("preview-button", label).size(size).pull(!cx.reduce_motion()).on_click(cx.listener(
                |demo, _, window, cx| {
                    window.focus(&demo.focus, cx);
                    demo.activate(cx);
                },
            )))
    }

    fn card(&self, cx: &Context<Self>) -> impl IntoElement {
        let (heading, description) = match self.preview {
            Preview::Card => ("GlassCard", "Watch the lines and colors bend at the edges."),
            _ => ("Vetro", "Real-time refraction of the background."),
        };
        GlassCard::new()
            .w_full()
            .max_w(px(340.))
            .tint(0.35)
            .p(px(28.))
            .flex()
            .flex_col()
            .items_start()
            .gap(px(14.))
            .child(div().text_size(px(34.)).font_weight(FontWeight::SEMIBOLD).child(heading))
            .child(description)
            .child(self.control(if self.playing_since.is_some() { "Pause" } else { "Resume" }, ButtonSize::Medium, cx))
    }

    fn button(&self, cx: &Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(18.))
            .child(self.control("Press the button", ButtonSize::ExtraLarge, cx))
            .child(feedback_pill(cx).child(format!("Activations: {}", self.activations)))
    }
}

impl Render for Demo {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let playing = self.playing_since.is_some();
        let elapsed = self.elapsed + self.playing_since.map_or(Duration::ZERO, |started| started.elapsed());
        if playing {
            window.request_animation_frame();
        }
        let phase = if self.preview == Preview::Button { 0.6 } else { elapsed.as_secs_f32() };
        let viewport = window.viewport_size();
        let center_x = f32::from(viewport.width) / 2.;
        let center_y = f32::from(viewport.height) / 2.;
        let component = match &self.preview {
            Preview::Button => self.button(cx).into_any_element(),
            Preview::Gallery | Preview::Card => self.card(cx).into_any_element(),
            Preview::Component { story, group } => match group {
                DemoGroup::Actions => actions::render(story, self, window, cx),
                DemoGroup::Controls => controls::render(story, self, window, cx),
                DemoGroup::Fields => fields::render(story, self, window, cx),
                DemoGroup::Overlays => overlays::render(story, self, window, cx),
                DemoGroup::Surfaces => surfaces::render(story, self, window, cx),
            },
        };
        let theme = cx.global::<Theme>();

        div()
            .id("vetro-web-demo")
            .when(!self.embedded, |root| root.on_action(|_: &FocusNext, window, cx| window.focus_next(cx)))
            .size_full()
            .relative()
            .overflow_hidden()
            .bg(rgb(theme.stage))
            .text_color(rgb(theme.text))
            .font_family("IBM Plex Sans")
            .children(
                (0..13).map(|row| {
                    div().absolute().left_0().right_0().top(px(center_y - 216. + row as f32 * 36.)).h(px(3.)).bg(rgb(theme.stripe))
                }),
            )
            .child(
                div()
                    .absolute()
                    .left(px(center_x - 164. + phase.sin() * 148.))
                    .top(px(center_y - 118.))
                    .size(px(240.))
                    .rounded_full()
                    .bg(rgb(theme.blue_orb)),
            )
            .child(
                div()
                    .absolute()
                    .left(px(center_x + 38. - phase.sin() * 148.))
                    .top(px(center_y - 52.))
                    .size(px(168.))
                    .rounded_full()
                    .bg(rgb(theme.amber_orb)),
            )
            .child(div().relative().size_full().flex().items_center().justify_center().px(px(20.)).child(component))
            .child(surfaces::sweep_overlay(theme.dark))
    }
}

#[wasm_bindgen]
pub fn set_dark_mode(dark: bool) {
    PREVIEW_APP.with(|current| {
        if let Some(app) = current.borrow().as_ref() {
            app.to_async().update(|cx| Theme::apply(cx, dark));
        }
    });
}

#[wasm_bindgen]
pub fn run(demo: &str, reduced_motion: bool, embedded: bool, dark: bool) {
    let preview = Preview::from_story(demo);
    let has_primary_control = !matches!(preview, Preview::Component { .. });
    let motion = !reduced_motion && matches!(preview, Preview::Gallery | Preview::Card);
    gpui_platform::web_init();
    let app = gpui_platform::application_with_web_backend(WebBackendPreference::WebGpu).run_embedded(move |cx: &mut App| {
        let regular = include_bytes!("../fonts/IBMPlexSans-Regular.ttf");
        let semibold = include_bytes!("../fonts/IBMPlexSans-SemiBold.ttf");
        cx.text_system()
            .add_fonts(vec![Cow::Borrowed(regular.as_slice()), Cow::Borrowed(semibold.as_slice())])
            .expect("bundled IBM Plex Sans fonts are valid");
        if cx.try_global::<Theme>().is_none() {
            Theme::apply(cx, dark);
        }
        cx.set_reduce_motion(reduced_motion);
        if has_primary_control && !embedded {
            cx.bind_keys([KeyBinding::new("tab", FocusNext, None)]);
        }
        let window = cx.open_window(WindowOptions::default(), move |window, cx| {
            cx.new(|cx| {
                let focus = cx.focus_handle();
                if has_primary_control {
                    window.focus(&focus, cx);
                }
                Demo {
                    preview,
                    embedded,
                    focus,
                    elapsed: Duration::ZERO,
                    playing_since: motion.then(Instant::now),
                    activations: 0,
                    actions: actions::State::default(),
                    fields: fields::State::default(),
                    overlays: overlays::State::default(),
                    surfaces: surfaces::State::default(),
                }
            })
        });
        cx.spawn(async move |_| match window.await {
            Ok(_) => preview_status(
                true,
                if has_primary_control { "Preview ready. Press Enter or Space to activate the button." } else { "Preview ready." },
            ),
            Err(error) => preview_status(false, &format!("The preview could not open. {error}")),
        })
        .detach();
    });
    PREVIEW_APP.with(|current| *current.borrow_mut() = Some(app));
    set_dark_mode(dark);
}

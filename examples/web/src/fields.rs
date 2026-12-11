use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, Window, div, px};
use vetro::{GlassDateReel, GlassInput, GlassSearch, ReelDate, ReelMode, SearchLayer};

use super::{Demo, feedback_pill, preview_status};

const START_DATE: ReelDate = ReelDate { year: 2026, month: 12, day: 10, hour: 9, minute: 0 };
const SEARCH_ITEMS: [&[&str]; 2] = [&["Glass Card", "Glass Button"], &["Getting Started"]];

#[derive(Default)]
pub(super) struct State {
    feedback: Option<String>,
    invalid_handle: bool,
}

pub(super) fn render(story: &str, demo: &Demo, window: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let width = (f32::from(window.viewport_size().width) - 48.).clamp(160., 300.);
    match story {
        "input" => input(demo, width, cx),
        "search" => search(demo, width, cx),
        _ => date_reel(demo, cx),
    }
}

fn feedback(demo: &Demo, initial: &str, cx: &Context<Demo>) -> gpui::Div {
    feedback_pill(cx).max_w(px(280.)).px(px(12.)).py(px(4.)).child(demo.fields.feedback.as_deref().unwrap_or(initial).to_owned())
}

fn input(demo: &Demo, width: f32, cx: &Context<Demo>) -> AnyElement {
    // docs:start input
    let field = GlassInput::new("profile-handle")
        .width(width)
        .start("@")
        .placeholder("Username")
        .invalid(demo.fields.invalid_handle)
        .error("Use 3–24 letters, digits, or hyphens.")
        .error_for(0.)
        .on_change(cx.listener(|demo, _: &str, _, cx| {
            if demo.fields.invalid_handle {
                demo.fields.invalid_handle = false;
                cx.notify();
            }
        }))
        .on_submit(cx.listener(|demo, name: &str, _, cx| {
            let valid = (3..=24).contains(&name.len()) && name.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');
            demo.fields.invalid_handle = !valid;
            demo.fields.feedback = valid.then(|| format!("Saved @{name}"));
            preview_status(true, demo.fields.feedback.as_deref().unwrap_or("Use 3–24 letters, digits, or hyphens."));
            cx.notify();
        }));
    // docs:end input

    div().flex().flex_col().items_center().gap(px(12.)).child(feedback(demo, "Profile handle", cx)).child(field).into_any_element()
}

fn search(demo: &Demo, width: f32, cx: &Context<Demo>) -> AnyElement {
    let on_select = cx.listener(|demo, &(layer, item): &(usize, usize), _, cx| {
        let label = SEARCH_ITEMS[layer][item];
        let status = format!("Selected {label}");
        preview_status(true, &status);
        demo.fields.feedback = Some(status);
        cx.notify();
    });

    // docs:start search
    let field = GlassSearch::new("catalog-search")
        .width(width)
        .placeholder("Try glass")
        .empty("No results")
        .layer(SearchLayer::new("Components").item(SEARCH_ITEMS[0][0]).item(SEARCH_ITEMS[0][1]))
        .layer(SearchLayer::new("Guides").item(SEARCH_ITEMS[1][0]))
        .on_action(move |layer, item, window, cx| on_select(&(layer, item), window, cx));
    // docs:end search

    div()
        .h(px(252.))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(10.))
        .child(feedback(demo, "Search the catalog", cx))
        .child(field)
        .into_any_element()
}

fn date_reel(demo: &Demo, cx: &Context<Demo>) -> AnyElement {
    let on_change = cx.listener(|demo, date: &ReelDate, _, cx| {
        let status = format!("Selected {}", date.iso(true, true).replace('T', " "));
        preview_status(true, &status);
        demo.fields.feedback = Some(status);
        cx.notify();
    });

    // docs:start date-reel
    let reel = GlassDateReel::new("appointment")
        .mode(ReelMode::DateTime)
        .value(START_DATE)
        .years(2020, 2035)
        .minute_step(5)
        .intro(false)
        .on_change(move |date, window, cx| on_change(&date, window, cx));
    // docs:end date-reel

    div().flex().flex_col().items_center().gap(px(4.)).child(feedback(demo, "Selected 2026-12-10 09:00", cx)).child(reel).into_any_element()
}

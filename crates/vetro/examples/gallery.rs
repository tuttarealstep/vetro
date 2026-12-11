//! Interactive component gallery. Run `cargo run -p vetro --example gallery`.
//! Set `VETRO_DARK=1` for the dark palette.

use std::time::{Duration, Instant};

use gpui::{
    App, Bounds, Context, Div, FontWeight, Hsla, IntoElement, ParentElement, Render, Styled, Task, Window, WindowBounds, WindowOptions,
    div, hsla, prelude::*, px, rgb, size,
};
use vetro::{
    DialogAction, GlassAccordion, GlassActionButton, GlassBadge, GlassButton, GlassButtonGroup, GlassCard, GlassCheckbox, GlassDateReel,
    GlassDialog, GlassInput, GlassMenu, GlassPage, GlassPillAccordion, GlassSearch, GlassSelect, GlassSlideToConfirm, GlassSlider,
    GlassSwitch, GlassTabs, GlassToaster, MenuItem, ReelDate, Rgb, SearchLayer, Sweep, SweepFrom, Toast, glass_popover, sweep_layer, toast,
};

const MONTHS: [&str; 12] = ["gen", "feb", "mar", "apr", "mag", "giu", "lug", "ago", "set", "ott", "nov", "dic"];
const FILES: [&str; 4] = ["Bozza.pdf", "Calendario.pdf", "Note di progetto.txt", "Resoconto.pdf"];
const DEMO_DELAY: Duration = Duration::from_millis(650);
const DEMO_RESET: Duration = Duration::from_secs(3);

#[derive(Default)]
struct Gallery {
    dark: bool,
    sweep: Option<Sweep>,
    alternate_colors: bool,
    page: usize,
    dialog_open: bool,
    email_invalid: bool,
    search_pending: Option<Task<()>>,
    search_results: Vec<&'static str>,
}

fn sample(label: &'static str, component: impl IntoElement) -> Div {
    div()
        .flex()
        .flex_col()
        .items_start()
        .gap(px(8.))
        .child(div().text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).child(label))
        .child(component)
}

fn column() -> Div {
    div().flex().flex_col().items_start().gap(px(24.)).flex_1().min_w_0()
}

impl Gallery {
    fn controls(cx: &Context<Self>) -> Div {
        div()
            .flex()
            .gap(px(28.))
            .child(
                column()
                    .child(sample(
                        "Scheda e badge",
                        GlassCard::new()
                            .w(px(300.))
                            .p(px(20.))
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .child(div().text_size(px(20.)).font_weight(FontWeight::SEMIBOLD).child("Liquid Glass"))
                            .child("La scheda sfoca e tinge ciò che si vede attraverso il vetro.")
                            .child(GlassBadge::new("badge", "Nuovo").absolute().top(px(-10.)).right(px(14.))),
                    ))
                    .child(sample(
                        "Pulsanti ed effetto sweep",
                        div()
                            .flex()
                            .gap(px(12.))
                            .child(GlassButton::new("sweep", "Avvia sweep").on_click(cx.listener(|this, _, _, cx| {
                                this.sweep = Some(Sweep::start(SweepFrom::Top));
                                this.alternate_colors = !this.alternate_colors;
                                cx.notify();
                            })))
                            .child(GlassButton::new("save", "Salva").tinted(Rgb::hex(0x2563eb)).on_click(|_, _, cx| {
                                toast(cx, Toast::new("Salvataggio riuscito").success());
                            })),
                    )),
            )
            .child(
                column()
                    .child(sample(
                        "Interruttore e casella",
                        div()
                            .flex()
                            .items_center()
                            .gap(px(18.))
                            .child(GlassSwitch::new("wifi").checked(true).label("Wi-Fi"))
                            .child(GlassCheckbox::new("remember").label("Ricordami")),
                    ))
                    .child(sample("Schede", GlassTabs::new("range").options(["Giorno", "Settimana", "Mese"])))
                    .child(sample("Cursore", div().w(px(280.)).child(GlassSlider::new("volume").value(40.).label("Volume")))),
            )
    }

    fn actions() -> Div {
        div()
            .flex()
            .gap(px(28.))
            .child(
                column()
                    .child(sample(
                        "Pulsante di azione",
                        GlassActionButton::new("publish", "Pubblica")
                            .pending_label("Pubblicazione in corso")
                            .success_label("Pubblicato")
                            .reset_after(DEMO_RESET)
                            .on_action(|done, _, cx| {
                                let wait = cx.background_executor().timer(DEMO_DELAY);
                                cx.spawn(async move |cx| {
                                    wait.await;
                                    cx.update(|cx| done.succeed(cx));
                                })
                                .detach();
                            }),
                    ))
                    .child(sample(
                        "Scorri per confermare",
                        div().w(px(300.)).child(
                            GlassSlideToConfirm::new("send", "Scorri per inviare")
                                .pending_label("Invio in corso")
                                .success_label("Inviato")
                                .reset_after(DEMO_RESET)
                                .on_confirm(|done, _, cx| {
                                    let wait = cx.background_executor().timer(DEMO_DELAY);
                                    cx.spawn(async move |cx| {
                                        wait.await;
                                        cx.update(|cx| done.succeed(cx));
                                    })
                                    .detach();
                                }),
                        ),
                    )),
            )
            .child(
                column()
                    .child(sample(
                        "Gruppo di pulsanti",
                        GlassButtonGroup::new("message")
                            .item("Archivia", |_, _, cx| toast(cx, Toast::new("Messaggio archiviato")))
                            .separator()
                            .reveal_item("+", "Aggiungi", |_, _, cx| toast(cx, Toast::new("Azione Aggiungi selezionata"))),
                    ))
                    .child(sample(
                        "Notifica",
                        GlassButton::new("toast", "Mostra notifica").on_click(|_, _, cx| {
                            toast(cx, Toast::new("Modifiche salvate").description("Scorri la notifica di lato per chiuderla.").success());
                        }),
                    )),
            )
    }

    fn fields(&self, cx: &Context<Self>) -> Div {
        let gallery = cx.entity().downgrade();
        let search = GlassSearch::new("search")
            .width(300.)
            .placeholder("Cerca ad esempio «note»")
            .layer(SearchLayer::new("App").item("Note").item("Calendario"))
            .layer(SearchLayer::new("Archivio").found(self.search_results.iter().copied()).loading(self.search_pending.is_some()))
            .on_query(move |query, layer, _, cx| {
                gallery
                    .update(cx, |this, cx| {
                        this.search_pending = None;
                        this.search_results.clear();
                        if !query.trim().is_empty() && layer != Some(0) {
                            let query = query.trim().to_lowercase();
                            let wait = cx.background_executor().timer(DEMO_DELAY);
                            this.search_pending = Some(cx.spawn(async move |gallery, cx| {
                                wait.await;
                                gallery
                                    .update(cx, |this, cx| {
                                        this.search_results =
                                            FILES.into_iter().filter(|file| file.to_lowercase().contains(&query)).collect();
                                        this.search_pending = None;
                                        cx.notify();
                                    })
                                    .ok();
                            }));
                        }
                        cx.notify();
                    })
                    .ok();
            })
            .on_action(|_, _, _, cx| toast(cx, Toast::new("Risultato selezionato")));
        div()
            .flex()
            .gap(px(28.))
            .child(
                column()
                    .child(sample(
                        "Campo di testo",
                        GlassInput::new("email")
                            .width(300.)
                            .placeholder("Indirizzo email")
                            .invalid(self.email_invalid)
                            .error("Inserisci un indirizzo email valido")
                            .on_change(cx.listener(|this, text: &str, _, cx| {
                                this.email_invalid = !text.is_empty() && !text.contains('@');
                                cx.notify();
                            })),
                    ))
                    .child(sample("Ricerca", search)),
            )
            .child(
                column().child(sample(
                    "Selettore di data e ora",
                    GlassDateReel::new("date")
                        .value(ReelDate::parse("2026-12-10T09:00").unwrap())
                        .day_first(true)
                        .month_names(MONTHS)
                        .minute_step(5)
                        .unavailable(|date| date.day == 15),
                )),
            )
    }

    fn panels(cx: &Context<Self>) -> Div {
        div()
            .flex()
            .gap(px(28.))
            .child(
                column()
                    .child(sample(
                        "Menu e popover",
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .child(
                                GlassMenu::new("menu", "Archivio")
                                    .item("Apri")
                                    .item("Duplica")
                                    .separator()
                                    .item(MenuItem::new("Elimina").destructive())
                                    .on_select(|_, _, cx| toast(cx, Toast::new("Voce del menu selezionata"))),
                            )
                            .child(glass_popover("popover", "Dettagli", |_, _, _| {
                                div().child("Il popover prende forma dal suo pulsante.").into_any_element()
                            })),
                    ))
                    .child(sample(
                        "Fisarmonica a riquadri",
                        GlassAccordion::new("accordion")
                            .width(300.)
                            .item("Materiale", "Il vetro si adatta ai colori che ha sotto.")
                            .item("Movimento", "I riquadri si spostano quando ne apri uno."),
                    )),
            )
            .child(
                column()
                    .child(sample(
                        "Select e finestra di dialogo",
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .child(
                                GlassSelect::new("role")
                                    .width(155.)
                                    .options(["Amministratore", "Autore", "Lettore"])
                                    .placeholder("Scegli un ruolo"),
                            )
                            .child(GlassButton::new("open-dialog", "Apri dialogo").on_click(cx.listener(|this, _, _, cx| {
                                this.dialog_open = true;
                                cx.notify();
                            }))),
                    ))
                    .child(sample(
                        "Fisarmonica a pillole",
                        GlassPillAccordion::new("pills")
                            .card_width(300.)
                            .item("Vetro", "La pillola si apre e diventa una scheda.")
                            .item("Tastiera", "Premi Esc per richiudere la scheda."),
                    )),
            )
    }
}

impl Render for Gallery {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let hues = if self.alternate_colors { [0.35, 0.8, 0.02] } else { [0.58, 0.95, 0.12] };
        let blob = |x: f32, y: f32, d: f32, hue: f32| {
            let color: Hsla = hsla(hue, 0.85, 0.58, if self.dark { 0.26 } else { 0.28 });
            div().absolute().left(px(x)).top(px(y)).size(px(d)).rounded(px(d / 2.)).bg(color)
        };
        let content = match self.page {
            0 => Self::controls(cx),
            1 => Self::actions(),
            2 => self.fields(cx),
            _ => Self::panels(cx),
        };
        let select_page = cx.listener(|this, &page, _, cx| {
            this.page = page;
            this.search_pending = None;
            this.search_results.clear();
            this.email_invalid = false;
            cx.notify();
        });
        let close_dialog = cx.listener(|this, &(), _, cx| {
            this.dialog_open = false;
            cx.notify();
        });
        let mut root = div()
            .size_full()
            .relative()
            .overflow_hidden()
            .bg(if self.dark { rgb(0x101014) } else { rgb(0xf2f2f5) })
            .text_color(if self.dark { rgb(0xf0f0f5) } else { rgb(0x20222a) })
            .child(blob(45., 210., 235., hues[0]))
            .child(blob(300., 160., 160., hues[1]))
            .child(blob(580., 245., 245., hues[2]))
            .child(
                div()
                    .relative()
                    .p(px(32.))
                    .flex()
                    .flex_col()
                    .gap(px(28.))
                    .child(div().text_size(px(28.)).font_weight(FontWeight::SEMIBOLD).child("Galleria Vetro"))
                    .child(
                        div().flex().child(
                            GlassTabs::new("gallery-pages")
                                .options(["Controlli", "Azioni", "Campi", "Pannelli"])
                                .selected(self.page)
                                .on_select(move |page, window, cx| select_page(&page, window, cx)),
                        ),
                    )
                    .child(content),
            );
        if let Some(sweep) = self.sweep {
            match sweep.progress(Instant::now()) {
                Some(progress) => {
                    root = root.child(sweep_layer(sweep, progress, self.dark));
                    window.request_animation_frame();
                }
                None => self.sweep = None,
            }
        }
        root.child(
            GlassDialog::new("dialog")
                .open(self.dialog_open)
                .title("Salvare le modifiche?")
                .description("Le modifiche saranno disponibili alla prossima apertura.")
                .action(DialogAction::new("Annulla"))
                .action(DialogAction::new("Salva").solid().on_click(|_, cx| toast(cx, Toast::new("Modifiche salvate").success())))
                .on_dismiss(move |window, cx| close_dialog(&(), window, cx)),
        )
        .child(GlassToaster::new())
    }
}

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        let dark = std::env::var("VETRO_DARK").is_ok_and(|v| v == "1");
        cx.set_global(GlassPage(if dark { Rgb::hex(0x101014) } else { Rgb::hex(0xf2f2f5) }));
        let bounds = Bounds::centered(None, size(px(880.), px(620.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(760.), px(560.))),
                ..Default::default()
            },
            move |window, cx| {
                window.set_window_title("Galleria Vetro");
                cx.new(|_| Gallery { dark, ..Gallery::default() })
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}

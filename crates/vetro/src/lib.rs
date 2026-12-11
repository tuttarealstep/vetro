//! Liquid glass components for GPUI: cards, buttons, controls, menus, fields, pickers, toasts and the sweep, drawn by a real shader.
//!
//! A port of [Liquid Glass UI](https://liquidglass.onemorethink.dev) by Bilal Abdullah Gürşen
//! (MIT). The glass reads what the window drew beneath it through the backdrop primitive of
//! the GPUI patch in `patches/`, so an app needs that patch (see the README).
//!
//! ```ignore
//! use vetro::{GlassButton, GlassCard};
//!
//! GlassCard::new().p_5().child("Hello");
//! GlassButton::new("go", "Get started").on_click(|_, _, _| {});
//! ```

mod accordion;
mod action;
mod badge;
mod button;
mod card;
mod checkbox;
mod dialog;
mod gather;
mod group;
mod input;
mod knob;
mod layer;
mod pills;
mod popup;
mod reel;
mod search;
mod slide;
mod slider;
mod sweep;
mod switch;
mod tabs;
mod toast;

pub use accordion::{AccordionState, GlassAccordion};
pub use action::{ActionHandle, ActionState, GlassActionButton};
pub use badge::{BadgeState, GlassBadge};
pub use button::{ButtonIcon, ButtonSize, GlassButton};
pub use card::GlassCard;
pub use checkbox::{CheckShape, CheckState, GlassCheckbox};
pub use dialog::{ActionKind, DialogAction, DialogState, GlassDialog};
pub use gather::{Gather, gather_layer};
pub use group::{GlassButtonGroup, GroupSize};
pub use input::{GlassInput, InputSize, InputState, TextEdit, field_style};
pub use knob::{FrameClock, paint_knob};
pub use layer::{GlassMotion, GlassPage, glass_layer, paint_glass, paint_lens, paint_melted};
pub use pills::{GlassPillAccordion, PillsState};
pub use popup::{GlassMenu, GlassPopup, GlassSelect, KeyOptions, MenuItem, PopupHandle, PopupSide, PopupState, glass_popover};
pub use reel::{DateReelState, GlassDateReel, ReelMode};
pub use search::{GlassSearch, SearchItem, SearchLayer, SearchState};
pub use slide::{GlassSlideToConfirm, SlideHandle, SlideSize, SlideState};
pub use slider::{GlassSlider, SliderSize, SliderState};
pub use sweep::{GlassPageTurn, PageTurn, Sweep, SweepFrom, begin_turn, cancel_turn, finish_turn, sweep_layer};
pub use switch::{ControlSize, GlassSwitch, SwitchState};
pub use tabs::{GlassTabs, TabsSize, TabsState};
pub use toast::{GlassToaster, Toast, ToastKind, Toasts, toast};
pub use vetro_core as core;
pub use vetro_core::reel::ReelDate;
pub use vetro_core::{GlassStyle, Material, Optics, Rgb};

/// The glass shader: the WGSL port of Liquid Glass UI's lens.
pub static GLASS_SHADER: gpui::BackdropShader = gpui::BackdropShader { label: "vetro_glass", source: include_str!("shaders/glass.wgsl") };

/// The sweep's wave (Distortion Waves): a front that swells, splits and blurs the window as it crosses it.
pub static WAVE_SHADER: gpui::BackdropShader = gpui::BackdropShader { label: "vetro_wave", source: include_str!("shaders/wave.wgsl") };

/// The gather: the page leaning in towards a point and rippling as it lets go.
pub static GATHER_SHADER: gpui::BackdropShader =
    gpui::BackdropShader { label: "vetro_gather", source: include_str!("shaders/gather.wgsl") };

/// The lens of the controls (switch knob, checkbox cap): a frosted pill that turns to clear glass.
pub static KNOB_SHADER: gpui::BackdropShader = gpui::BackdropShader { label: "vetro_knob", source: include_str!("shaders/knob.wgsl") };

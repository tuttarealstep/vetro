//! The pure part of vetro: springs, colours, the lens and the numbers of the look.
//!
//! No GPUI here, so every rule of the look can be tested without a window. The numbers come
//! from Liquid Glass UI by Bilal Abdullah Gürşen (MIT, github.com/bilalgursen/liquid-glass).

pub mod accordion;
pub mod action;
pub mod badge;
pub mod cohesion;
pub mod color;
pub mod control;
pub mod gather;
pub mod lens;
pub mod optics;
pub mod popup;
pub mod pull;
pub mod reel;
pub mod reveal;
pub mod search;
pub mod slide;
pub mod spring;
pub mod tabs;
pub mod wave;

pub use color::Rgb;
pub use control::*;
pub use lens::*;
pub use optics::*;
pub use popup::{DialogMotion, GrowMotion, GrowShape, MorphMotion, PopupMotion, Rect, ToastMotion, growing_style, item_in, surface_style};
pub use spring::{Spring, SpringConfig, springs};
pub use tabs::{TabBox, TabsMotion, nearest_tab};

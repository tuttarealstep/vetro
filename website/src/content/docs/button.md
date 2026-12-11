---
title: Button
description: A clear or tinted glass button that responds to pointer movement and presses.
group: actions
order: 4
demo: button
instruction: Press the glass button to increment the counter.
---

## Usage

Pass a stable element ID and a label to `GlassButton::new`. Use `.on_click(...)` to attach an action. In the [First window](../../first-window/) example, clicking the button updates the counter.

{{rust:button}}

## Appearance and interaction

| Method | Effect |
| --- | --- |
| `.tinted(Rgb::hex(...))` | Colors the glass. The default material is clear. |
| `.size(ButtonSize::...)` | Sets `Small`, `Medium`, `Large`, or `ExtraLarge`. The default is `Medium`. |
| `.pull(false)` | Keeps the button in place when you hold and drag the pointer. |

Press a button in the preview to see light gather under the pointer. The preview also adds focus handling and activation with **Enter** or **Space**. In your app, attach the same action to clicks and keyboard input through a focusable GPUI control.

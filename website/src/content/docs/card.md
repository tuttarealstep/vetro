---
title: Card
description: A glass card that blurs and refracts the scene drawn behind it.
group: components
order: 3
demo: card
instruction: Pause the scene to inspect the lens along the card edge.
---

## Usage

Add GPUI elements to `GlassCard` with `.child(...)` and arrange them with layout methods such as `.w(...)`, `.p(...)`, and `.gap(...)`. This snippet comes from [First window](../../first-window/), where `button` is the control shown in [Button](../button/).

{{rust:card}}

## Appearance

| Method | Effect |
| --- | --- |
| `.tint(amount)` | Tint coverage from `0.0` to `1.0`. Lower values reveal more of the backdrop. |
| `.blur(px)` | Blur in pixels. Use `0.0` for a sharp refracted backdrop. |
| `.corner(px)` | Corner radius in pixels. The default is `28.0`. |

In the preview, watch the lines and shapes change as they pass behind the glass. In your app, draw the backdrop in the same window before the card. The rim effect is subtler on a solid background.

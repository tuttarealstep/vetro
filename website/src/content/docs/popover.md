---
title: Popover
description: A small surface that grows from its trigger and holds custom GPUI content.
group: overlays
order: 51
demo: popover
instruction: Open File details, then choose Done or click outside the panel to close it.
---

## Usage

Pass a stable ID, a trigger label, and a closure that returns the panel content to `glass_popover`. The closure receives a `PopupHandle` you can clone into an action callback to close the surface.

{{rust:popover}}

## Designing the panel

- Use a popover for contextual details or small controls near the trigger.
- Use `.width(px)` to size the surface for the content.
- The popup closes when you click outside or use **Escape** with focus on the trigger. Give the panel a visible close action when its contents include an interaction.

Use [Menu](../menu/) for a list of commands and [Dialog](../dialog/) for a window-level decision.

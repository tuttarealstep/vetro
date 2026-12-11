---
title: Menu
description: An anchored list of actions with optional separators, disabled items, and destructive styling.
group: overlays
order: 50
demo: menu
instruction: Open File for a standard menu or Actions to see disabled and destructive items.
---

## Usage

Create a `GlassMenu` with a stable ID and a trigger label. Add actions with `.item(...)` and handle the chosen action in `.on_select(...)`.

{{rust:menu}}

## Items and placement

| Method | Effect |
| --- | --- |
| `MenuItem::new(label).detail(text)` | Adds a short label on the right, such as a shortcut hint. |
| `.disabled(true)` | Shows an item without letting users select it. |
| `.destructive()` | Colors an action red. Your callback owns the action and any confirmation. |
| `.separator()` | Draws a divider. It occupies no index in `.on_select(...)`. |
| `.width(px)` and `.side(PopupSide::Above)` | Set the menu width and choose where it opens relative to the trigger. |

With focus on the trigger, use the arrow keys to navigate, **Enter** or **Space** to choose, and **Escape** to close. Typing finds an enabled item by its label prefix.

Use [Select](../select/) when the chosen value should stay visible in a field. For a destructive action that needs confirmation, open a [Dialog](../dialog/).

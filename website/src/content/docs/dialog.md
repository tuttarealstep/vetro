---
title: Dialog
description: A modal glass surface with a title, an optional description, and explicit actions.
group: overlays
order: 52
demo: dialog
instruction: Open the dialog and choose Publish or Cancel. Escape also dismisses it.
---

## Usage

Keep an open flag in your view state and render `GlassDialog` in the same window as the trigger. Set the flag when opening the dialog and clear it in `.on_dismiss(...)`. Give each `DialogAction` its own callback if it needs to do work before dismissal.

{{rust:dialog}}

## Actions and dismissal

- `DialogAction::new(...)` creates a quiet action. `.solid()` highlights a primary action and `.destructive()` styles a destructive one.
- Action callbacks run before the dialog calls `.on_dismiss(...)`. The example uses that callback to restore focus to the trigger.
- `.alert()` makes the pane narrower and requires an action or **Escape** to dismiss it. The standard dialog also allows clicks on the dimmed backdrop to dismiss it.

Use [Popover](../popover/) for contextual content around a trigger and [Toast](../toast/) for a brief notification after an action.

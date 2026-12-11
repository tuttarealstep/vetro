---
title: Action Button
description: A glass button with progress and success states for one action.
group: actions
order: 30
demo: action-button
instruction: Save changes to watch the arrow merge into the button, then become a check.
---

## Usage

Set an idle label with `GlassActionButton::new(...)` and start the work in `.on_action(...)`. The callback receives an `ActionHandle`. Call `succeed(cx)` when the work completes or `fail(cx)` when it fails. This excerpt uses a short timer to simulate saving and `preview_status(...)` to announce updates in the demo.

{{rust:action-button}}

## States

- `.pending_label(...)` and `.success_label(...)` set the text shown with the spinner and checkmark.
- `.error_label(...)` sets the text after a failure. The button then allows another attempt.
- `.reset_after(...)` returns a successful button to idle after a delay. Use `.reset_key(...)` for an explicit reset controlled by your app.

With motion enabled, each new label comes into focus as it enters. To change the scene after the action succeeds, see [Sweep](../sweep/#page-turns).

Choose a [Button](../button/) for an immediate command. For an action that should require a deliberate gesture, see [Slide to Confirm](../slide-to-confirm/).

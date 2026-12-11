---
title: Toast
description: A temporary notification that can show a result, a short description, and an action.
group: overlays
order: 53
demo: toast
instruction: Show a toast, then use Undo, close it, or drag it to the side.
---

## Usage

Mount one `GlassToaster` in the window and call `toast(cx, ...)` when you want to show a notification. Build the message with `Toast::new(...)` and add a short description or a recovery action when needed.

{{rust:toast}}

## Options

| Method | Effect |
| --- | --- |
| `.description(text)` | Adds one line under the title. |
| `.success()` or `.error()` | Gives the message a status indicator. |
| `.duration(Duration::...)` | Controls the lifetime before the toast dismisses automatically. |
| `.action(label, callback)` | Adds an action and dismisses the toast after it runs. |

The toaster places new notifications at the upper-right of its window. When several are visible, click the stack to expand it. Notifications can be dismissed with the close control or swiped to the side.

The page briefly leans toward an arriving toast and ripples as it settles. Set `GlassToaster::new().gather(false)` for a still backdrop.

Use [Dialog](../dialog/) when a person must answer before they can continue.

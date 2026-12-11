---
title: Slide to Confirm
description: A draggable glass thumb for actions that require deliberate confirmation.
group: actions
order: 32
demo: slide-to-confirm
instruction: Drag the thumb all the way to the right, or focus it and press Enter.
---

## Usage

Give `GlassSlideToConfirm` a stable element ID and a short instruction. Start the work in `.on_confirm(...)`, then use the `SlideHandle` to report success or failure. Place the control inside a container with a width that allows the thumb to travel. The preview uses a timer to simulate sending and `preview_status(...)` to announce updates.

{{rust:slide-to-confirm}}

## Confirmation and result

`.threshold(...)` sets the share of the track the thumb must reach before release confirms the action. The default is `0.9`. Releasing early can return the thumb to its starting position. With focus on the control, use the arrow keys to move the thumb or press **End**, **Enter**, or **Space** to confirm.

Use `.pending_label(...)`, `.success_label(...)`, and `.error_label(...)` to show the result. Call `fail(cx)` to return the thumb to the start when the action fails. Use `.reset_after(...)` to reopen the track after success.

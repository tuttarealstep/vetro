---
title: Input
description: A glass text field with optional affixes, a clear button, and validation feedback.
group: fields
order: 40
demo: input
instruction: Type a username and press Enter. Try a short name to see the validation message.
---

## Usage

Create a `GlassInput` with a stable element ID. The preview adds `@` as a prefix and validates the username on Enter. Its view supplies the invalid state and clears it when the user edits the value.

{{rust:input}}

## Value and feedback

| Method | Effect |
| --- | --- |
| `.value(text)` | Updates the field when the value supplied by the app changes. The field keeps its own edits between updates. |
| `.start(text)` and `.end(text)` | Display affixes inside the field. The callbacks receive the editable text by itself. |
| `.on_change(handler)` | Receives edits and changes made with the clear button. |
| `.on_submit(handler)` | Receives the current text on Enter. |
| `.invalid(flag)` and `.error(message)` | Show the invalid state and a message when `flag` becomes `true`. Set `.error_for(0.)` to keep the message visible while the value is invalid. |

Click the field to edit it. Use the clear button at the right edge to reset its value.

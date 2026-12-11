---
title: Accordion
description: A stack of glass tiles that separate as an answer opens.
group: components
order: 14
demo: accordion
instruction: Select a question to expand its answer. Select it again to close it.
---

## Usage

Use `GlassAccordion` for questions and answers or short details arranged in a single stack. Each `.item(...)` takes a title and an answer. One tile opens at a time by default.

{{rust:accordion}}

The preview sets `width` to fit its viewport and uses the change callback to announce the open answer.

## Behavior

| Method | Effect |
| --- | --- |
| `.open(vec![0])` | Opens the first tile initially. Updating the list changes the open tiles. |
| `.multiple(true)` | Lets several tiles stay open at once. |
| `.bounce(false)` | Removes the height overshoot as a tile expands. |
| `.on_change(...)` | Reports the zero-based indices of all open tiles. |

For standalone pills that expand into cards, see [Pill Accordion](../pill-accordion/).

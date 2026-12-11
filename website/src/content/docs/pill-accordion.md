---
title: Pill Accordion
description: Compact glass pills that expand into cards with room for a short note.
group: components
order: 15
demo: pill-accordion
instruction: Open a pill, then use the arrow controls to switch cards or Escape to close it.
---

## Usage

Use `GlassPillAccordion` when collapsed items should stay as compact labels. Each `.item(...)` pairs a pill label with the text of its expanded card.

{{rust:pill-accordion}}

The preview sets `width` to fit its viewport and announces which card opens.

## Navigation and sizing

One card can be open at a time. Click a pill to open it. While a card is open, its controls move to the previous or next card and close it. With the accordion focused, use **Up Arrow**, **Down Arrow**, or **Escape**.

Use `.open(Some(0))` to start with the first card open, `.card_width(...)` to set the width of expanded cards, and `.controls(false)` to hide the visible navigation buttons. `.on_change(...)` receives the open card’s zero-based index or `None` when all cards are closed.

For questions grouped into one block, see [Accordion](../accordion/).

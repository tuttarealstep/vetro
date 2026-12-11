---
title: Select
description: A labeled field for choosing one value from a list of options.
group: fields
order: 43
demo: select
instruction: Open the field and choose a role. The field displays your selection.
---

## Usage

Build a `GlassSelect` with a stable ID, a label, and the available options. Keep the current index in your view state, update it in `.on_change(...)`, and pass it back with `.selected(...)` when you render. The preview starts with `None`, which displays the placeholder.

{{rust:select}}

## Behavior

- `.options(...)` adds the list in display order. Use `.option(MenuItem::new(...).disabled(true))` for an option that should be visible but unavailable.
- `.width(px)` sets the width of both the field and the open list.
- With focus on the field, arrow keys move the highlight, **Enter** or **Space** chooses the highlighted value, and **Escape** closes the list. Type the start of an option to move the highlight to it.

Use [Menu](../menu/) when choosing an item runs a command. Use Select when the choice is part of the current form or view state.

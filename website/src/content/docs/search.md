---
title: Search
description: A glass search field that ranks results across named sources and expands to display them.
group: fields
order: 41
demo: search
instruction: Type glass, then select a result with the pointer or press an arrow key and Enter.
---

## Usage

Give `GlassSearch` one or more `SearchLayer` values. Each layer has a label and a list of items. The preview has two components and a getting-started guide. Its `on_select` callback uses the indices passed by `.on_action(...)` to display the selected label.

{{rust:search}}

## Interaction

- Use Up and Down to move through results and Enter to select one.
- Use Right or Tab to accept an available completion. Escape clears the query.
- When multiple layers match, click a layer label to restrict the search to that source.

The field opens downward, so leave space below it for the results. Use `.empty(...)` to customize the message for an unmatched query.

When the empty field stays focused or hovered, source shortcuts appear beside it. Use `.layers_after(seconds)` to adjust the delay. A placeholder that exceeds the available width scrolls inside the field.

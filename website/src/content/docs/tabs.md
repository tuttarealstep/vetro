---
title: Tabs
description: A segmented control whose glass lens moves between the selected options.
group: controls
order: 23
demo: tabs
instruction: Choose a period, or drag the selected lens from one segment to another.
---

## Usage

Use `GlassTabs` to choose one option from a short list. Provide labels with `.options(...)` and set `.selected(...)` to a zero-based index. `.on_select(|index, _, _| …)` reports changes so the app can update the content associated with the selection.

{{rust:tabs}}

## Appearance and interaction

The options are horizontal by default. Use `.vertical()` to stack them, `.size(TabsSize::Small)` to reduce their height, or `.highlight(...)` to set the highlight color.

Click an option or drag the selection lens to it. When focused, use **Left** and **Right** for horizontal tabs or **Up** and **Down** for vertical tabs. **Home** and **End** choose the first and last options.

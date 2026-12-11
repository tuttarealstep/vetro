---
title: Checkbox
description: A checkmark that draws itself under a glass cap when selected.
group: controls
order: 21
demo: checkbox
instruction: Toggle both shapes to see how the glass bends the checkmark.
---

## Usage

Use `GlassCheckbox` for a choice that can be checked or unchecked. The stable element ID identifies the control across renders. Use `.checked(true)` to start checked or change the supplied value to update it from elsewhere. `.on_change(|checked, _, _| …)` receives the new state after a user change.

{{rust:checkbox}}

## Appearance and interaction

The default shape is a rounded square. Use `.shape(CheckShape::Circle)` for a circular checkbox and `.color(...)` to customize the checked fill. Labels and optional descriptions sit next to the checkbox.

Click the checkbox or its label to toggle it. A focused checkbox also toggles with **Space**. Use `.disabled(true)` to prevent changes.

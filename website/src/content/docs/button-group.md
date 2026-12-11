---
title: Button Group
description: Related actions and labels in a single glass surface.
group: actions
order: 31
demo: button-group
instruction: Select Archive or hover over the plus icon to reveal Add.
---

## Usage

Use `.item(...)` for an action and `.separator()` to divide actions visually. `.reveal_item(...)` displays an icon and reveals its label on hover or keyboard selection. The example uses `select(...)` to create the callback for each action.

{{rust:button-group}}

## Layout and interaction

- `.vertical()` stacks the items. In a horizontal group, use **Left** and **Right** to move between items. In a vertical group, use **Up** and **Down**.
- **Home** and **End** move to the first and last available item. **Enter** or **Space** runs the selected action.
- `.disabled_item(...)` reserves space for an unavailable action. Use `.text(...)` for a persistent label or value within the group.

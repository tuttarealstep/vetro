---
title: Badge
description: A tinted glass status indicator with an animated label.
group: components
order: 13
demo: badge
instruction: Hover over the New badge to speed up its label.
---

## Usage

Create a `GlassBadge` with a stable element ID and a short label. Place it next to the item whose status it describes. The preview places it beside the title of a [Card](../card/).

{{rust:badge}}

## Appearance and motion

`.color(...)` sets the glass color, `.ink(...)` sets the text color, and `.speed(...)` sets the speed in labels per second. `.tint(...)` controls how much of the backdrop shows through.

Pass the user's reduced-motion preference to `.still(...)` to keep the label centered. Use a short label so it fits within the badge at rest.

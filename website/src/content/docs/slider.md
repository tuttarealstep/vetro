---
title: Slider
description: A numeric control with a glass thumb that stretches as it moves.
group: controls
order: 22
demo: slider
instruction: Drag the thumb or click along the track to set the volume.
---

## Usage

Use `GlassSlider` to choose a number within a range. Set the bounds with `.range(min, max)`, the increment with `.step(...)`, and the starting value with `.value(...)`. Give the slider a parent with a width so the track has space to fill. In the [First window](../../first-window/) example, a width is set on the card that holds the controls.

{{rust:slider}}

## Appearance and interaction

The value appears beside the label by default. Use `.show_value(false)` to hide it and `.color(...)` to change the fill. `.lens_scale(...)` sets the size of the lens while the thumb is held: 1, the default, is the full lens; lower values, down to 0.57, where it is no taller than the thumb at rest, open a smaller one for a tight toolbar or a sidebar, and its bend, rim and shadow shrink with it. Attach `.on_change(|value, _, _| …)` to receive changes while the user moves the slider.

Drag the thumb to adjust the value or click the track to jump to a position. When focused, arrow keys move by one step and **Page Up** or **Page Down** moves by one tenth of the range.

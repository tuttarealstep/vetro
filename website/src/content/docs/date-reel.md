---
title: Date Reel
description: A date and time picker with scrollable reels and one shared selection band.
group: fields
order: 42
demo: date-reel
instruction: Scroll or drag a column to change the value. Click a column to use the arrow keys.
---

## Usage

Start a `GlassDateReel` with a `ReelDate`. Set the year range and minute interval to match the values your app accepts. The preview starts at `2026-12-10T09:00`. Its `on_change` callback displays the selected value after the reel settles.

{{rust:date-reel}}

## Configuration and interaction

| Method | Effect |
| --- | --- |
| `.mode(ReelMode::DateTime)` | Shows both date and time. Use `ReelMode::Date` or `ReelMode::Time` to show fewer columns. |
| `.day_first(true)` | Places the day before the month. |
| `.twelve_hours(true)` | Shows a 12-hour clock with an AM or PM column. |
| `.unavailable(check)` | Marks dates matching the predicate as unavailable. Check this condition when accepting the selection in your app. |

Drag, scroll, or click a row to change the selection. With the reel focused, Left and Right move between columns. Up and Down step the active column.

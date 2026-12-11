---
title: Sweep
description: A wave that crosses the window as the page turns, bending, blurring and colouring it.
group: components
order: 16
demo: sweep
instruction: "Press the button: the page leans in, is struck, and a wave leaves the button over the new scene."
---

## Usage

Add `GlassPageTurn::new()` as the last child of the window root, so the wave can read the entire scene beneath it. Give the button that changes the page `GlassActionButton::sweep(SweepFrom::Control, change)`: while the action runs the page leans in towards the button, and when it succeeds the page is struck further in, `change` turns it, and a wave leaves the button as a ring over the new page.

{{rust:sweep}}

## The wave

The wave is Jakub Antalik's Distortion Waves, as Liquid Glass UI uses it: along its front the page swells as under a lens, its colours split and it blurs; colour rides the front and is left on the edges of the window, and specks of light fly out ahead of it.

`SweepFrom::Top`, `Bottom`, `Left` and `Right` send a front across the window from that side. `SweepFrom::Point(x, y)` and `SweepFrom::Control` open a ring.

## Without an action

To play the wave yourself, store a `Sweep::start(SweepFrom::Left)` when the page changes and append `sweep_layer(sweep, progress, dark)` as the last child of the root while `Sweep::progress(Instant::now())` returns `Some`, requesting a frame each time. Under reduced motion, change the page without it.

---
title: First window
description: Open a GPUI window with a glass card and a button that updates the view.
group: start
order: 2
---

## Create the view

After [setting up the project](../installation/), copy this example into `src/main.rs`.

{{rust:first-window}}

`GlassPage` tells Vetro the scene’s base color. GPUI draws the background and the blue block before the card, so the glass can bend the boundary between the two colors. The button increments the counter and `cx.notify()` tells GPUI to redraw the view.

## Run the app

Run the app from `vetro-hello`.

```sh
cargo +1.100 run
```

You can run the same example directly from the Vetro repository.

```sh
cargo run --locked -p vetro --example first_window
```

To run the example from the repository on Linux or macOS, enable the same features listed for the [desktop gallery](../installation/#try-the-desktop-gallery). In the window, click **Increment** to update the counter.

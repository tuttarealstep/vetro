---
title: Switch
description: An on-off switch with a glass knob that follows the pointer while you drag.
group: controls
order: 20
demo: switch
instruction: Click or drag either switch to change its setting.
---

## Usage

Use `GlassSwitch` for a setting that changes immediately. Pass a stable element ID to `new` and use `.checked(true)` to start on. The switch manages its own state and follows the supplied value when it changes between renders. Use `.on_change(|on, _, _| …)` to react to a user change.

{{rust:switch}}

## Appearance and interaction

Use `.description(...)` for supporting text, `.size(ControlSize::Small)` for a compact track, and `.color(...)` to set the track color when on. `.disabled(true)` prevents changes.

Click the track to toggle the setting or drag the knob across it. A focused switch also toggles with **Space** or **Enter**.

# vetro's commands. Install `just` and run `just --list`.

set shell := ["bash", "-cu"]

# A window needs the display servers on Linux and font-kit on macOS (headless otherwise).
platform := if os() == "linux" { "--features gpui_platform/x11,gpui_platform/wayland" } else if os() == "macos" { "--features gpui_platform/font-kit" } else { "" }

default: check

# Formatting, clippy and every test (the screenshots too, on the GPU or lavapipe)
check:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo test --workspace

# The gallery in a window (VETRO_DARK=1 for the dark page)
gallery:
    cargo run -p vetro --example gallery {{platform}}

# The example of the documentation's first window
first-window:
    cargo run -p vetro --example first_window {{platform}}

# Screenshots in target/gallery/
shots:
    cargo test -p vetro --test gallery

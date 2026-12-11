# Vetro in the browser

The browser gallery runs Vetro components inside a GPUI canvas. The lines and circles are part of the GPUI scene, so the WGSL shader can sample them. The default scene has a button to pause the moving backdrop. Use Enter or Space after focusing that button.

## Run locally

From the workspace root, install the WebAssembly target and a `wasm-bindgen` CLI matching the version in `Cargo.lock` (0.2.130 today).

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked
cargo build --locked -p vetro-web --target wasm32-unknown-unknown
wasm-bindgen --target web --out-dir target/vetro-web target/wasm32-unknown-unknown/debug/vetro_web.wasm
cp examples/web/index.html target/vetro-web/index.html
python3 -m http.server 8731 --bind 127.0.0.1 --directory target/vetro-web
```

In PowerShell, use `Copy-Item` instead of `cp` and `python` instead of `python3`. The fonts are compiled into the module.

Open [the local demo](http://127.0.0.1:8731) in a browser with WebGPU enabled. The gallery uses a single-threaded build. Verify that the horizontal lines bend at the card’s edges, that the colors move through the card, and that Pause and Resume control the movement.

The [documentation site](../../website/README.md) uses the same WASM build. `?demo=card` isolates the refracting card, `?demo=button` opens an activation counter, and other component slugs select their own demos. Each documentation page embeds its demo when the visitor runs it.

Browser canvas textures can lack `COPY_SRC`. When a frame needs a backdrop, the patched web renderer draws it into a copyable intermediate texture, then draws that full frame into the canvas. The Regular and SemiBold TTF files come from [IBM Plex Sans](https://github.com/IBM/plex/tree/ba3013d72a8419a22c758cc51c44e04ac7ea565b/packages/plex-sans/fonts/complete/ttf) under the [SIL Open Font License](fonts/license.txt).

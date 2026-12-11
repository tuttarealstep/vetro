# The GPUI patch

Vetro runs a WGSL shader that samples what the window drew beneath it. This folder contains
GPUI 0.3.0 and the patched desktop renderer crates.

- The GPUI core adds a backdrop scene primitive and four-argument paint API. A backdrop marks
  a drawing order boundary. Prior draws are recorded before its snapshot, including those
  outside its visible bounds that the shader can sample. Opaque quads after the first
  backdrop are left in the normal draw order.
- Linux uses wgpu to copy the sampled region into a texture and build its mip chain.
  A surface needs support for the copy-source texture usage.
- Windows copies the Direct3D 11 render target and generates mipmaps. Naga translates WGSL
  to HLSL, which Windows compiles for Shader Model 5.0.
- macOS stores the color and depth attachments across passes, takes a Metal snapshot, and
  runs the same WGSL translated to Metal Shading Language.

The shared shader interface is in [backdrop_prelude.wgsl](gpui/src/backdrop_prelude.wgsl).
The snapshot contains the window's rendered content. The OS compositor's background lies
outside that snapshot. Windows and macOS currently capture the full render target for each
backdrop. Frames with no backdrops keep the original rendering path.

## Using Vetro in an app

Cargo applies patches from the application workspace root. Use the four patches shown
in the [project README](../README.md).

## Licence

GPUI and its renderers are Apache-2.0, by Zed Industries. See the license in each crate.
The patches use the same licence.

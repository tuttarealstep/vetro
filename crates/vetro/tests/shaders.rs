//! Every shader compiles with the renderer's prelude (naga, the compiler wgpu uses).

use gpui::BACKDROP_PRELUDE;

fn check(shader: &gpui::BackdropShader) {
    let source = format!("{BACKDROP_PRELUDE}\n{}", shader.source);
    let module = naga::front::wgsl::parse_str(&source).unwrap_or_else(|e| panic!("{}: {}", shader.label, e.emit_to_string(&source)));
    naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty())
        .validate(&module)
        .unwrap_or_else(|e| panic!("{}: {}", shader.label, e.emit_to_string(&source)));
}

#[test]
fn glass_compiles() {
    check(&vetro::GLASS_SHADER);
}

#[test]
fn wave_compiles() {
    check(&vetro::WAVE_SHADER);
}

#[test]
fn gather_compiles() {
    check(&vetro::GATHER_SHADER);
}

#[test]
fn knob_compiles() {
    check(&vetro::KNOB_SHADER);
}

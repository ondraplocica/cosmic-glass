//! The WGSL shaders parse and validate, as wgpu will ask of them at run time.

fn validate(name: &str, source: &str) {
    let module = naga::front::wgsl::parse_str(source).unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(source)));
    naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty())
        .validate(&module)
        .unwrap_or_else(|e| panic!("{name}: {e:?}"));
}

#[test]
fn the_glass_shader_is_valid() {
    validate("glass.wgsl", include_str!("../src/glass/glass.wgsl"));
}

#[test]
fn the_mip_shader_is_valid() {
    validate("mip.wgsl", include_str!("../src/glass/mip.wgsl"));
}

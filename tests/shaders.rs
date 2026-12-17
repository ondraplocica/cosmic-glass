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

#[test]
fn the_lens_shader_is_valid() {
    validate("lens.wgsl", include_str!("../src/controls/lens.wgsl"));
}

/// The controls fill 60 floats of uniforms (`controls::LENS_FLOATS`): the
/// shader must read exactly those.
#[test]
fn the_lens_uniforms_are_sixty_floats() {
    let source = include_str!("../src/controls/lens.wgsl");
    let module = naga::front::wgsl::parse_str(source).expect("lens.wgsl parses");
    let lens = module
        .types
        .iter()
        .find(|(_, ty)| ty.name.as_deref() == Some("Lens"))
        .expect("lens.wgsl has a Lens struct");
    match &lens.1.inner {
        naga::TypeInner::Struct { span, .. } => assert_eq!(*span, 60 * 4),
        other => panic!("Lens is not a struct: {other:?}"),
    }
}

//! API-shape checks on the decoder entry points that the profile harness
//! cannot express.

use draco_oxide::core::types::ConfigType;
use draco_oxide::{
    encode::{self, encode_mesh},
    io::obj::load_obj,
};

#[test]
fn generic_decode_yields_the_mesh_variant() {
    let mesh = load_obj("data/tetrahedron.obj").expect("load obj");
    let mut buf = Vec::new();
    encode_mesh(mesh, &mut buf, encode::Config::default()).expect("encode");
    assert!(matches!(
        draco_oxide::decode::decode(&buf),
        Ok(draco_oxide::decode::Geometry::Mesh(_))
    ));
}

#[test]
fn encode_mesh_reports_the_decoded_counts() {
    for name in [
        "tetrahedron",
        "cube_uv_normal_seams",
        "cube_quads",
        "open_box",
        "mobius",
        "groove_fan",
        "punctured_sphere",
        "pathological_book",
        "pathological_umbrella",
        "bunny",
        "Duck",
        "FlightHelmet",
        "bldg_chiyoda_lod2",
    ] {
        let mesh = load_obj(format!("data/{name}.obj")).expect("load obj");
        let mut buf = Vec::new();
        let info = encode_mesh(mesh, &mut buf, encode::Config::default()).expect("encode");
        let decoded = draco_oxide::decode::decode_mesh(&buf).expect("decode");
        assert_eq!(info.num_faces, decoded.faces.len(), "{name}: faces");
        let referenced: std::collections::HashSet<_> =
            decoded.faces.iter().flatten().copied().collect();
        assert_eq!(info.num_points, referenced.len(), "{name}: points");
    }
}

//! Checks that the counts `encode_mesh` reports match what Google Draco's
//! `draco_decoder` reconstructs from the stream.
//!
//! Auto-skipped when `draco_decoder` isn't available (build it with
//! `scripts/build-draco.sh`, or point `DRACO_DECODER` at a binary).

use std::path::{Path, PathBuf};
use std::process::Command;

use draco_oxide::core::types::ConfigType;
use draco_oxide::encode::{self, encode_mesh, SequentialConfig};
use draco_oxide::io::obj::load_obj;

const MESHES: &[&str] = &[
    "fan_closed_single_uv_seam",
    "fan_open_uv_seam",
    "fan_closed_two_uv_seams",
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
];

fn find_draco_decoder() -> Option<PathBuf> {
    if let Ok(path) = std::env::var("DRACO_DECODER") {
        let p = PathBuf::from(path);
        return p.is_file().then_some(p);
    }
    let default =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../third_party/draco/_build/draco_decoder");
    default.is_file().then_some(default)
}

/// Decodes `drc` with the reference decoder into PLY, which holds one vertex
/// per point, and returns the `(points, faces)` its header declares.
fn reference_counts(decoder: &Path, drc: &[u8], label: &str) -> (usize, usize) {
    let out_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("outputs/encoded_counts");
    std::fs::create_dir_all(&out_dir).unwrap();
    let drc_path = out_dir.join(format!("{label}.drc"));
    let ply_path = out_dir.join(format!("{label}.ply"));
    std::fs::write(&drc_path, drc).unwrap();
    let output = Command::new(decoder)
        .arg("-i")
        .arg(&drc_path)
        .arg("-o")
        .arg(&ply_path)
        .output()
        .expect("draco_decoder runs");
    assert!(
        output.status.success(),
        "{label}: draco_decoder failed: {}",
        String::from_utf8_lossy(&output.stderr),
    );
    let ply = std::fs::read(&ply_path).unwrap();
    let header_end = ply
        .windows(10)
        .position(|w| w == b"end_header")
        .expect("PLY header");
    let header = String::from_utf8_lossy(&ply[..header_end]);
    let element = |name: &str| {
        header
            .lines()
            .find_map(|l| l.strip_prefix(&format!("element {name} ")))
            .unwrap_or_else(|| panic!("{label}: no {name} element"))
            .trim()
            .parse::<usize>()
            .unwrap()
    };
    (element("vertex"), element("face"))
}

#[test]
fn encode_mesh_reports_the_reference_decoded_counts() {
    let Some(decoder) = find_draco_decoder() else {
        eprintln!("skipping: draco_decoder not found (run scripts/build-draco.sh)");
        return;
    };
    let configs = [
        ("edgebreaker", encode::Config::default()),
        (
            "sequential",
            encode::Config::default().with_sequential(SequentialConfig::default()),
        ),
    ];
    for &name in MESHES {
        for (method, cfg) in &configs {
            let label = format!("{name}_{method}");
            let mesh = load_obj(format!("data/{name}.obj")).expect("load obj");
            let mut buf = Vec::new();
            let info = encode_mesh(mesh, &mut buf, cfg.clone()).expect("encode");
            let (points, faces) = reference_counts(&decoder, &buf, &label);
            assert_eq!(info.num_points, points, "{label}: points");
            assert_eq!(info.num_faces, faces, "{label}: faces");
        }
    }
}

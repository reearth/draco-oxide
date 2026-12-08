//! Edgebreaker mesh streams whose counts the stream cannot back.
//!
//! The counts are what a hostile stream inflates, and a few bytes are enough
//! to state them, so every stream here is built by hand rather than mutated.
//! Each one is some thirty bytes long and has to come back as an error rather
//! than size an allocation from its count.

use draco_oxide::core::bit_coder::ByteWriter;
use draco_oxide::core::utils::bit_coder::leb128_write;
use draco_oxide::decode;

/// A count no stream of this size can back, small enough for a 32-bit `usize`.
const HUGE: u64 = 1 << 30;

/// The connectivity counts of an edgebreaker stream, in stream order.
struct Counts {
    vertices: u64,
    faces: u64,
    symbols: u64,
    split_symbols: u64,
}

/// One triangle: a single E symbol and its three vertices.
const ONE_FACE: Counts = Counts {
    vertices: 3,
    faces: 1,
    symbols: 1,
    split_symbols: 0,
};

/// A standard-traversal edgebreaker stream up to its topology splits: the
/// header, then the counts.
fn stream_to_splits(counts: &Counts) -> Vec<u8> {
    let mut w: Vec<u8> = Vec::new();
    for b in b"DRACO" {
        w.write_u8(*b);
    }
    w.write_u8(2);
    w.write_u8(2);
    w.write_u8(1); // triangular mesh
    w.write_u8(1); // edgebreaker
    w.write_u16(0); // flags
    w.write_u8(0); // standard traversal
    leb128_write(counts.vertices, &mut w);
    leb128_write(counts.faces, &mut w);
    w.write_u8(0); // attribute data
    leb128_write(counts.symbols, &mut w);
    leb128_write(counts.split_symbols, &mut w);
    w
}

/// A stream with the given counts, no topology splits, one byte of symbols and
/// a start-face stream: everything the decoder reads before it builds the
/// corner table.
fn stream_to_corner_table(counts: &Counts) -> Vec<u8> {
    stream_with_start_face(counts, false)
}

/// As [`stream_to_corner_table`], with the one start-face bit chosen: an
/// interior start face closes the walk with a face of its own.
fn stream_with_start_face(counts: &Counts, interior: bool) -> Vec<u8> {
    let mut w = stream_to_splits(counts);
    leb128_write(0, &mut w); // topology splits
    leb128_write(1, &mut w); // symbol bytes
    w.write_u8(0b111); // an E symbol
    w.write_u8(255); // start faces: zero probability
    leb128_write(1, &mut w);
    w.write_u8(if interior { 0 } else { 1 }); // the state the one bit decodes from
    w
}

fn rejection(bytes: &[u8]) -> String {
    match decode::decode_mesh(bytes) {
        Ok(_) => panic!("the stream must be rejected"),
        Err(err) => err.to_string(),
    }
}

#[test]
fn a_split_count_beyond_the_stream_is_rejected() {
    let mut bytes = stream_to_splits(&ONE_FACE);
    leb128_write(HUGE, &mut bytes);
    let err = rejection(&bytes);
    assert!(
        err.contains("split count exceeds the stream"),
        "unexpected error: {err}"
    );
}

#[test]
fn a_face_count_beyond_the_symbols_is_rejected() {
    let bytes = stream_to_corner_table(&Counts {
        faces: HUGE,
        ..ONE_FACE
    });
    let err = rejection(&bytes);
    assert!(
        err.contains("face count exceeds twice the symbol count"),
        "unexpected error: {err}"
    );
}

#[test]
fn two_faces_from_one_symbol_are_within_the_face_bound() {
    // An E symbol and an interior start face are two triangles glued along all
    // three edges, the most faces a symbol accounts for. The walk builds them,
    // and the stream fails only where the attribute section should start.
    let bytes = stream_with_start_face(
        &Counts {
            faces: 2,
            ..ONE_FACE
        },
        true,
    );
    let err = rejection(&bytes);
    assert!(err.contains("reader error"), "unexpected error: {err}");
}

#[test]
fn a_symbol_count_beyond_the_symbol_stream_is_rejected() {
    // Faces and symbols agree with each other, but one byte of symbols holds
    // eight of them at most.
    let bytes = stream_to_corner_table(&Counts {
        vertices: 3,
        faces: HUGE,
        symbols: HUGE,
        split_symbols: 0,
    });
    let err = rejection(&bytes);
    assert!(
        err.contains("symbol count exceeds the symbol stream"),
        "unexpected error: {err}"
    );
}

#[test]
fn a_vertex_count_beyond_the_faces_is_rejected() {
    let bytes = stream_to_corner_table(&Counts {
        vertices: HUGE,
        ..ONE_FACE
    });
    let err = rejection(&bytes);
    assert!(
        err.contains("vertex count exceeds three per face"),
        "unexpected error: {err}"
    );
}

#[test]
fn a_split_symbol_count_beyond_the_symbols_is_rejected() {
    let bytes = stream_to_corner_table(&Counts {
        split_symbols: HUGE,
        ..ONE_FACE
    });
    let err = rejection(&bytes);
    assert!(
        err.contains("split symbol count exceeds the symbol count"),
        "unexpected error: {err}"
    );
}

#[test]
fn a_symbol_stream_that_ends_before_its_last_symbol_is_rejected() {
    // Eight symbols fit the one byte only if all of them are one bit long, and
    // these are three bits each.
    let mut bytes = stream_to_splits(&Counts {
        vertices: 24,
        faces: 8,
        symbols: 8,
        split_symbols: 0,
    });
    leb128_write(0, &mut bytes); // topology splits
    leb128_write(1, &mut bytes); // symbol bytes
    bytes.write_u8(0xFF); // E symbols
    bytes.write_u8(255); // start faces
    leb128_write(1, &mut bytes);
    bytes.write_u8(1);
    let err = rejection(&bytes);
    assert!(
        err.contains("symbol stream ends before its last symbol"),
        "unexpected error: {err}"
    );
}

#[test]
fn the_same_stream_with_sound_counts_decodes_its_connectivity() {
    // With sound counts the same bytes get through the connectivity and fail
    // only where the attribute section should start, so the streams above are
    // refused for their counts and not for their framing.
    let err = rejection(&stream_to_corner_table(&ONE_FACE));
    assert!(err.contains("reader error"), "unexpected error: {err}");
}

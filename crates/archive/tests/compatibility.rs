use scidraw_archive::{digest, object, pack, unpack};
use std::{collections::BTreeMap, fs, path::Path};

const SAMPLE: &[u8] = include_bytes!("../../../resources/examples/geology.scidrawpack");

#[test]
fn original_projects_and_packs_roundtrip() {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/examples");
    for name in [
        "branch.scidraw",
        "gallery.scidraw",
        "geology.scidraw",
        "handoff.scidraw",
        "minimal.scidraw",
        "geology.scidrawpack",
        "geology-invalid.scidrawpack",
        "paper-demo.scidrawpack",
    ] {
        let bytes = fs::read(examples.join(name)).unwrap();
        let files = unpack(&bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
        let key = if name.ends_with(".scidraw") {
            "document.json"
        } else {
            "manifest.json"
        };
        object(&files[key]).unwrap();
        let repacked = pack(&files).unwrap();
        assert_eq!(repacked, pack(&files).unwrap());
        assert_eq!(unpack(&repacked).unwrap(), files);
    }
    let files = unpack(SAMPLE).unwrap();
    assert_eq!(files.len(), 5);
    let mut index = String::new();
    for (path, data) in files {
        assert_eq!(
            data,
            fs::read(examples.join("geology").join(&path)).unwrap()
        );
        index.push_str(&format!("{}  {path}\n", digest(&data)));
    }
    assert_eq!(
        digest(index.as_bytes()),
        "b8594ffbbc1487f43571c8757ef88bc5c5f82547a714f792f22e4ebf9e438352"
    );
}

#[test]
fn stored_empty_and_deflated_members() {
    let files = BTreeMap::from([
        ("document.json".to_string(), b"{}".to_vec()),
        ("styles.json".to_string(), vec![]),
        ("resources.lock.json".to_string(), b"[]".to_vec()),
        (
            "snapshots/AF002D1E-357B-4A1F.json".to_string(),
            vec![111; 100_000],
        ),
    ]);
    assert_eq!(unpack(&pack(&files).unwrap()).unwrap(), files);
    assert_eq!(
        unpack(&pack(&BTreeMap::new()).unwrap()).unwrap(),
        BTreeMap::new()
    );
}

#[test]
fn paths_limits_and_nested_archives() {
    for path in [
        "../../tmp/x",
        "/outside",
        "a\\b",
        "C:x",
        "a//file",
        "./a",
        "x/",
        "a\0b",
        "../alt",
        "a/b/c/d/e/f/g/h/i/j",
        &"x".repeat(161),
        "checksums.json",
        "CHECKSUMS.JSON",
        "中文",
        "a.",
    ] {
        assert!(
            pack(&BTreeMap::from([(path.to_string(), vec![])])).is_err(),
            "{path}"
        );
    }
    assert!(pack(&BTreeMap::from([
        ("a".to_string(), vec![]),
        ("A".to_string(), vec![])
    ]))
    .is_err());
    for content in [SAMPLE, b"PK\x05\x06", b"\x1f\x8b", b"7z\xbc\xaf\x27\x1c"] {
        assert!(pack(&BTreeMap::from([("nested".to_string(), content.to_vec())])).is_err());
    }
    assert!(pack(&BTreeMap::from([(
        "large".to_string(),
        vec![0; 8 * 1024 * 1024 + 1]
    )]))
    .is_err());
    assert!(unpack(&vec![0; 32 * 1024 * 1024 + 1]).is_err());
    let files = (0..1000).map(|n| (n.to_string(), vec![])).collect();
    assert!(pack(&files).is_err());
}

fn find(bytes: &[u8], pattern: &[u8]) -> usize {
    bytes
        .windows(pattern.len())
        .position(|w| w == pattern)
        .unwrap()
}

#[test]
fn corrupt_headers_and_bodies() {
    for len in [0, 1, 22, 32, SAMPLE.len() - 1] {
        assert!(unpack(&SAMPLE[..len]).is_err());
    }
    let central = find(SAMPLE, b"PK\x01\x02");
    for (offset, bit) in [
        (0, 1),
        (6, 1),
        (14, 1),
        (22, 1),
        (30, 1),
        (50, 1),
        (central + 8, 1),
        (central + 41, 0x20),
        (central + 45, 0xff),
        (SAMPLE.len() - 3, 0xff),
    ] {
        let mut bytes = SAMPLE.to_vec();
        bytes[offset] ^= bit;
        assert!(unpack(&bytes).is_err(), "byte {offset}");
    }
    let mut bytes = SAMPLE.to_vec();
    // Forge the same smaller decoded length in both headers.
    for offset in [22, central + 24] {
        bytes[offset] = bytes[offset].wrapping_sub(1);
    }
    assert!(unpack(&bytes).is_err());
}

#[test]
fn duplicated_paths_and_stale_checksum_map() {
    let packed = pack(&BTreeMap::from([
        ("one".to_string(), vec![]),
        ("two".to_string(), vec![]),
    ]))
    .unwrap();
    for alias in [b"one", b"ONE", b"../", b"xxx"] {
        let mut bytes = packed.clone();
        let first = find(&bytes, b"two");
        let last = bytes.windows(3).rposition(|v| v == b"two").unwrap();
        for offset in [first, last] {
            bytes[offset..offset + 3].copy_from_slice(alias);
        }
        let message = unpack(&bytes).unwrap_err();
        if alias == b"xxx" {
            assert!(message.contains("checksums"));
        }
    }
}

#[test]
fn valid_crc_does_not_replace_sha256() {
    let mut bytes = pack(&BTreeMap::from([("a".to_string(), vec![0x33])])).unwrap();
    let central = find(&bytes, b"PK\x01\x02");
    bytes[31] = 0x44;
    let checksum = crc32fast::hash(&[0x44]).to_le_bytes();
    for at in [14, central + 16] {
        bytes[at..at + 4].copy_from_slice(&checksum);
    }
    assert!(unpack(&bytes).unwrap_err().contains("SHA-256"));
}

#[test]
fn strict_json_decodes_keys_before_duplicate_check() {
    let example = object(include_bytes!("../../../resources/examples/document.json")).unwrap();
    assert_eq!(example["documentId"], "doc-7");
    assert_eq!(example["title"], "采样区间示意");
    let ok = br#"{"a":[{"b":1},{"b":2}],"quoted":"\"x\":\"x\""}"#;
    assert!(object(ok).is_ok());
    for bad in [
        r#"{"revision":41,"revision":42}"#,
        r#"{"doc":{"title":"abc","tit\u006ce":"abc"}}"#,
        r#"{"a":"broken}"#,
        "[]",
        "null",
        "{",
        r#"{"x":0}{}"#,
    ] {
        assert!(object(bad.as_bytes()).is_err(), "{bad}");
    }
    let nested = |n| format!("{{\"x\":{}{}}}", "[".repeat(n), "]".repeat(n));
    assert!(object(nested(19).as_bytes()).is_ok());
    assert!(object(nested(20).as_bytes()).is_err());
    let long_key = format!("{{\"{}\":1}}", "a".repeat(2047));
    assert!(object(long_key.as_bytes()).is_err());
    assert!(object(&[0xfe, 0xff, 0x00, 0x7b, 0x00, 0x7d]).is_err());
}

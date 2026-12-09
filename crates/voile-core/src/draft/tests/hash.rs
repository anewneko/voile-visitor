use crate::draft::ContentHash;

#[test]
fn hash_is_sha256_of_the_bytes() {
    assert_eq!(
        ContentHash::of("abc").to_hex(),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn line_endings_change_the_hash() {
    assert_ne!(ContentHash::of("a\nb\n"), ContentHash::of("a\r\nb\r\n"));
    assert_ne!(ContentHash::of("a"), ContentHash::of("\u{feff}a"));
}

#[test]
fn hex_round_trips_and_rejects_bad_input() {
    let hash = ContentHash::of("中文");
    assert_eq!(ContentHash::from_hex(&hash.to_hex()), Some(hash));
    assert_eq!(ContentHash::from_hex("abc"), None);
    assert_eq!(ContentHash::from_hex(&"g".repeat(64)), None);
    assert_eq!(ContentHash::from_hex(&format!("+{}", "0".repeat(63))), None);
    assert_eq!(
        ContentHash::from_hex(&format!("{}a", "中".repeat(21))),
        None
    );
}

#[test]
fn hash_serializes_as_a_hex_string() {
    let hash = ContentHash::of("x");
    let json = serde_json::to_string(&hash).unwrap();
    assert_eq!(json, format!("\"{}\"", hash.to_hex()));
    assert_eq!(serde_json::from_str::<ContentHash>(&json).unwrap(), hash);
    assert!(serde_json::from_str::<ContentHash>("\"zz\"").is_err());
}

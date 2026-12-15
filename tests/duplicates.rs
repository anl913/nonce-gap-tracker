use nonces::{parse_jsonl, track};

const LOG: &str = r#"{"address":"0xabc","nonce":1}
{"address":"0xabc","nonce":1}
{"address":"0xabc","nonce":3}
"#;

#[test]
fn repeated_nonce_is_reported_once() {
    let records = parse_jsonl(LOG).expect("log parses");
    let report = track(&records, "0xabc");
    assert_eq!(report.duplicates, vec![1]);
    assert_eq!(report.gaps, vec![2]);
    assert!(!report.is_contiguous());
}

#[test]
fn duplicate_does_not_change_the_range() {
    let records = parse_jsonl(LOG).expect("log parses");
    let report = track(&records, "0xabc");
    assert_eq!(report.lowest, Some(1));
    assert_eq!(report.highest, Some(3));
    assert_eq!(report.observed, 3);
}

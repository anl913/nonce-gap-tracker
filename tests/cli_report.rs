use nonces::{parse_jsonl, track};

const SAMPLE: &str = r#"{"address":"0xabc","nonce":4}
{"address":"0xabc","nonce":5}
{"address":"0xabc","nonce":8}
"#;

#[test]
fn range_and_gaps_match_readme_example() {
    let records = parse_jsonl(SAMPLE).expect("sample parses");
    let report = track(&records, "0xabc");
    assert_eq!(report.lowest, Some(4));
    assert_eq!(report.highest, Some(8));
    assert_eq!(report.gaps, vec![6, 7]);
    assert!(report.duplicates.is_empty());
    assert_eq!(report.out_of_order, 0);
}

#[test]
fn address_match_ignores_case() {
    let records = parse_jsonl(SAMPLE).expect("sample parses");
    let report = track(&records, "0xABC");
    assert_eq!(report.observed, 3);
    assert_eq!(report.address, "0xABC");
}

#[test]
fn unknown_address_yields_empty_report() {
    let records = parse_jsonl(SAMPLE).expect("sample parses");
    let report = track(&records, "0x999");
    assert_eq!(report.observed, 0);
    assert_eq!(report.lowest, None);
    assert!(report.is_contiguous());
}

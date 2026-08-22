//! Sequential nonce tracking for EVM-style accounts.
//!
//! The crate reads newline-delimited JSON transaction records and reports the
//! nonces missing between the lowest and highest value observed for one
//! address. Only the standard library is used, so the reader is a small
//! purpose-built scanner instead of a general JSON parser.

use std::collections::BTreeMap;
use std::fmt;

/// Upper bound on the nonce window that is scanned for gaps.
pub const MAX_SCAN: u64 = 1_000_000;

/// A transaction record extracted from a single JSONL line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TxRecord {
    pub address: String,
    pub nonce: u64,
}

/// Problem found while reading a log line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    MissingField(&'static str),
    BadNonce(String),
    BadLine(usize),
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseError::MissingField(name) => write!(f, "missing field `{}`", name),
            ParseError::BadNonce(raw) => write!(f, "nonce is not a number: {}", raw),
            ParseError::BadLine(number) => write!(f, "line {} is not a JSON object", number),
        }
    }
}

impl std::error::Error for ParseError {}

/// Aggregate view of the nonce sequence seen for one address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NonceReport {
    pub address: String,
    pub observed: usize,
    pub lowest: Option<u64>,
    pub highest: Option<u64>,
    pub gaps: Vec<u64>,
    pub duplicates: Vec<u64>,
    pub out_of_order: usize,
}

impl NonceReport {
    /// True when every nonce in the window appears exactly once.
    pub fn is_contiguous(&self) -> bool {
        self.gaps.is_empty() && self.duplicates.is_empty()
    }
}

fn field_start(line: &str, key: &str) -> Option<usize> {
    let needle = format!("\"{}\"", key);
    let at = line.find(&needle)?;
    let rest = &line[at + needle.len()..];
    let colon = rest.find(':')?;
    Some(at + needle.len() + colon + 1)
}

fn string_field(line: &str, key: &str) -> Option<String> {
    let rest = line[field_start(line, key)?..].trim_start();
    let body = rest.strip_prefix('"')?;
    let end = body.find('"')?;
    Some(body[..end].to_string())
}

fn nonce_field(line: &str, key: &str) -> Option<Result<u64, String>> {
    let rest = line[field_start(line, key)?..].trim_start();
    let raw = if let Some(body) = rest.strip_prefix('"') {
        let end = body.find('"')?;
        body[..end].to_string()
    } else {
        rest.chars().take_while(|c| c.is_ascii_digit()).collect()
    };
    if raw.is_empty() {
        return Some(Err(rest.chars().take(12).collect()));
    }
    Some(raw.parse::<u64>().map_err(|_| raw))
}

/// Extract the address and nonce from one JSON object.
pub fn parse_record(line: &str) -> Result<TxRecord, ParseError> {
    let trimmed = line.trim();
    let address = string_field(trimmed, "address")
        .or_else(|| string_field(trimmed, "from"))
        .ok_or(ParseError::MissingField("address"))?;
    let nonce = match nonce_field(trimmed, "nonce") {
        Some(Ok(value)) => value,
        Some(Err(raw)) => return Err(ParseError::BadNonce(raw)),
        None => return Err(ParseError::MissingField("nonce")),
    };
    Ok(TxRecord { address, nonce })
}

/// Parse a whole JSONL document, skipping blank lines.
pub fn parse_jsonl(text: &str) -> Result<Vec<TxRecord>, ParseError> {
    let mut records = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if !trimmed.starts_with('{') {
            return Err(ParseError::BadLine(index + 1));
        }
        records.push(parse_record(trimmed)?);
    }
    Ok(records)
}

/// Build a report for `address` from the records in log order.
pub fn track(records: &[TxRecord], address: &str) -> NonceReport {
    let mut counts: BTreeMap<u64, usize> = BTreeMap::new();
    let mut observed = 0usize;
    let mut out_of_order = 0usize;
    let mut previous: Option<u64> = None;
    for record in records {
        if !record.address.eq_ignore_ascii_case(address) {
            continue;
        }
        observed += 1;
        *counts.entry(record.nonce).or_insert(0) += 1;
        if previous.map_or(false, |prev| record.nonce <= prev) {
            out_of_order += 1;
        }
        previous = Some(record.nonce);
    }
    let lowest = counts.keys().next().copied();
    let highest = counts.keys().next_back().copied();
    let mut gaps = Vec::new();
    let mut duplicates = Vec::new();
    if let (Some(low), Some(high)) = (lowest, highest) {
        let limit = high.min(low.saturating_add(MAX_SCAN));
        for nonce in low..=limit {
            match counts.get(&nonce) {
                None => gaps.push(nonce),
                Some(count) if *count > 1 => duplicates.push(nonce),
                Some(_) => {}
            }
        }
    }
    NonceReport {
        address: address.to_string(),
        observed,
        lowest,
        highest,
        gaps,
        duplicates,
        out_of_order,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOG: &str = r#"{"address":"0xabc","nonce":4}
{"address":"0xabc","nonce":5}
{"address":"0xabc","nonce":8}
{"address":"0xdef","nonce":9}
"#;

    #[test]
    fn reads_address_and_nonce() {
        let record = parse_record(r#"{"from":"0xabc","nonce":7}"#).unwrap();
        assert_eq!(record, TxRecord { address: "0xabc".to_string(), nonce: 7 });
    }

    #[test]
    fn skips_blank_lines() {
        let records = parse_jsonl("\n{\"address\":\"0xabc\",\"nonce\":1}\n\n").unwrap();
        assert_eq!(records.len(), 1);
    }

    #[test]
    fn rejects_bad_nonce() {
        let err = parse_jsonl(r#"{"address":"0xabc","nonce":"x"}"#).unwrap_err();
        assert_eq!(err, ParseError::BadNonce("x".to_string()));
    }

    #[test]
    fn reports_gaps_for_one_address() {
        let records = parse_jsonl(LOG).unwrap();
        let report = track(&records, "0xabc");
        assert_eq!(report.observed, 3);
        assert_eq!(report.gaps, vec![6, 7]);
        assert!(!report.is_contiguous());
    }

    #[test]
    fn ignores_other_addresses() {
        let records = parse_jsonl(LOG).unwrap();
        let report = track(&records, "0xDEF");
        assert_eq!(report.observed, 1);
        assert_eq!(report.lowest, Some(9));
        assert!(report.is_contiguous());
    }

    #[test]
    fn counts_out_of_order_entries() {
        let text = r#"{"address":"0xabc","nonce":3}
{"address":"0xabc","nonce":2}
"#;
        let records = parse_jsonl(text).unwrap();
        let report = track(&records, "0xabc");
        assert_eq!(report.out_of_order, 1);
        assert!(report.gaps.is_empty());
    }
}

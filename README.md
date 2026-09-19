# nonce-gap-tracker

`nonce-gap-tracker` reads a newline-delimited JSON transaction log and reports the
account nonces missing between the lowest and highest value observed for one
address. It is a single Rust binary with no third-party dependencies, which
makes it easy to drop into a signing pipeline or a git hook that checks a log
before a batch of transactions is broadcast.

## Quick start

cargo run -- txs.jsonl --address 0xabc

Input (`txs.jsonl`):

    {"address":"0xabc","nonce":4}
    {"address":"0xabc","nonce":5}
    {"address":"0xabc","nonce":8}
    {"address":"0xdef","nonce":9}

Output:

    address 0xabc
    observed 3 transactions, nonce range 4..=8
    gaps 6, 7
    duplicates none
    out-of-order 0

Exit status is `0` when the window is contiguous, `1` when gaps or duplicates
exist, and `2` for usage errors or unreadable logs.

## Options

| Flag | Meaning |
| --- | --- |
| `<log>` | Path to the JSONL file, positional and required |
| `--address <hex>` | Account to inspect, matched case-insensitively |
| `--json` | Print the report as one JSON object |
| `--help` | Print usage and exit with status 2 |

## How it works

The scanner looks for the `address` (or `from`) key and the `nonce` key on each
line and ignores every other field. Nonces are collected into a sorted map, so
the report never depends on the order the log was written in. A `MAX_SCAN`
window of one million nonces bounds the work done for very sparse sequences.

Blank lines are skipped; a line that is not a JSON object aborts the run with
the offending line number.

## Output format

The `--json` form is stable and intended for scripts:

    {"address":"0xabc","observed":3,"lowest":4,"highest":8,"gaps":[6,7],"duplicates":[],"out_of_order":0}

`lowest` and `highest` are `null` when no record matches the address.

## Development

    cargo test
    cargo check --all-targets

Unit tests live next to the parser in `src/lib.rs`; `tests/cli_report.rs`
exercises the public report API against the sample above.

## Limits and license

Only one address is inspected per invocation, and gaps are computed inside the
observed window rather than from nonce zero. Released under the MIT license.

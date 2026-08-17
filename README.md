# nonce-gap-tracker

Track sequential account nonces from a JSONL transaction log and flag gaps.

## Quick start

cargo run -- txs.jsonl --address 0xabc

Each line of the log needs an `address` (or `from`) field and a `nonce`
field. Blank lines are skipped and every other field is ignored.

Exit status is `0` for a contiguous window, `1` for gaps or duplicates, and
`2` for usage errors.

## Development

cargo test

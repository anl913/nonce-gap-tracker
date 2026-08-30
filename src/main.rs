use std::process::ExitCode;

use nonces::{parse_jsonl, track, NonceReport};

const USAGE: &str = "usage: nonces <log.jsonl> --address <hex> [--json]";

struct Options {
    log: String,
    address: String,
    json: bool,
}

fn parse_args(args: &[String]) -> Result<Options, String> {
    let mut log: Option<String> = None;
    let mut address: Option<String> = None;
    let mut json = false;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--address" => {
                index += 1;
                let value = args.get(index).ok_or("--address needs a value")?;
                address = Some(value.clone());
            }
            "--json" => json = true,
            "--help" | "-h" => return Err("help requested".to_string()),
            flag if flag.starts_with("--") => return Err(format!("unknown flag {}", flag)),
            path => {
                if log.is_some() {
                    return Err("only one log path is accepted".to_string());
                }
                log = Some(path.to_string());
            }
        }
        index += 1;
    }
    Ok(Options {
        log: log.ok_or("missing log path")?,
        address: address.ok_or("missing --address")?,
        json,
    })
}

fn join(values: &[u64]) -> String {
    if values.is_empty() {
        return "none".to_string();
    }
    values.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(", ")
}

fn render_text(report: &NonceReport) -> String {
    let range = match (report.lowest, report.highest) {
        (Some(low), Some(high)) => format!("nonce range {}..={}", low, high),
        _ => "empty range".to_string(),
    };
    format!(
        "address {}\nobserved {} transactions, {}\ngaps {}\nduplicates {}\nout-of-order {}\n",
        report.address,
        report.observed,
        range,
        join(&report.gaps),
        join(&report.duplicates),
        report.out_of_order
    )
}

fn number(value: Option<u64>) -> String {
    value.map(|v| v.to_string()).unwrap_or_else(|| "null".to_string())
}

fn render_json(report: &NonceReport) -> String {
    let gaps = report.gaps.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",");
    let duplicates = report.duplicates.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",");
    format!(
        "{{\"address\":\"{}\",\"observed\":{},\"lowest\":{},\"highest\":{},\"gaps\":[{}],\"duplicates\":[{}],\"out_of_order\":{}}}",
        report.address,
        report.observed,
        number(report.lowest),
        number(report.highest),
        gaps,
        duplicates,
        report.out_of_order
    )
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let options = match parse_args(&args) {
        Ok(options) => options,
        Err(message) => {
            eprintln!("{}", message);
            eprintln!("{}", USAGE);
            return ExitCode::from(2);
        }
    };
    let text = match std::fs::read_to_string(&options.log) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("cannot read {}: {}", options.log, error);
            return ExitCode::from(2);
        }
    };
    let records = match parse_jsonl(&text) {
        Ok(records) => records,
        Err(error) => {
            eprintln!("parse error: {}", error);
            return ExitCode::from(2);
        }
    };
    let report = track(&records, &options.address);
    if options.json {
        println!("{}", render_json(&report));
    } else {
        print!("{}", render_text(&report));
    }
    if report.is_contiguous() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

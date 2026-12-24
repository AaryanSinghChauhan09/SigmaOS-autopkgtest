//! CLI entrypoint for `sigmaos-autopkgtest`.

#![forbid(unsafe_code)]

use sigmaos_autopkgtest_lib::{
    dep8_exit_code, evaluate_stanza, parse_control, StanzaAction, TestbedCaps,
};
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

fn print_help() {
    println!(
        "sigmaos-autopkgtest 0.1.0 — DEP-8 test control parser and planner\n\
         Usage: sigmaos-autopkgtest [--control FILE] [--arch ARCH] [--root] [--container] [--json]"
    );
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "-h" || a == "--help") {
        print_help();
        return ExitCode::SUCCESS;
    }

    let mut control = PathBuf::from("debian/tests/control");
    let mut arch = "amd64".to_string();
    let mut has_root = false;
    let mut has_isolation_container = false;
    let mut json = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--control" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    control = PathBuf::from(v);
                }
            }
            "--arch" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    arch = v.clone();
                }
            }
            "--root" => has_root = true,
            "--container" => has_isolation_container = true,
            "--json" => json = true,
            other => {
                eprintln!("error: unknown flag '{other}'");
                return ExitCode::from(12);
            }
        }
        i += 1;
    }

    let content = match fs::read_to_string(&control) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("error reading {}: {e}", control.display());
            return ExitCode::from(8);
        }
    };

    let stanzas = match parse_control(&content) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error parsing {}: {e}", control.display());
            return ExitCode::from(12);
        }
    };

    let caps = TestbedCaps {
        arch,
        has_root,
        has_isolation_container,
        has_internet: false,
    };
    let actions: Vec<StanzaAction> = stanzas.iter().map(|s| evaluate_stanza(s, &caps)).collect();
    let code = dep8_exit_code(&actions);
    let ran = actions
        .iter()
        .filter(|a| matches!(a, StanzaAction::Run))
        .count();
    let skipped = actions.len() - ran;

    if json {
        println!(
            "{{\"stanzas\":{},\"run\":{},\"skipped\":{},\"exit_code\":{}}}",
            stanzas.len(),
            ran,
            skipped,
            code
        );
    } else {
        println!(
            "stanzas={} run={} skipped={} exit_code={}",
            stanzas.len(),
            ran,
            skipped,
            code
        );
    }
    ExitCode::from(code)
}

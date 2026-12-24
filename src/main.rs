//! CLI entrypoint for `sigmaos-autopkgtest`.

#![forbid(unsafe_code)]

use sigmaos_autopkgtest_lib::{
    dep8_exit_code, evaluate_stanza, execute_stanzas, parse_control, StanzaAction, TestResult,
    TestbedCaps,
};
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

fn print_help() {
    println!(
        "sigmaos-autopkgtest 0.1.0 — DEP-8 test control parser and planner\n\
         Usage: sigmaos-autopkgtest [--control FILE] [--arch ARCH] [--root] [--container] \
         \x20       [--execute] [--tests-dir DIR] [--json]"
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
    let mut execute = false;
    let mut tests_dir = PathBuf::from("debian/tests");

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
            "--execute" => execute = true,
            "--tests-dir" => {
                i += 1;
                match args.get(i) {
                    Some(v) => tests_dir = PathBuf::from(v),
                    None => {
                        eprintln!("error: --tests-dir requires a directory");
                        return ExitCode::from(12);
                    }
                }
            }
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
    if execute {
        let runs = execute_stanzas(&stanzas, &caps, &tests_dir, |cmd| {
            let status = std::process::Command::new("sh")
                .arg("-c")
                .arg(cmd)
                .status()
                .map_err(|e| format!("spawn failed: {e}"))?;
            if status.success() {
                Ok(())
            } else {
                Err(format!("exit {}", status.code().unwrap_or(-1)))
            }
        });
        let mut failed = 0usize;
        for r in &runs {
            match &r.result {
                TestResult::Pass => println!("PASS stanza {} {}", r.stanza, r.name),
                TestResult::Fail(e) => {
                    failed += 1;
                    println!("FAIL stanza {} {} ({e})", r.stanza, r.name);
                }
            }
        }
        let code = if failed > 0 { 1 } else { 0 };
        println!(
            "executed={} failed={} exit_code={}",
            runs.len(),
            failed,
            code
        );
        return ExitCode::from(code);
    }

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

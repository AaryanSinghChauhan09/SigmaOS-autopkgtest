//! CLI entrypoint for `sigmaos-autopkgtest`.

#![forbid(unsafe_code)]

use sigmaos_autopkgtest_lib::{
    dep8_exit_code, evaluate_stanza, execute_stanzas, execution_exit_code, parse_control,
    StanzaAction, TestResult, TestbedCaps,
};
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

fn print_help() {
    println!(
        "sigmaos-autopkgtest 0.1.0 — DEP-8 test control parser and runner\n\
         Usage: sigmaos-autopkgtest [--control FILE] [--arch ARCH] [--root] [--container] \
         \x20       [--execute] [--tests-dir DIR] [--output-dir DIR] [--json]"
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
    let mut output_dir: Option<PathBuf> = None;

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
            "--output-dir" => {
                i += 1;
                match args.get(i) {
                    Some(v) => output_dir = Some(PathBuf::from(v)),
                    None => {
                        eprintln!("error: --output-dir requires a directory");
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

    let actions: Vec<StanzaAction> = stanzas.iter().map(|s| evaluate_stanza(s, &caps)).collect();
    let skipped_stanzas = actions
        .iter()
        .filter(|a| matches!(a, StanzaAction::Skip(_)))
        .count();

    if execute {
        let artifacts_dir = output_dir
            .unwrap_or_else(|| std::env::temp_dir().join("sigmaos-autopkgtest-artifacts"));
        let tmp_dir = std::env::temp_dir().join("sigmaos-autopkgtest-tmp");
        let _ = fs::create_dir_all(&artifacts_dir);
        let _ = fs::create_dir_all(&tmp_dir);

        let runs = execute_stanzas(&stanzas, &caps, &tests_dir, |cmd| {
            let status = std::process::Command::new("sh")
                .arg("-c")
                .arg(cmd)
                .env("AUTOPKGTEST_TMP", &tmp_dir)
                .env("AUTOPKGTEST_ARTIFACTS", &artifacts_dir)
                .status()
                .map_err(|e| format!("spawn failed: {e}"))?;
            if status.success() {
                Ok(())
            } else {
                Err(format!("exit {}", status.code().unwrap_or(-1)))
            }
        });
        let mut passed = 0usize;
        let mut failed = 0usize;
        let mut skipped = 0usize;
        for r in &runs {
            match &r.result {
                TestResult::Pass => {
                    passed += 1;
                    if !json {
                        println!("PASS stanza {} {}", r.stanza, r.name);
                    }
                }
                TestResult::Skipped => {
                    skipped += 1;
                    if !json {
                        println!("SKIP stanza {} {} (exit 77)", r.stanza, r.name);
                    }
                }
                TestResult::FlakyFail(e) => {
                    skipped += 1;
                    if !json {
                        println!("FLAKY stanza {} {} ({e})", r.stanza, r.name);
                    }
                }
                TestResult::Fail(e) => {
                    failed += 1;
                    if !json {
                        println!("FAIL stanza {} {} ({e})", r.stanza, r.name);
                    }
                }
            }
        }
        let code = execution_exit_code(&runs, skipped_stanzas);
        if json {
            println!(
                "{{\"executed\":{},\"passed\":{},\"skipped\":{},\"failed\":{},\"exit_code\":{}}}",
                runs.len(),
                passed,
                skipped,
                failed,
                code
            );
        } else {
            println!(
                "executed={} passed={} skipped={} failed={} exit_code={}",
                runs.len(),
                passed,
                skipped,
                failed,
                code
            );
        }
        return ExitCode::from(code);
    }

    let code = dep8_exit_code(&actions);
    let ran = actions.len() - skipped_stanzas;

    if json {
        println!(
            "{{\"stanzas\":{},\"run\":{},\"skipped\":{},\"exit_code\":{}}}",
            stanzas.len(),
            ran,
            skipped_stanzas,
            code
        );
    } else {
        println!(
            "stanzas={} run={} skipped={} exit_code={}",
            stanzas.len(),
            ran,
            skipped_stanzas,
            code
        );
    }

    ExitCode::from(code)
}

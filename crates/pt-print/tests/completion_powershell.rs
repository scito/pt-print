// SPDX-License-Identifier: GPL-3.0-only
//! Shell completion in PowerShell end to end (FR-EXT-12, Q-239): the line of the README with the
//! real program, on Windows also in Windows PowerShell 5.1. A missing PowerShell is skipped, unless
//! `PT_PRINT_TEST_SHELLS` is set, as in CI.

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::path::Path;
use std::process::Command;

/// The line for the profile.
const LINE: &str = "$env:COMPLETE = 'powershell'; pt-print | Out-String | Invoke-Expression; \
                    $env:COMPLETE = $null";

const SHELLS: &[&str] = if cfg!(windows) {
    &["pwsh", "powershell"]
} else {
    &["pwsh"]
};

/// `Complete` adds the suggestions for a line with the cursor at its end, or at `$at`, as a line of
/// the result. That goes to a file, as the encoding of stdout depends on the console.
const FUNCTIONS: &str = r#"
$ErrorActionPreference = 'Stop'
$result = [Collections.Generic.List[string]]::new()
function Complete($line, $at = $line.Length) {
    $found = TabExpansion2 -inputScript $line -cursorColumn $at
    $replaced = $line.Substring($found.ReplacementIndex, $found.ReplacementLength)
    $texts = @($found.CompletionMatches | ForEach-Object { $_.CompletionText }) -join '|'
    $result.Add("$replaced => $texts")
}
"#;

/// Runs `script` in every PowerShell and checks the lines of its result.
fn check(script: &str, expected: &[&str]) {
    for shell in SHELLS {
        let directory = tempfile::tempdir().unwrap();
        for file in [
            "label.png",
            "my label.png",
            "it's.png",
            "grün.png",
            "note.txt",
        ] {
            std::fs::write(directory.path().join(file), "").unwrap();
        }
        let file = directory.path().join("test.ps1");
        let save = "[IO.File]::WriteAllLines((Join-Path $PWD.Path 'result.out'), $result)";
        std::fs::write(&file, format!("{LINE}\n{FUNCTIONS}\n{script}\n{save}\n")).unwrap();

        let built = Path::new(env!("CARGO_BIN_EXE_pt-print")).parent().unwrap();
        let mut path = vec![built.to_owned()];
        path.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap()));
        let output = Command::new(shell)
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
            ])
            .arg("-File")
            .arg(&file)
            .current_dir(directory.path())
            .env("PATH", std::env::join_paths(path).unwrap())
            .env("POWERSHELL_TELEMETRY_OPTOUT", "1")
            // one version cannot load the modules of the other
            .env_remove("PSModulePath")
            .env_remove("COMPLETE")
            .output();
        let output = match output {
            Ok(output) => output,
            Err(error) => {
                assert!(
                    std::env::var_os("PT_PRINT_TEST_SHELLS").is_none(),
                    "{shell}: {error}"
                );
                continue;
            }
        };
        let errors = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{shell}: {errors}");
        assert_eq!(errors, "", "{shell}");
        let result = std::fs::read_to_string(directory.path().join("result.out")).unwrap();
        let result: Vec<&str> = result.lines().collect();
        assert_eq!(result, expected, "{shell}");
    }
}

#[test]
fn fr_ext_12_powershell_line_of_the_readme() {
    let readme = include_str!("../../../README.md");
    assert!(readme.contains(LINE));
}

#[test]
fn fr_ext_12_powershell_options_and_values() {
    check(
        "Complete 'pt-print --ali'
         Complete 'pt-print --align '
         Complete 'pt-print --frame=dou'
         Complete 'pt-print \"a b\" \"\" --ali'
         Complete 'Get-Date; pt-print --ali foo' 24
         Complete 'pt-print --symbol-fonts auto,aut'",
        &[
            "--ali => --align",
            " => left|center|right",
            "--frame=dou => --frame=double",
            "--ali => --align",
            "--ali => --align",
            "aut => auto",
        ],
    );
}

#[test]
fn fr_ext_12_powershell_quotes() {
    check(
        r#"Complete 'pt-print -i my'
           Complete 'pt-print -i "my l'
           Complete "pt-print -i 'my l"
           Complete 'pt-print -i it'
           Complete 'pt-print -i gr'
           Complete 'pt-print --image=my'"#,
        &[
            "my => 'my label.png'",
            "\"my l => \"my label.png\"",
            "'my l => 'my label.png'",
            "it => 'it''s.png'",
            "gr => grün.png",
            "--image=my => '--image=my label.png'",
        ],
    );
}

/// A Tab runs nothing of the command line and leaves the session as it was.
#[test]
fn fr_ext_12_powershell_without_side_effects() {
    check(
        "$global:LASTEXITCODE = 7
         $encoding = [Console]::OutputEncoding.WebName
         Complete 'pt-print (Set-Content run.txt x) --ali'
         Complete 'pt-print \"$(Set-Content run.txt x)\" --ali'
         Complete 'pt-print --font \"no such font'
         $result.Add(\"$(Test-Path run.txt) $LASTEXITCODE\")
         $result.Add(\"$(Test-Path Env:COMPLETE) $(Test-Path Env:_PT_PRINT_WORDS)\")
         $result.Add([Console]::OutputEncoding.WebName -eq $encoding)
         $env:COMPLETE = '0'
         Complete 'pt-print --ali'
         $result.Add($env:COMPLETE)
         Set-StrictMode -Version Latest
         Complete 'pt-print --ali'",
        &[
            "--ali => --align",
            "--ali => --align",
            "\"no such font => ",
            "False 7",
            "False False",
            "True",
            "--ali => --align",
            "0",
            "--ali => --align",
        ],
    );
}

//! Runs the script inside `.github/workflows/rerun-unacquired.yml` against a fake `gh`.
//!
//! ADEV-1346: on core#313 GitHub gave the macOS job no machine twice, and the second time this
//! workflow answered "no unacquired job". The job carries two annotations; `gh … | grep -q`
//! stopped reading at the first, `gh` died writing the second, and `pipefail` turned the match
//! into a miss. The fake pauses between the two lines, so that timing happens every time.
#![cfg(unix)]

use std::process::Command;

const WORKFLOW: &str = include_str!("../../../.github/workflows/rerun-unacquired.yml");

const NOT_ACQUIRED: &str =
    "The job was not acquired by Runner of type hosted even after multiple attempts";
const CAPACITY: &str =
    "Due to capacity constraints, jobs targeting macOS arm64 runners may experience longer queue times.";

/// The body of the workflow's one `run: |` block.
fn script() -> String {
    let (_, body) = WORKFLOW
        .split_once("run: |\n")
        .expect("the workflow has a run block");
    body.lines()
        .map(|line| line.strip_prefix("          ").unwrap_or(line))
        .collect::<Vec<_>>()
        .join("\n")
}

/// What the workflow prints for one cancelled, step-less job with these annotations.
fn run(attempt: &str, annotations: [&str; 2]) -> String {
    let fake_gh = r#"
gh() {
  case "$*" in
    *"/jobs "*) echo 42 ;;
    *"/check-runs/42/annotations "*) echo "$NOTE_1"; sleep 0.5; echo "$NOTE_2" ;;
    "run rerun "*) echo "RERUN $*" ;;
    *) echo "unexpected: gh $*" >&2; return 1 ;;
  esac
}
"#;
    let output = Command::new("bash")
        .arg("-c")
        .arg(format!("{fake_gh}\n{}", script()))
        .env("REPO", "owner/repo")
        .env("RUN_ID", "7")
        .env("ATTEMPT", attempt)
        .env("NOTE_1", annotations[0])
        .env("NOTE_2", annotations[1])
        .output()
        .expect("bash runs");
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    assert!(
        output.status.success(),
        "the script failed: {stdout}{}",
        String::from_utf8_lossy(&output.stderr)
    );
    stdout
}

#[test]
fn adev_1346_a_job_with_no_machine_is_rerun_when_more_annotations_follow() {
    for attempt in ["1", "2", "3"] {
        let printed = run(attempt, [NOT_ACQUIRED, CAPACITY]);
        assert!(
            printed.contains("RERUN run rerun 7 --repo owner/repo --failed"),
            "attempt {attempt} was not re-run: {printed}"
        );
    }
}

#[test]
fn adev_1346_a_cancelled_job_without_the_annotation_is_left_alone() {
    let printed = run("1", [CAPACITY, "The run was canceled by a newer one."]);
    assert!(!printed.contains("RERUN"), "{printed}");
}

#[test]
fn adev_1346_the_fourth_attempt_is_the_last() {
    let printed = run("4", [NOT_ACQUIRED, CAPACITY]);
    assert!(!printed.contains("RERUN"), "{printed}");
}

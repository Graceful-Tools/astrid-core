//! Records in this repository which core revision each Windows release shipped (task ADEV-1545).
//!
//! `windows-prod` is the core commit the newest published Windows release was built from, and every
//! release leaves a tag, `windows-v<version>-<YYYYMMDD-HHMMSS>-<sha7>`. The shape is astrid-web's
//! `docs/specs/PROD_POINTERS_FOR_DEPENDENCIES.md`; the stamp is the release's own publish time.
//!
//! astrid-windows cannot push here without a key it does not hold, so this repository reads the
//! public releases and moves its own refs. The scheduled workflow only fetches the inputs.
//!
//! The refs are the only state, so a run that fails halfway is finished by the next one.

use std::path::Path;
use std::process::{Command, ExitCode};

use super::{cargo_core_revision, git, on_main};

const BRANCH: &str = "refs/heads/windows-prod";
const MANIFEST: &str = "crates/astrid-ffi/Cargo.toml";

/// A published release: its tag in astrid-windows and when it was published.
#[derive(Debug, PartialEq)]
struct Release {
    tag: String,
    published_at: String,
}

impl Release {
    /// `windows-v1.4.2-`, whether the release is tagged `1.4.2`, `v1.4.2` or `windows-v1.4.2`.
    fn tag_prefix(&self) -> String {
        let version = self.tag.strip_prefix("windows-").unwrap_or(&self.tag);
        format!("windows-v{}-", version.strip_prefix('v').unwrap_or(version))
    }

    /// `2026-12-30T13:43:57Z` as `20261230-134357`.
    fn stamp(&self) -> String {
        let digits: String = self
            .published_at
            .chars()
            .filter(char::is_ascii_digit)
            .take(14)
            .collect();
        let (day, time) = digits.split_at(digits.len().min(8));
        format!("{day}-{time}")
    }
}

/// `record-windows-releases <astrid-windows checkout> <releases.json>`, the JSON being what
/// `gh api --paginate repos/Graceful-Tools/astrid-windows/releases` prints.
pub fn run(root: &Path, args: &[String]) -> ExitCode {
    let [windows, releases] = args else {
        eprintln!("usage: cargo xtask record-windows-releases <astrid-windows> <releases.json>");
        return ExitCode::FAILURE;
    };
    let result = std::fs::read_to_string(releases)
        .map_err(|err| format!("cannot read {releases}: {err}"))
        .and_then(|json| published(&json))
        .and_then(|releases| record(root, Path::new(windows), &releases));
    match result {
        Ok(lines) => {
            for line in lines {
                println!("{line}");
            }
            ExitCode::SUCCESS
        }
        Err(why) => {
            println!("::error title=Windows release not recorded::{why}");
            ExitCode::FAILURE
        }
    }
}

/// The published releases in `json`, oldest first. Drafts and prereleases are not live.
fn published(json: &str) -> Result<Vec<Release>, String> {
    let mut releases = Vec::new();
    for page in serde_json::Deserializer::from_str(json).into_iter::<serde_json::Value>() {
        let page = page.map_err(|err| format!("the release list is not JSON: {err}"))?;
        let page = page.as_array().ok_or("the release list is not an array")?;
        for release in page {
            if release["draft"] == true || release["prerelease"] == true {
                continue;
            }
            let field = |name: &str| {
                release[name]
                    .as_str()
                    .map(str::to_string)
                    .ok_or_else(|| format!("a published release has no {name}"))
            };
            releases.push(Release {
                tag: field("tag_name")?,
                published_at: field("published_at")?,
            });
        }
    }
    // GitHub's timestamps are all `YYYY-MM-DDTHH:MM:SSZ`, so they sort as text.
    releases.sort_by(|a, b| a.published_at.cmp(&b.published_at));
    Ok(releases)
}

/// Tags every release not yet recorded and points `windows-prod` at the newest one's revision.
///
/// The newest release failing to resolve fails the run before anything moves. An older one that
/// cannot be resolved only warns: it is no longer live, and nobody can change what it shipped.
fn record(root: &Path, windows: &Path, releases: &[Release]) -> Result<Vec<String>, String> {
    let nothing = |why: &str| Ok(vec![format!("Nothing to record: {why}.")]);
    let Some((newest, older)) = releases.split_last() else {
        return nothing("astrid-windows has no published release");
    };
    let live = shipped(root, windows, newest)?;

    // Asked of the remote, not of local refs: the remote is the only record there is.
    let refs = git(
        root,
        &["ls-remote", "origin", BRANCH, "refs/tags/windows-v*"],
    )
    .ok_or("cannot list this repository's refs on origin")?;
    let refs: Vec<(&str, &str)> = refs
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .collect();

    let mut said = Vec::new();
    let mut push = Vec::new();
    for release in older.iter().chain([newest]) {
        if refs.iter().any(|(_, name)| records(name, release)) {
            continue;
        }
        match shipped(root, windows, release) {
            Ok(sha) => {
                let tag = format!("{}{}-{}", release.tag_prefix(), release.stamp(), &sha[..7]);
                said.push(format!("tagged {tag}"));
                push.push(format!("{sha}:refs/tags/{tag}"));
            }
            Err(why) => said.push(format!("::warning title=Old release not recorded::{why}")),
        }
    }

    let old = refs.iter().find(|(_, name)| *name == BRANCH);
    match old.map(|(sha, _)| *sha) {
        Some(old) if old == live => {}
        Some(old) => {
            let forward = git(root, &["merge-base", "--is-ancestor", old, &live]).is_some();
            let moved = format!("windows-prod: {} -> {}", &old[..7], &live[..7]);
            said.push(if forward {
                format!("{moved} (fast-forward)")
            } else {
                format!("::warning title=windows-prod moved back::{moved} is not a fast-forward ({} is a rollback)", newest.tag)
            });
            push.push(format!("+{live}:{BRANCH}"));
        }
        None => {
            said.push(format!("windows-prod created at {}", &live[..7]));
            push.push(format!("{live}:{BRANCH}"));
        }
    }

    if push.is_empty() {
        said.push("Nothing to record: every release is already recorded.".to_string());
        return Ok(said);
    }
    push_all(root, &push)?;
    Ok(said)
}

/// The core revision `release` was built from, which must be a commit of `main`.
fn shipped(root: &Path, windows: &Path, release: &Release) -> Result<String, String> {
    let tag = &release.tag;
    let manifest = git(windows, &["show", &format!("refs/tags/{tag}:{MANIFEST}")])
        .ok_or_else(|| format!("cannot read {MANIFEST} at astrid-windows {tag}"))?;
    let revision = cargo_core_revision(&manifest)
        .ok_or_else(|| format!("astrid-windows {tag} pins no astrid-core rev in {MANIFEST}"))?;
    on_main(root, "origin/main", &revision).map_err(|why| {
        format!("astrid-windows {tag} pins astrid-core '{revision}', which {why}")
    })?;
    Ok(revision)
}

/// Whether the ref `name` is `release`'s tag. The tail is checked as well as the prefix, so
/// `v1.0.0-1`'s tag does not answer for `v1.0.0`.
fn records(name: &str, release: &Release) -> bool {
    name.strip_prefix("refs/tags/")
        .and_then(|name| name.strip_prefix(&release.tag_prefix()))
        .and_then(|tail| tail.strip_prefix(&release.stamp()))
        .is_some_and(|sha| sha.len() == 8 && sha.starts_with('-'))
}

/// Pushes every ref or none, so a refusal never leaves a release half recorded.
fn push_all(root: &Path, refs: &[String]) -> Result<(), String> {
    let output = Command::new("git")
        .current_dir(root)
        .args(["push", "--quiet", "--atomic", "origin"])
        .args(refs)
        .output()
        .map_err(|err| format!("cannot run git push: {err}"))?;
    if output.status.success() {
        return Ok(());
    }
    // One line, because a workflow annotation ends at the first newline.
    let why = String::from_utf8_lossy(&output.stderr);
    let why: Vec<&str> = why.split_whitespace().collect();
    Err(format!("the push was refused: {}", why.join(" ")))
}

#[cfg(test)]
mod tests {
    use super::{published, record, Release, BRANCH, MANIFEST};
    use std::path::{Path, PathBuf};

    /// A core whose `main` is c1 -> c2 with an unmerged `side`, its bare origin, and an
    /// astrid-windows.
    struct World {
        dir: PathBuf,
        core: PathBuf,
        windows: PathBuf,
        c1: String,
        c2: String,
        side: String,
    }

    impl Drop for World {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn git(root: &Path, args: &[&str]) -> String {
        let output = std::process::Command::new("git")
            .current_dir(root)
            .args([
                "-c",
                "user.name=adev-1545",
                "-c",
                "user.email=adev-1545@example.test",
                "-c",
                "commit.gpgsign=false",
                "-c",
                "tag.gpgsign=false",
                "-c",
                "core.hooksPath=/dev/null",
            ])
            .args(args)
            .output()
            .expect("git runs");
        assert!(output.status.success(), "git {args:?}: {output:?}");
        String::from_utf8_lossy(&output.stdout).trim().to_string()
    }

    fn world(name: &str) -> World {
        let dir = std::env::temp_dir().join(format!(
            "astrid-core-adev-1545-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let (core, windows) = (dir.join("core"), dir.join("windows"));
        std::fs::create_dir_all(&core).unwrap();
        std::fs::create_dir_all(windows.join("crates/astrid-ffi")).unwrap();
        git(&dir, &["init", "-q", "--bare", "origin.git"]);
        git(&windows, &["init", "-q", "-b", "main"]);
        git(&core, &["init", "-q", "-b", "main"]);
        git(&core, &["remote", "add", "origin", "../origin.git"]);
        let commit = |message: &str| {
            git(&core, &["commit", "-q", "--allow-empty", "-m", message]);
            git(&core, &["rev-parse", "HEAD"])
        };
        let c1 = commit("c1");
        let c2 = commit("c2");
        git(&core, &["push", "-q", "origin", "main"]);
        git(&core, &["checkout", "-q", "-b", "side"]);
        let side = commit("side");
        git(&core, &["checkout", "-q", "main"]);
        World {
            dir,
            core,
            windows,
            c1,
            c2,
            side,
        }
    }

    impl World {
        /// Tags a Windows release built from core `rev`, published on day `day` of December.
        fn release(&self, tag: &str, day: u8, rev: &str) -> Release {
            let manifest = format!(
                "[dependencies]\nastrid-core = {{ git = \"https://github.com/Graceful-Tools/astrid-core.git\", rev = \"{rev}\" }}\n"
            );
            std::fs::write(self.windows.join(MANIFEST), manifest).unwrap();
            git(&self.windows, &["add", "."]);
            git(&self.windows, &["commit", "-q", "--allow-empty", "-m", tag]);
            git(&self.windows, &["tag", tag]);
            Release {
                tag: tag.to_string(),
                published_at: format!("2026-12-{day:02}T13:43:57Z"),
            }
        }

        fn record(&self, releases: &[Release]) -> Result<String, String> {
            record(&self.core, &self.windows, releases).map(|lines| lines.join("\n"))
        }

        /// Every ref on the origin but `main`, as `<sha> <ref>` lines.
        fn refs(&self) -> Vec<String> {
            git(
                &self.dir.join("origin.git"),
                &["for-each-ref", "--format=%(objectname) %(refname)"],
            )
            .lines()
            .filter(|line| !line.ends_with("refs/heads/main"))
            .map(str::to_string)
            .collect()
        }

        fn tag(&self, version: &str, day: u8, sha: &str) -> String {
            format!(
                "{sha} refs/tags/windows-v{version}-202612{day:02}-134357-{}",
                &sha[..7]
            )
        }
    }

    #[test]
    fn a_first_release_creates_the_branch_and_its_tag_adev_1545() {
        let w = world("first");
        let r = w.release("v1.0.0", 1, &w.c1);
        w.record(&[r]).unwrap();
        assert_eq!(
            w.refs(),
            [format!("{} {BRANCH}", w.c1), w.tag("1.0.0", 1, &w.c1)]
        );
    }

    #[test]
    fn a_repeat_run_changes_nothing_adev_1545() {
        let w = world("repeat");
        let releases = [w.release("v1.0.0", 1, &w.c1)];
        w.record(&releases).unwrap();
        let before = w.refs();
        assert!(w.record(&releases).unwrap().contains("Nothing to record"));
        assert_eq!(w.refs(), before);
    }

    #[test]
    fn a_newer_release_fast_forwards_adev_1545() {
        let w = world("forward");
        let first = w.release("v1.0.0", 1, &w.c1);
        w.record(std::slice::from_ref(&first)).unwrap();
        let second = w.release("v1.1.0", 2, &w.c2);
        let said = w.record(&[first, second]).unwrap();
        assert!(!said.contains("::warning"), "{said}");
        assert_eq!(
            w.refs(),
            [
                format!("{} {BRANCH}", w.c2),
                w.tag("1.0.0", 1, &w.c1),
                w.tag("1.1.0", 2, &w.c2)
            ]
        );
    }

    #[test]
    fn a_rollback_moves_the_branch_back_and_warns_adev_1545() {
        let w = world("rollback");
        let first = w.release("v1.0.0", 1, &w.c2);
        w.record(std::slice::from_ref(&first)).unwrap();
        let second = w.release("v1.0.1", 2, &w.c1);
        let said = w.record(&[first, second]).unwrap();
        assert!(said.contains("::warning"), "{said}");
        assert_eq!(
            w.refs(),
            [
                format!("{} {BRANCH}", w.c1),
                w.tag("1.0.0", 1, &w.c2),
                w.tag("1.0.1", 2, &w.c1)
            ]
        );
    }

    /// Two releases may ship the same core: the branch stays and the second still gets its tag.
    #[test]
    fn a_release_on_the_same_core_is_still_tagged_adev_1545() {
        let w = world("same-core");
        let first = w.release("v1.0.0", 1, &w.c1);
        let second = w.release("v1.0.0-1", 2, &w.c1);
        w.record(std::slice::from_ref(&second)).unwrap();
        w.record(&[first, second]).unwrap();
        assert_eq!(w.refs().len(), 3, "{:?}", w.refs());
    }

    #[test]
    fn a_rev_that_is_not_on_main_moves_nothing_adev_1545() {
        let w = world("off-main");
        let first = w.release("v1.0.0", 1, &w.c1);
        w.record(std::slice::from_ref(&first)).unwrap();
        let before = w.refs();
        let second = w.release("v1.1.0", 2, &w.side);
        let why = w.record(&[first, second]).unwrap_err();
        assert!(why.contains("NOT an ancestor of origin/main"), "{why}");
        assert_eq!(w.refs(), before);
    }

    /// Once a good release follows, the bad one is history: it warns and no longer fails every run.
    #[test]
    fn a_bad_release_that_was_superseded_only_warns_adev_1545() {
        let w = world("superseded");
        let bad = w.release("v1.0.0", 1, &w.side);
        let good = w.release("v1.0.1", 2, &w.c2);
        let said = w.record(&[bad, good]).unwrap();
        assert!(said.contains("::warning"), "{said}");
        assert_eq!(
            w.refs(),
            [format!("{} {BRANCH}", w.c2), w.tag("1.0.1", 2, &w.c2)]
        );
    }

    /// GitHub can refuse the push (a ruleset, or a workflow file in the range): say why, and leave
    /// neither ref behind.
    #[test]
    fn a_refused_push_fails_with_the_reason_adev_1545() {
        let w = world("refused");
        let release = w.release("v1.0.0", 1, &w.c1);
        git(
            &w.core,
            &["remote", "set-url", "--push", "origin", "../missing.git"],
        );
        let why = w.record(&[release]).unwrap_err();
        assert!(why.contains("missing.git"), "{why}");
        assert!(w.refs().is_empty());
    }

    #[test]
    fn no_releases_does_nothing_and_passes_adev_1545() {
        let w = world("none");
        let releases = published("[]").unwrap();
        assert!(w.record(&releases).unwrap().contains("Nothing to record"));
        assert!(w.refs().is_empty());
    }

    #[test]
    fn a_release_tag_reads_the_same_however_it_is_written_adev_1545() {
        for tag in ["1.4.2", "v1.4.2", "windows-v1.4.2"] {
            let release = Release {
                tag: tag.to_string(),
                published_at: String::new(),
            };
            assert_eq!(release.tag_prefix(), "windows-v1.4.2-");
        }
    }

    /// `gh api --paginate` may print one array per page, newest first.
    #[test]
    fn only_published_releases_count_oldest_first_adev_1545() {
        let json = r#"
            [{"tag_name":"v2.0.0","draft":true,"prerelease":false,"published_at":null},
             {"tag_name":"v1.2.0-rc1","draft":false,"prerelease":true,"published_at":"2026-12-03T00:00:00Z"},
             {"tag_name":"v1.1.0","draft":false,"prerelease":false,"published_at":"2026-12-02T00:00:00Z"}]
            [{"tag_name":"v1.0.0","draft":false,"prerelease":false,"published_at":"2026-12-01T00:00:00Z"}]"#;
        let tags: Vec<String> = published(json)
            .unwrap()
            .into_iter()
            .map(|r| r.tag)
            .collect();
        assert_eq!(tags, ["v1.0.0", "v1.1.0"]);
        assert!(published("{\"message\":\"Not Found\"}").is_err());
    }
}

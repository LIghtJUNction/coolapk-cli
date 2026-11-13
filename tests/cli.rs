use serde_json::Value;
use std::{
    io::Write,
    path::Path,
    process::{Command, Stdio},
};
fn run(dir: &Path, args: &[&str], stdin: Option<&str>) -> std::process::Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_coolapk"))
        .arg("--config-dir")
        .arg(dir)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    if let Some(input) = stdin {
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
    } else {
        drop(child.stdin.take());
    }
    child.wait_with_output().unwrap()
}
fn json(bytes: &[u8]) -> Value {
    serde_json::from_slice(bytes).unwrap()
}
#[test]
fn login_status_and_logout_work_without_apk_or_network() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(
        json(&run(dir.path(), &["whoami"], None).stdout)["logged_in"],
        false
    );
    let output = run(
        dir.path(),
        &["login", "--cookie-stdin"],
        Some("uid=123; username=test; token=private-test-token\n"),
    );
    assert!(output.status.success());
    assert!(!String::from_utf8_lossy(&output.stdout).contains("private-test-token"));
    assert_eq!(
        json(&run(dir.path(), &["login", "--status"], None).stdout)["uid"],
        "123"
    );
    let bad = run(dir.path(), &["login", "--cookie", "uid=999"], None);
    assert!(!bad.status.success());
    assert!(bad.stdout.is_empty());
    assert!(json(&bad.stderr).get("error").is_some());
    assert_eq!(
        json(&run(dir.path(), &["whoami"], None).stdout)["uid"],
        "123"
    );
    assert!(run(dir.path(), &["logout"], None).status.success());
    assert_eq!(
        json(&run(dir.path(), &["whoami"], None).stdout)["logged_in"],
        false
    );
}
#[test]
fn catalog_and_missing_auth_errors_are_actionable() {
    let dir = tempfile::tempdir().unwrap();
    let output = run(dir.path(), &["boards"], None);
    assert!(output.status.success());
    assert_eq!(json(&output.stdout).as_array().unwrap().len(), 21);
    let output = run(dir.path(), &["search", "test"], None);
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(
        json(&output.stderr)["error"]
            .as_str()
            .unwrap()
            .contains("auth --extract")
    );
    let output = run(dir.path(), &["post", "-m", "test"], None);
    assert!(!output.status.success());
    assert!(
        json(&output.stderr)["error"]
            .as_str()
            .unwrap()
            .contains("login required")
    );
}

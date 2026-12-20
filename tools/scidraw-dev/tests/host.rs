//! A synthetic local page exercises the full delegate without draw.io assets.
use std::{env, fs, path::PathBuf, process::Command};

struct Fixture(PathBuf);
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
#[ignore = "requires a macOS desktop session"]
fn main_frame_sends_entries_before_svg_and_cannot_replace_outputs() {
    let dir = env::temp_dir().join(format!("scidraw-test-host-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let _fixture = Fixture(dir.clone());
    fs::create_dir(dir.join("page")).unwrap();
    fs::write(
        dir.join("page/audit.html"),
        r#"<!doctype html>
        <meta charset="utf-8">
        <meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'self'">
        <script src="fixture.js"></script>"#,
    )
    .unwrap();
    let script = dir.join("page/fixture.js");
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_palette-host"))
            .current_dir(&dir)
            .output()
            .unwrap()
    };
    fs::write(
        &script,
        "webkit.messageHandlers.rendered.postMessage('[]');",
    )
    .unwrap();
    let early = run();
    assert_eq!(early.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&early.stderr).contains("unexpected audit message order"));
    assert!(!dir.join("rendered.json").exists());
    fs::write(
        &script,
        r#"const host = webkit.messageHandlers;
        host.entries.postMessage('["组合图"]');
        host.rendered.postMessage('["<svg />"]');"#,
    )
    .unwrap();
    let good = run();
    assert!(
        good.status.success(),
        "{}",
        String::from_utf8_lossy(&good.stderr)
    );
    assert_eq!(
        fs::read_to_string(dir.join("entries.json")).unwrap(),
        r#"["组合图"]"#
    );
    assert_eq!(
        fs::read_to_string(dir.join("rendered.json")).unwrap(),
        r#"["<svg />"]"#
    );
    fs::write(dir.join("entries.json"), "keep").unwrap();
    assert_eq!(run().status.code(), Some(2));
    assert_eq!(
        fs::read_to_string(dir.join("entries.json")).unwrap(),
        "keep"
    );
}

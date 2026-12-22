use std::process::Command;

fn dependencies(package: &str, target: &[&str]) -> String {
    let output = Command::new(env!("CARGO"))
        .args([
            "tree",
            "--locked",
            "-p",
            package,
            "--edges",
            "normal,build",
            "--prefix",
            "none",
        ])
        .args(target)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn native_core_and_web_stay_independent() {
    let core = dependencies("mt-app", &[]);
    let desktop = dependencies("mt-desktop", &[]);
    let web = dependencies("mt-web-proof", &["--target", "wasm32-unknown-unknown"]);
    for tree in [&core, &desktop, &web] {
        assert!(!tree
            .lines()
            .any(|line| line.starts_with("tauri") || line.starts_with("marble-trace ")));
    }
    assert!(!core.lines().any(|line| line.starts_with("gpui")));
    for native_only in [
        "mt-app ",
        "mt-widgets ",
        "mt-widget-settings-ui ",
        "mt-sim-iracing ",
    ] {
        assert!(
            !web.lines().any(|line| line.starts_with(native_only)),
            "{native_only}"
        );
    }
    assert!(desktop.lines().any(|line| line.starts_with("mt-screen ")));
    assert!(web.lines().any(|line| line.starts_with("mt-screen ")));
    assert!(desktop.lines().any(|line| line.starts_with("mt-app ")));
    for tree in [&desktop, &web] {
        let revisions: std::collections::HashSet<_> = tree
            .lines()
            .filter(|line| line.starts_with("gpui "))
            .map(|line| line.trim_end_matches(" (*)"))
            .collect();
        assert_eq!(revisions.len(), 1, "{revisions:?}");
        assert!(revisions.iter().all(|line| line.contains("b3503fc")));
    }
}

use super::*;
use serde_json::json;

fn legacy() -> Value {
    json!({
      "settings": {
        "schemaVersion": 9,
        "app": {
          "language": "ru",
          "custom": true
        },
        "units": {
          "system": "metric"
        },
        "widgetTemplates": {
          "fuel": {
            "enabled": true,
            "size": {
              "width": 306,
              "height": 120
            },
            "settings": {}
          }
        },
        "activeLayoutId": "race",
        "layouts": [
          {
            "name": "Гонка",
            "id": "race",
            "createdAt": 123,
            "monitors": [
              {
                "name": "left",
                "bounds": {
                  "x": -1920,
                  "y": 0,
                  "width": 1920,
                  "height": 1080
                },
                "pages": [
                  {
                    "id": "first",
                    "name": ""
                  }
                ],
                "widgets": [
                  {
                    "type": "fuel",
                    "id": "fuel-2",
                    "enabled": true,
                    "hotkeys": false,
                    "frame": {
                      "x": 1.5,
                      "y": 2,
                      "width": 306,
                      "height": 120
                    },
                    "settings": {
                      "opacity": 0.8
                    }
                  }
                ]
              }
            ]
          }
        ],
        "bindings": {
          "hide": [
            {
              "kind": "keyboard",
              "accelerator": "Control+P"
            }
          ]
        },
        "autoSwitchRules": [],
        "inputDevices": [],
        "unknown": {
          "kept": true
        }
      }
    })
}

#[test]
fn import_once() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let original = format!("\u{feff}{}", legacy());
    fs::write(root.join(LEGACY), &original).unwrap();
    let profile = Profile::open(root).unwrap();
    let mut expected = legacy()["settings"].take();
    expected.as_object_mut().unwrap().remove("schemaVersion");
    assert_eq!(profile.settings().unwrap().value(), &expected);
    assert!(Profile::open(root).is_err());
    profile.close().unwrap();
    for name in [LEGACY, BACKUP] {
        assert_eq!(fs::read_to_string(root.join(name)).unwrap(), original);
    }
    fs::write(root.join(LEGACY), "changed").unwrap();
    assert_eq!(
        Profile::open(root).unwrap().settings().unwrap().value(),
        &expected
    );
}

#[test]
fn legacy_lock_and_explicit_reset() {
    for input in [
        "",
        "{",
        "null",
        r#"{"settings":{"schemaVersion":8}}"#,
        r#"{"settings":{"schemaVersion":10}}"#,
        r#"{"settings":{"schemaVersion":9,"layouts":42}}"#,
    ] {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        fs::write(root.join(LEGACY), input).unwrap();
        let mut profile = Profile::open(root).unwrap();
        assert!(profile.settings().is_err());
        assert!(profile.update(Settings::initial()).is_err());
        assert!(!root.join(LIVE).exists());
        profile.reset().unwrap();
        profile.close().unwrap();
        assert_eq!(fs::read_to_string(root.join(LEGACY)).unwrap(), input);
        assert!(Profile::open(root).unwrap().settings().is_ok());
    }
}

#[test]
fn recover_only_corruption() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::write(root.join(LEGACY), legacy().to_string()).unwrap();
    Profile::open(root).unwrap().close().unwrap();
    let original = fs::read(root.join(LIVE)).unwrap();
    for input in ["", "{", r#"{"schemaVersion":1,"profile":{}}"#] {
        fs::write(root.join(LIVE), input).unwrap();
        let mut profile = Profile::open(root).unwrap();
        assert!(profile.settings().is_err());
        profile.restore().unwrap();
        assert_eq!(fs::read(root.join(LIVE)).unwrap(), original);
    }
    let future = r#"{"schemaVersion":2}"#;
    fs::write(root.join(LIVE), future).unwrap();
    let mut profile = Profile::open(root).unwrap();
    assert!(profile.restore().is_err());
    profile.close().unwrap();
    assert_eq!(fs::read_to_string(root.join(LIVE)).unwrap(), future);
}

#[test]
fn close_flushes_latest_and_retries_failed_write() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let mut profile = Profile::open(root).unwrap();
    let mut value = profile.settings().unwrap().value().clone();
    fs::create_dir(root.join(LIVE)).unwrap();
    profile
        .update(Settings::checked(value.clone()).unwrap())
        .unwrap();
    assert!(profile.flush().is_err());
    fs::remove_dir(root.join(LIVE)).unwrap();
    for counter in 0..100 {
        value["app"]["counter"] = json!(counter);
        profile
            .update(Settings::checked(value.clone()).unwrap())
            .unwrap();
    }
    profile.close().unwrap();
    assert_eq!(
        Profile::open(root).unwrap().settings().unwrap().value(),
        &value
    );
}

#[test]
fn backup_mismatch_blocks_import() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::write(root.join(BACKUP), "previous").unwrap();
    fs::write(root.join(LEGACY), legacy().to_string()).unwrap();
    assert!(Profile::open(root).unwrap().settings().is_err());
    assert!(!root.join(LIVE).exists());
    assert_eq!(fs::read_to_string(root.join(BACKUP)).unwrap(), "previous");
}

#[cfg(windows)]
#[test]
fn access_denied_is_not_first_launch() {
    use std::os::windows::fs::OpenOptionsExt;
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let _exclusive = fs::File::options()
        .create_new(true)
        .write(true)
        .share_mode(0)
        .open(root.join(LEGACY))
        .unwrap();
    let profile = Profile::open(root).unwrap();
    assert!(profile.settings().is_err());
    profile.close().unwrap();
    assert!(!root.join(LIVE).exists());
}

#[test]
fn saves_after_idle_and_flushes_on_shutdown() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let mut profile = Profile::open(root).unwrap();
    let mut value = profile.settings().unwrap().value().clone();
    value["app"]["language"] = json!("ru");
    profile
        .update(Settings::checked(value.clone()).unwrap())
        .unwrap();
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while !root.join(GOOD).exists() {
        assert!(std::time::Instant::now() < deadline);
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(
        native(&fs::read(root.join(LIVE)).unwrap()).unwrap().value(),
        &value
    );
    value["app"]["language"] = json!("en");
    profile
        .update(Settings::checked(value.clone()).unwrap())
        .unwrap();
    let mut core = crate::Core::start(profile, Profile::close).unwrap();
    core.shutdown().unwrap();
    assert_eq!(
        native(&fs::read(root.join(LIVE)).unwrap()).unwrap().value(),
        &value
    );
}

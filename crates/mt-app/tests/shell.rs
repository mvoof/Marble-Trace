use mt_app::{
    profile::{Profile, Settings},
    shell::{
        HeaderAnimationMode, HolidayLightMode, LanguagePreference, ShellPreferences, UnitSystem,
    },
};
use serde_json::json;
use std::{fs, io};

#[test]
fn import_and_restart_preserve_shell_preferences_and_unrelated_values() -> io::Result<()> {
    let root = tempfile::tempdir()?;
    let legacy = json!({
        "settings": {
            "schemaVersion": 9,
            "app": {
                "language": "pt-BR",
                "startMinimized": true,
                "headerAnimation": false,
                "headerAnimationMode": "holiday",
                "holidayOptions": {"snow": false, "lightMode": "twinkle", "futureField": 123},
                "overlayUpdateHz": 60,
                "hideAllWidgets": true,
                "hideWidgetsWhenGameClosed": true
            },
            "units": {"system": "imperial", "extension": true},
            "widgetTemplates": {},
            "layouts": [],
            "activeLayoutId": null
        }
    });
    let original = serde_json::to_vec(&legacy)?;
    let legacy_path = root.path().join("settings.json");
    fs::write(&legacy_path, &original)?;
    let mut profile = Profile::open(root.path())?;
    let mut preferences = ShellPreferences::read(profile.settings().unwrap());
    assert_eq!(preferences.language, LanguagePreference::PtBr);
    assert_eq!(preferences.units, UnitSystem::Imperial);
    assert!(preferences.start_minimized);
    assert!(!preferences.header_animation);
    assert_eq!(
        preferences.header_animation_mode,
        HeaderAnimationMode::Holiday
    );
    assert_eq!(
        preferences.holiday_options.light_mode,
        HolidayLightMode::Twinkle
    );
    assert!(!preferences.holiday_options.snow);
    assert!(preferences.hud.hide_all_widgets);
    assert!(preferences.hud.hide_widgets_when_game_closed);

    preferences.language = LanguagePreference::Ru;
    preferences.units = UnitSystem::Metric;
    preferences.start_minimized = false;
    preferences.header_animation = true;
    preferences.header_animation_mode = HeaderAnimationMode::Wave;
    preferences.holiday_options.snow = true;
    preferences.holiday_options.light_mode = HolidayLightMode::Breathe;
    preferences.hud.hide_all_widgets = false;
    preferences.hud.hide_widgets_when_game_closed = false;
    preferences.persist(&mut profile)?;
    profile.close()?;

    let reopened = Profile::open(root.path())?;
    let saved = reopened.settings().unwrap();
    assert_eq!(ShellPreferences::read(saved), preferences);
    assert_eq!(saved.value()["app"]["overlayUpdateHz"], 60);
    assert_eq!(saved.value()["app"]["holidayOptions"]["futureField"], 123);
    assert_eq!(saved.value()["units"]["extension"], true);
    assert_eq!(fs::read(legacy_path)?, original);
    Ok(())
}

#[test]
fn malformed_individual_preferences_use_their_own_defaults() -> io::Result<()> {
    let settings = Settings::checked(json!({
        "app": {
            "language": "unsupported",
            "startMinimized": "true",
            "headerAnimationMode": "invalid",
            "hideAllWidgets": true,
            "holidayOptions": {"lightMode": false, "ornaments": false}
        },
        "units": {"system":"metric"},
        "widgetTemplates": {},
        "layouts": [],
        "activeLayoutId": null
    }))?;
    let mut expected = ShellPreferences::default();
    expected.hud.hide_all_widgets = true;
    expected.holiday_options.ornaments = false;
    assert_eq!(ShellPreferences::read(&settings), expected);
    Ok(())
}

#[test]
fn locked_profile_blocks_preference_changes() -> io::Result<()> {
    let root = tempfile::tempdir()?;
    let native_path = root.path().join("settings-gpui.json");
    fs::write(&native_path, b"broken")?;
    let mut profile = Profile::open(root.path())?;
    let preferences = ShellPreferences {
        start_minimized: true,
        ..ShellPreferences::default()
    };
    assert_eq!(
        preferences.persist(&mut profile).unwrap_err().kind(),
        io::ErrorKind::InvalidData
    );
    profile.close()?;
    assert_eq!(fs::read(native_path)?, b"broken");
    Ok(())
}

#[test]
fn system_language_matches_the_tauri_fallback() {
    let system = LanguagePreference::System;
    assert_eq!(system.resolve(Some("RU-RU")), LanguagePreference::Ru);
    assert_eq!(system.resolve(Some("pt-br")), LanguagePreference::PtBr);
    assert_eq!(system.resolve(Some("pt-PT")), LanguagePreference::En);
    assert_eq!(system.resolve(None), LanguagePreference::En);
    assert_eq!(
        LanguagePreference::Fr.resolve(Some("en-US")),
        LanguagePreference::Fr
    );
}

// Retire this comparison together with the Tauri reference in migration task 85.
use mt_design::{Catalog, FluentArgs, Language};
use serde_json::Value;

#[test]
fn fluent_matches_the_tauri_catalogs() -> Result<(), Box<dyn std::error::Error>> {
    for language in Language::ALL {
        let catalog = Catalog::new(*language);
        for (file, prefix) in [("main-app", ""), ("widgets", "widgets:")] {
            let path = format!("../../src/locales/{}/{file}.json", language.tag());
            let reference: Value = serde_json::from_slice(&std::fs::read(path)?)?;
            compare(&catalog, prefix, &reference)?;
        }
    }
    Ok(())
}

fn compare(catalog: &Catalog, prefix: &str, reference: &Value) -> Result<(), String> {
    for (name, value) in reference.as_object().ok_or_else(|| prefix.to_owned())? {
        let path = format!("{prefix}{name}");
        if value.is_object() {
            compare(catalog, &format!("{path}."), value)?;
            continue;
        }
        let text = value.as_str().ok_or_else(|| path.clone())?;
        let mut args = FluentArgs::new();
        let mut expected = text.to_owned();
        let mut key = path.as_str();
        for (suffix, count) in [("_one", 1), ("_few", 2), ("_many", 5), ("_other", 7)] {
            if let Some(base) = path.strip_suffix(suffix) {
                key = base;
                if suffix == "_other" && catalog.language() == Language::Ru {
                    args.set("count", 1.5);
                    expected = expected.replace("{{count}}", "1.5");
                } else {
                    args.set("count", count);
                    expected = expected.replace("{{count}}", &count.to_string());
                }
            }
        }
        for tail in text.split("{{").skip(1) {
            let (variable, _) = tail.split_once("}}").ok_or_else(|| path.clone())?;
            let marker = format!("{{{{{variable}}}}}");
            if expected.contains(&marker) {
                args.set(variable, variable);
                expected = expected.replace(&marker, variable);
            }
        }
        assert_eq!(
            catalog.format(key, &args),
            expected,
            "{} {path}",
            catalog.language().tag()
        );
    }
    Ok(())
}

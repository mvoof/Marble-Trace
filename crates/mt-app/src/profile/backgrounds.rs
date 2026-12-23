use super::*;

pub const BACKGROUND_DIRECTORY: &str = "backgrounds";
pub const OWNED_BACKGROUND_PREFIX: &str = "gpui-";

pub(super) fn owned_names(settings: &Settings) -> std::collections::BTreeSet<String> {
    let mut names = std::collections::BTreeSet::new();
    let Some(layouts) = settings.value()["layouts"].as_array() else {
        return names;
    };

    for layout in layouts {
        let legacy = layout["backgroundImages"]
            .as_object()
            .into_iter()
            .flat_map(|images| images.values());
        let screens = layout["monitors"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|screen| &screen["backgroundImage"]);
        for name in legacy.chain(screens).filter_map(Value::as_str) {
            let name = name.to_ascii_lowercase();
            if owned_name(&name) {
                names.insert(name);
            }
        }
    }
    names
}

fn owned_name(name: &str) -> bool {
    let Some((id, extension)) = name
        .strip_prefix(OWNED_BACKGROUND_PREFIX)
        .and_then(|name| name.split_once('.'))
    else {
        return false;
    };
    id.len() == 36
        && id.bytes().enumerate().all(|(index, byte)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                byte == b'-'
            } else {
                byte.is_ascii_hexdigit()
            }
        })
        && matches!(extension, "png" | "jpeg" | "jpg" | "webp" | "avif" | "gif")
}

pub(super) fn prune(root: &Path, names: impl Iterator<Item = String>) {
    let directory = root.join(BACKGROUND_DIRECTORY);
    let Ok(parent) = directory.canonicalize() else {
        return;
    };
    if root
        .canonicalize()
        .ok()
        .as_deref()
        .is_none_or(|root| parent.parent() != Some(root))
    {
        return;
    }

    for name in names {
        let file = directory.join(name);
        if fs::symlink_metadata(&file).is_ok_and(|metadata| metadata.file_type().is_file()) {
            if let Err(error) = fs::remove_file(file) {
                eprintln!("Remove unused background: {error}");
            }
        }
    }
}

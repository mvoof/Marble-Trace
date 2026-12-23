//! The only reader of Tauri's document envelope. No historical migrations.
use super::*;

pub(super) fn import(bytes: &[u8]) -> io::Result<Settings> {
    let mut document = decode(bytes)?;
    let settings = document.get_mut("settings").ok_or_else(invalid)?;
    let version = settings
        .as_object_mut()
        .and_then(|fields| fields.remove("schemaVersion"))
        .ok_or_else(invalid)?;
    if version != 9 {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "Import requires Tauri settings v9",
        ));
    }
    Settings::checked(settings.take())
}

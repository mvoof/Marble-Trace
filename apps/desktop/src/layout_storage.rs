use anyhow::Context as _;
use mt_app::{
    profile::schema::Layout,
    screens::{encode_layout_file, IncomingLayout, MAX_LAYOUT_BYTES},
};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub(crate) mod backgrounds;

pub(super) fn read_layout(path: &Path) -> anyhow::Result<IncomingLayout> {
    let file = File::open(path)?;
    anyhow::ensure!(
        file.metadata()?.len() <= MAX_LAYOUT_BYTES as u64,
        "Layout file exceeds the size limit"
    );
    let mut bytes = Vec::new();
    file.take(MAX_LAYOUT_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    IncomingLayout::decode(&bytes).context("Read Marble Trace layout")
}

pub(super) fn write_layout(directory: &Path, layout: Layout) -> anyhow::Result<PathBuf> {
    // SAFETY: GetLocalTime returns a value with no borrowed data.
    let local = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    let stem = format!(
        "{}-{:04}-{:02}-{:02}_{:02}-{:02}-{:02}-{:03}",
        file_stem(&layout.name),
        local.wYear,
        local.wMonth,
        local.wDay,
        local.wHour,
        local.wMinute,
        local.wSecond,
        local.wMilliseconds,
    );
    let bytes = encode_layout_file(layout)?;
    fs::create_dir_all(directory)?;
    let mut file = tempfile::NamedTempFile::new_in(directory)?;
    file.write_all(&bytes)?;
    file.as_file().sync_all()?;
    let path = directory.join(format!("{stem}.json"));
    file.persist_noclobber(&path).map_err(|error| error.error)?;
    Ok(path)
}

fn file_stem(name: &str) -> String {
    let mut stem = String::new();
    let mut separator = false;
    for character in name.chars().take(80).flat_map(char::to_lowercase) {
        if character.is_alphanumeric() {
            if separator && !stem.is_empty() {
                stem.push('-');
            }
            stem.push(character);
            separator = false;
        } else {
            separator = true;
        }
    }
    if stem.is_empty() {
        return "layout".into();
    }
    stem
}

pub(super) fn timestamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|duration| u64::try_from(duration.as_millis()).ok())
        .unwrap_or_default()
}

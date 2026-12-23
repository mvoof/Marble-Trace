use base64::{engine::general_purpose::STANDARD, Engine};
use image::{codecs::gif::GifDecoder, AnimationDecoder, ImageFormat, ImageReader, Limits};
use mt_app::profile::OWNED_BACKGROUND_PREFIX;
use std::{
    fs::File,
    io::{Cursor, Read as _, Write as _},
    path::{Component, Path},
};

mod wic;

const MAX_INPUT_BYTES: u64 = 20 * 1024 * 1024;
const MAX_DECODE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_EDGE: u32 = 4096;

fn read(directory: &Path, source: &str) -> anyhow::Result<Vec<u8>> {
    if let Some(data) = source.strip_prefix("data:") {
        let (header, bytes) = data
            .split_once(',')
            .ok_or_else(|| anyhow::anyhow!("Invalid background data URL"))?;
        anyhow::ensure!(
            header.starts_with("image/") && header.ends_with(";base64"),
            "Invalid background type"
        );
        anyhow::ensure!(
            bytes.len() as u64 <= MAX_INPUT_BYTES.div_ceil(3) * 4,
            "Background exceeds size limit"
        );
        return Ok(STANDARD.decode(bytes)?);
    }
    let file = Path::new(source);
    let mut parts = file.components();
    anyhow::ensure!(
        matches!(parts.next(), Some(Component::Normal(_)))
            && parts.next().is_none()
            && !source.contains([':', '/', '\\']),
        "Invalid background file name"
    );
    let directory = directory.canonicalize()?;
    let file = directory.join(file).canonicalize()?;
    anyhow::ensure!(
        file.parent() == Some(directory.as_path()),
        "Background outside profile directory"
    );
    read_bounded(&file)
}

fn read_bounded(path: &Path) -> anyhow::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path)?
        .take(MAX_INPUT_BYTES + 1)
        .read_to_end(&mut bytes)?;
    anyhow::ensure!(
        bytes.len() as u64 <= MAX_INPUT_BYTES,
        "Background exceeds size limit"
    );
    Ok(bytes)
}

pub(crate) fn decode(
    directory: &Path,
    source: &str,
    extent: u32,
) -> anyhow::Result<image::RgbaImage> {
    let bytes = read(directory, source)?;
    let (_, image) = decode_bytes(&bytes)?;
    let image = if image.width() > extent || image.height() > extent {
        image.thumbnail(extent, extent)
    } else {
        image
    };
    Ok(image.into_rgba8())
}

fn decode_bytes(bytes: &[u8]) -> anyhow::Result<(ImageFormat, image::DynamicImage)> {
    let format = image::guess_format(bytes)?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_EDGE);
    limits.max_image_height = Some(MAX_EDGE);
    limits.max_alloc = Some(MAX_DECODE_BYTES);
    let image = match format {
        ImageFormat::Gif => {
            use image::ImageDecoder;
            let mut decoder = GifDecoder::new(Cursor::new(bytes))?;
            decoder.set_limits(limits)?;
            let frame = decoder
                .into_frames()
                .next()
                .transpose()?
                .ok_or_else(|| anyhow::anyhow!("Empty GIF"))?;
            image::DynamicImage::ImageRgba8(frame.into_buffer())
        }
        ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP => {
            let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
            reader.limits(limits);
            reader.decode()?
        }
        ImageFormat::Avif => wic::decode(bytes)?,
        _ => anyhow::bail!("Unsupported background type"),
    };
    Ok((format, image))
}

pub(crate) fn install_background(directory: &Path, path: &Path) -> anyhow::Result<String> {
    let bytes = read_bounded(path)?;
    store_background(directory, &bytes)
}

fn copy_background(directory: &Path, source: &str) -> anyhow::Result<String> {
    let bytes = read(directory, source)?;
    if source.starts_with("data:") {
        decode_bytes(&bytes)?;
        return Ok(source.to_owned());
    }
    store_background(directory, &bytes)
}

fn store_background(directory: &Path, bytes: &[u8]) -> anyhow::Result<String> {
    let (format, _) = decode_bytes(bytes)?;
    let extension = format.extensions_str()[0];
    std::fs::create_dir_all(directory)?;
    let name = format!(
        "{OWNED_BACKGROUND_PREFIX}{}.{extension}",
        uuid::Uuid::new_v4()
    );
    let mut temporary = tempfile::NamedTempFile::new_in(directory)?;
    temporary.write_all(bytes)?;
    temporary.as_file().sync_all()?;
    temporary
        .persist_noclobber(directory.join(&name))
        .map_err(|error| error.error)?;
    Ok(name)
}

#[test]
fn rejected_background_is_never_installed_as_a_copy() -> anyhow::Result<()> {
    let root = tempfile::tempdir()?;
    let bad = root.path().join("broken.png");
    std::fs::write(&bad, b"broken image")?;
    let directory = root.path().join("backgrounds");
    assert!(install_background(&directory, &bad).is_err());
    assert!(!directory.exists());
    Ok(())
}

pub(crate) struct PreparedCopies {
    directory: std::path::PathBuf,
    names: std::collections::HashMap<String, String>,
    pub skipped: bool,
}

impl PreparedCopies {
    pub fn prepare(
        directory: std::path::PathBuf,
        layout: &mt_app::profile::schema::Layout,
    ) -> Self {
        let sources = layout
            .monitors
            .iter()
            .filter_map(|screen| mt_app::screens::background_source(layout, screen))
            .collect::<std::collections::HashSet<_>>();
        let mut skipped = false;
        let names = sources
            .into_iter()
            .filter_map(|source| match copy_background(&directory, source) {
                Ok(copy) => Some((source.to_owned(), copy)),
                Err(error) => {
                    eprintln!("Skip unavailable layout background: {error}");
                    skipped = true;
                    None
                }
            })
            .collect();
        Self {
            directory,
            names,
            skipped,
        }
    }

    pub fn apply(
        &self,
        screens: &mut mt_app::screens::Screens,
        source: &str,
        id: &str,
        created_at: u64,
    ) -> Result<(), mt_app::screens::Error> {
        screens
            .clone_layout(source, id, created_at, |source, _| {
                self.names.get(source).cloned()
            })
            .map(|_| ())
    }

    pub fn installed(
        &self,
        screens: &mt_app::screens::Screens,
        id: &str,
    ) -> std::collections::HashSet<String> {
        screens
            .layout(id)
            .into_iter()
            .flat_map(|layout| {
                layout.monitors.iter().filter_map(|screen| {
                    mt_app::screens::background_source(layout, screen).map(str::to_owned)
                })
            })
            .collect()
    }

    pub fn cleanup(&self, used: &std::collections::HashSet<String>) {
        for (source, copy) in &self.names {
            if source != copy && !used.contains(copy) {
                remove_uninstalled(&self.directory, copy);
            }
        }
    }
}

pub(crate) fn remove_uninstalled(directory: &Path, name: &str) {
    if let Err(error) = std::fs::remove_file(directory.join(name)) {
        eprintln!("Remove uninstalled background: {error}");
    }
}

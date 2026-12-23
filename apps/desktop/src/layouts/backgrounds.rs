use super::*;
use base64::{engine::general_purpose::STANDARD, Engine};
use image::{codecs::gif::GifDecoder, AnimationDecoder, ImageFormat, ImageReader, Limits};
use mt_app::{
    profile::{BACKGROUND_DIRECTORY, OWNED_BACKGROUND_PREFIX},
    screens::background_source,
};
use std::{
    collections::VecDeque,
    fs::File,
    io::{Cursor, Read as _, Write as _},
    path::{Component, Path},
    sync::Arc,
    time::Duration,
};

mod wic;

const MAX_INPUT_BYTES: u64 = 20 * 1024 * 1024;
const MAX_DECODE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_EDGE: u32 = 4096;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ImageSize {
    Thumbnail,
    Editor,
}

impl ImageSize {
    fn limits(self) -> (usize, u32) {
        match self {
            Self::Thumbnail => (32, 320),
            Self::Editor => (8, 1920),
        }
    }
}

enum Entry {
    Loading,
    Ready(Option<Arc<RenderImage>>),
}

pub(super) struct Backgrounds {
    directory: PathBuf,
    entries: VecDeque<(String, ImageSize, Entry, usize)>,
    frame: usize,
}

impl Backgrounds {
    pub fn new(directory: PathBuf) -> Self {
        Self {
            directory: directory.join(BACKGROUND_DIRECTORY),
            entries: VecDeque::new(),
            frame: 0,
        }
    }

    pub fn directory(&self) -> &Path {
        &self.directory
    }

    pub fn invalidate(&mut self, source: &str, window: &mut Window, cx: &mut Context<Layouts>) {
        self.entries.retain(|(key, _, entry, _)| {
            if key != source {
                return true;
            }
            if let Entry::Ready(Some(image)) = entry {
                cx.drop_image(image.clone(), Some(window));
            }
            false
        });
    }

    pub fn retain_used(
        &mut self,
        screens: &Screens,
        window: &mut Window,
        cx: &mut Context<Layouts>,
    ) {
        self.entries.retain(|(source, _, entry, _)| {
            let referenced = screens.layouts().iter().any(|layout| {
                layout
                    .monitors
                    .iter()
                    .any(|screen| background_source(layout, screen) == Some(source.as_str()))
            });
            if !referenced {
                if let Entry::Ready(Some(image)) = entry {
                    cx.drop_image(image.clone(), Some(window));
                }
            }
            referenced
        });
    }

    pub fn begin_frame(&mut self) {
        self.frame = self.frame.wrapping_add(1);
    }

    pub fn image(
        &mut self,
        layout: &Layout,
        screen: &Monitor,
        size: ImageSize,
        window: &mut Window,
        cx: &mut Context<Layouts>,
    ) -> Option<Arc<RenderImage>> {
        let source = background_source(layout, screen)?;
        if let Some((_, _, entry, used)) = self
            .entries
            .iter_mut()
            .find(|(key, mode, _, _)| key == source && *mode == size)
        {
            *used = self.frame;
            return match entry {
                Entry::Ready(image) => image.clone(),
                Entry::Loading => None,
            };
        }
        let (limit, extent) = size.limits();
        if self
            .entries
            .iter()
            .filter(|(_, mode, _, _)| *mode == size)
            .count()
            >= limit
        {
            let index = self.entries.iter().position(|(_, mode, entry, used)| {
                *mode == size && *used != self.frame && matches!(entry, Entry::Ready(_))
            })?;
            if let Some((_, _, Entry::Ready(Some(image)), _)) = self.entries.remove(index) {
                cx.drop_image(image, Some(window));
            }
        }
        let source = source.to_owned();
        self.entries
            .push_back((source.clone(), size, Entry::Loading, self.frame));
        let directory = self.directory.clone();
        let image_source = source.clone();
        let read = cx
            .background_executor()
            .spawn(async move { decode(&directory, &image_source, extent).ok().map(Arc::new) });
        cx.spawn(async move |editor, cx| {
            let image = read.await;
            let _ = editor.update(cx, |editor, cx| {
                if let Some((_, _, entry, _)) = editor
                    .backgrounds
                    .entries
                    .iter_mut()
                    .find(|(key, mode, _, _)| key == &source && *mode == size)
                {
                    *entry = Entry::Ready(image);
                    cx.notify();
                }
            });
        })
        .detach();
        None
    }
}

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

fn decode(directory: &Path, source: &str, extent: u32) -> anyhow::Result<RenderImage> {
    let bytes = read(directory, source)?;
    let (_, image) = decode_bytes(&bytes)?;
    let image = if image.width() > extent || image.height() > extent {
        image.thumbnail(extent, extent)
    } else {
        image
    };
    let frame = ImageFrame::from_rgba(image.into_rgba8(), Duration::ZERO)?;
    Ok(RenderImage::from_frames([frame]))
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

pub(super) fn install_background(directory: &Path, path: &Path) -> anyhow::Result<String> {
    let bytes = read_bounded(path)?;
    store_background(directory, &bytes)
}

pub(super) fn copy_background(directory: &Path, source: &str) -> anyhow::Result<String> {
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

#[::core::prelude::v1::test]
fn rejected_background_is_never_installed_as_a_copy() -> anyhow::Result<()> {
    let root = tempfile::tempdir()?;
    let bad = root.path().join("broken.png");
    std::fs::write(&bad, b"broken image")?;
    let directory = root.path().join("backgrounds");
    assert!(install_background(&directory, &bad).is_err());
    assert!(!directory.exists());
    Ok(())
}

use super::*;
use base64::{engine::general_purpose::STANDARD, Engine};
use image::{codecs::gif::GifDecoder, AnimationDecoder, ImageFormat, ImageReader, Limits};
use std::{
    collections::VecDeque,
    fs::File,
    io::{Cursor, Read as _},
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
            directory: directory.join("backgrounds"),
            entries: VecDeque::new(),
            frame: 0,
        }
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
        let source = screen
            .extra
            .get("backgroundImage")
            .or_else(|| layout.extra.get("backgroundImages")?.get(&screen.name))?
            .as_str()?;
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
    let mut bytes = Vec::new();
    File::open(file)?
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
    let format = image::guess_format(&bytes)?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_EDGE);
    limits.max_image_height = Some(MAX_EDGE);
    limits.max_alloc = Some(MAX_DECODE_BYTES);
    let image = match format {
        ImageFormat::Gif => {
            use image::ImageDecoder;
            let mut decoder = GifDecoder::new(Cursor::new(&bytes))?;
            decoder.set_limits(limits)?;
            let frame = decoder
                .into_frames()
                .next()
                .transpose()?
                .ok_or_else(|| anyhow::anyhow!("Empty GIF"))?;
            image::DynamicImage::ImageRgba8(frame.into_buffer())
        }
        ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP => {
            let mut reader = ImageReader::with_format(Cursor::new(&bytes), format);
            reader.limits(limits);
            reader.decode()?
        }
        ImageFormat::Avif => wic::decode(&bytes)?,
        _ => anyhow::bail!("Unsupported background type"),
    };
    let image = if image.width() > extent || image.height() > extent {
        image.thumbnail(extent, extent)
    } else {
        image
    };
    let frame = ImageFrame::from_rgba(image.into_rgba8(), Duration::ZERO)?;
    Ok(RenderImage::from_frames([frame]))
}

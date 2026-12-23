use super::*;
use crate::layout_storage;
use mt_app::{profile::BACKGROUND_DIRECTORY, screens::background_source};
use std::{collections::VecDeque, path::Path, sync::Arc, time::Duration};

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
        let read = cx.background_executor().spawn(async move {
            let pixels =
                layout_storage::backgrounds::decode(&directory, &image_source, extent).ok()?;
            let frame = ImageFrame::from_rgba(pixels, Duration::ZERO).ok()?;
            Some(Arc::new(RenderImage::from_frames([frame])))
        });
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

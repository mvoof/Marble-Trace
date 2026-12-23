use super::*;
use anyhow::Context as _;
use mt_app::screens::{IncomingLayout, MAX_LAYOUT_BYTES};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

impl Layouts {
    pub(super) fn import_file(&mut self, cx: &mut Context<Self>) {
        if self.file_busy {
            return;
        }
        self.begin_file(cx);
        let paths = pick_file(self.catalog.text("layoutList.import"), cx);
        cx.spawn(async move |owner, cx| {
            let result = async {
                let Some(path) = picked_path(paths.await??) else {
                    return Ok(None);
                };
                cx.background_executor()
                    .spawn(async move { read_layout(&path).map(Some) })
                    .await
            }
            .await;
            let _ = owner.update(cx, |editor, cx| {
                editor.file_busy = false;
                match result {
                    Ok(Some(layout)) => {
                        let name = layout.name().to_owned();
                        let id = uuid::Uuid::new_v4().to_string();
                        if editor.perform(
                            Box::new(move |screens| screens.add_imported(layout, &id, timestamp())),
                            cx,
                        ) {
                            editor.success =
                                Some(editor.message("layoutList.imported", "name", &name));
                        }
                    }
                    Ok(None) => {}
                    Err(error) => editor.file_error("layoutList.importFailed", error),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn export_file(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.file_busy {
            return;
        }
        self.begin_file(cx);
        let Some((name, bytes)) = ({
            let screens = self.screens.borrow();
            screens
                .layout(id)
                .map(|layout| (layout.name.clone(), screens.export_layout(id)))
        }) else {
            self.file_busy = false;
            return;
        };
        let directory = self.directory.join("layouts");
        let work = cx
            .background_executor()
            .spawn(async move { write_layout(&directory, &name, &bytes?) });
        cx.spawn(async move |owner, cx| {
            let result = work.await;
            let _ = owner.update(cx, |editor, cx| {
                editor.file_busy = false;
                match result {
                    Ok(path) => {
                        cx.reveal_path(&path);
                        editor.success = Some(editor.message(
                            "layoutList.exported",
                            "path",
                            &path.display().to_string(),
                        ));
                    }
                    Err(error) => editor.file_error("layoutList.exportFailed", error),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn copy_layout(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.file_busy {
            return;
        }
        let sources = {
            let screens = self.screens.borrow();
            let Some(layout) = screens.layout(id) else {
                return;
            };
            layout
                .monitors
                .iter()
                .filter_map(|screen| {
                    mt_app::screens::background_source(layout, screen).map(str::to_owned)
                })
                .collect::<HashSet<_>>()
        };
        self.begin_file(cx);
        let id = id.to_owned();
        let directory = self.backgrounds.directory().to_owned();
        let destination = directory.clone();
        let work = cx.background_executor().spawn(async move {
            let mut failed = false;
            let copies = sources
                .into_iter()
                .filter_map(
                    |source| match backgrounds::copy_background(&destination, &source) {
                        Ok(copy) => Some((source, copy)),
                        Err(error) => {
                            eprintln!("Skip unavailable layout background: {error}");
                            failed = true;
                            None
                        }
                    },
                )
                .collect::<HashMap<_, _>>();
            (copies, failed)
        });
        cx.spawn(async move |owner, cx| {
            let (copies, failed) = work.await;
            let mut used = HashSet::new();
            let _ = owner.update(cx, |editor, cx| {
                editor.file_busy = false;
                let id_new = uuid::Uuid::new_v4().to_string();
                let stored_id = id_new.clone();
                let lookup = copies.clone();
                if editor.perform(
                    Box::new(move |screens| {
                        screens
                            .clone_layout(&id, &stored_id, timestamp(), |source, _| {
                                lookup.get(source).cloned()
                            })
                            .map(|_| ())
                    }),
                    cx,
                ) {
                    let screens = editor.screens.borrow();
                    if let Some(layout) = screens.layout(&id_new) {
                        used.extend(layout.monitors.iter().filter_map(|screen| {
                            mt_app::screens::background_source(layout, screen).map(str::to_owned)
                        }));
                    }
                    if failed {
                        editor.error =
                            Some(editor.catalog.text("layoutList.copyBackgroundSkipped"));
                    }
                }
                cx.notify();
            });
            let unused = copies
                .into_iter()
                .filter_map(|(source, copy)| {
                    (source != copy && !used.contains(&copy)).then_some(copy)
                })
                .collect::<Vec<_>>();
            if !unused.is_empty() {
                cx.background_executor()
                    .spawn(async move {
                        for copy in unused {
                            if let Err(error) = fs::remove_file(directory.join(copy)) {
                                eprintln!("Remove uninstalled background: {error}");
                            }
                        }
                    })
                    .await;
            }
        })
        .detach();
    }

    pub(super) fn confirm_delete_layout(&mut self, id: String, cx: &mut Context<Self>) {
        if !self.file_busy {
            self.confirmation = Some(Confirmation {
                title: self.catalog.text("layoutList.deleteLayoutConfirmTitle"),
                action: "layoutList.delete",
                edit: Box::new(move |screens| screens.remove_layout(&id)),
            });
            cx.notify();
        }
    }

    pub(super) fn set_image(
        &mut self,
        target: ScreenId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.file_busy {
            return;
        }
        self.begin_file(cx);
        let directory = self.backgrounds.directory().to_owned();
        let paths = pick_file(self.catalog.text("layoutEditor.setBackgroundTooltip"), cx);
        cx.spawn_in(window, async move |owner, cx| {
            let result = async {
                let Some(path) = picked_path(paths.await??) else {
                    return Ok(None);
                };
                let directory = directory.clone();
                cx.background_executor()
                    .spawn(
                        async move { backgrounds::install_background(&directory, &path).map(Some) },
                    )
                    .await
            }
            .await;
            let mut unused = result.as_ref().ok().and_then(|name| name.clone());
            let _ = cx.update(|window, cx| {
                let _ = owner.update(cx, |editor, cx| {
                    editor.file_busy = false;
                    match &result {
                        Ok(Some(name)) => {
                            if editor.commit_image(target, Some(name.clone()), window, cx) {
                                unused = None;
                            }
                        }
                        Ok(None) => {}
                        Err(error) => editor.error = Some(error.to_string()),
                    }
                    cx.notify();
                });
            });
            if let Some(name) = unused {
                cx.background_executor()
                    .spawn(async move {
                        if let Err(error) = fs::remove_file(directory.join(name)) {
                            eprintln!("Remove uninstalled background: {error}");
                        }
                    })
                    .await;
            }
        })
        .detach();
    }

    pub(super) fn commit_image(
        &mut self,
        target: ScreenId,
        source: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let previous = self.screens.borrow().background(&target).map(str::to_owned);
        if !self.perform(
            Box::new(move |screens| screens.set_background(&target, source)),
            cx,
        ) {
            return false;
        }
        if let Some(previous) = previous {
            self.backgrounds.invalidate(&previous, window, cx);
        }
        true
    }

    fn begin_file(&mut self, cx: &mut Context<Self>) {
        self.file_busy = true;
        self.error = None;
        self.success = None;
        cx.notify();
    }

    fn file_error(&mut self, key: &str, error: anyhow::Error) {
        self.error = Some(format!("{}\n{error:#}", self.catalog.text(key)));
    }

    pub(super) fn message(&self, key: &str, field: &str, value: &str) -> String {
        let mut args = mt_design::FluentArgs::new();
        args.set(field, value);
        self.catalog.format(key, &args)
    }
}

fn pick_file(
    title: String,
    cx: &App,
) -> futures::channel::oneshot::Receiver<anyhow::Result<Option<Vec<PathBuf>>>> {
    cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: Some(title.into()),
    })
}

fn picked_path(paths: Option<Vec<PathBuf>>) -> Option<PathBuf> {
    paths?.into_iter().next()
}

fn read_layout(path: &Path) -> anyhow::Result<IncomingLayout> {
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

fn write_layout(directory: &Path, name: &str, bytes: &[u8]) -> anyhow::Result<PathBuf> {
    // SAFETY: GetLocalTime returns a value with no borrowed data.
    let local = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    let stem = format!(
        "{}-{:04}-{:02}-{:02}_{:02}-{:02}-{:02}-{:03}",
        file_stem(name),
        local.wYear,
        local.wMonth,
        local.wDay,
        local.wHour,
        local.wMinute,
        local.wSecond,
        local.wMilliseconds,
    );
    fs::create_dir_all(directory)?;
    let mut file = tempfile::NamedTempFile::new_in(directory)?;
    file.write_all(bytes)?;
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

fn timestamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|duration| u64::try_from(duration.as_millis()).ok())
        .unwrap_or_default()
}

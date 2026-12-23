use super::*;
use crate::layout_storage::{backgrounds, read_layout, timestamp, write_layout};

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
                            editor.file_notice(
                                editor.message("layoutList.imported", "name", &name),
                                false,
                                cx,
                            );
                        }
                    }
                    Ok(None) => {}
                    Err(error) => editor.file_error("layoutList.importFailed", error, cx),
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
        let Some(layout) = self.screens.borrow().layout(id).cloned() else {
            self.file_busy = false;
            return;
        };
        let directory = self.directory.join("layouts");
        let work = cx
            .background_executor()
            .spawn(async move { write_layout(&directory, layout) });
        cx.spawn(async move |owner, cx| {
            let result = work.await;
            let _ = owner.update(cx, |editor, cx| {
                editor.file_busy = false;
                match result {
                    Ok(path) => {
                        cx.reveal_path(&path);
                        editor.file_notice(
                            editor.message(
                                "layoutList.exported",
                                "path",
                                &path.display().to_string(),
                            ),
                            false,
                            cx,
                        );
                    }
                    Err(error) => editor.file_error("layoutList.exportFailed", error, cx),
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
        let Some(layout) = self.screens.borrow().layout(id).cloned() else {
            return;
        };
        self.begin_file(cx);
        let id = id.to_owned();
        let directory = self.backgrounds.directory().to_owned();
        let work = cx.background_executor().spawn(async move {
            std::sync::Arc::new(backgrounds::PreparedCopies::prepare(directory, &layout))
        });
        cx.spawn(async move |owner, cx| {
            let copies = work.await;
            let mut used = HashSet::new();
            let _ = owner.update(cx, |editor, cx| {
                editor.file_busy = false;
                let new_id = uuid::Uuid::new_v4().to_string();
                let stored_id = new_id.clone();
                let files = copies.clone();
                if editor.perform(
                    Box::new(move |screens| files.apply(screens, &id, &stored_id, timestamp())),
                    cx,
                ) {
                    used = copies.installed(&editor.screens.borrow(), &new_id);
                    if copies.skipped {
                        editor.file_notice(
                            editor.catalog.text("layoutList.copyBackgroundSkipped"),
                            true,
                            cx,
                        );
                    }
                }
                cx.notify();
            });
            cx.background_executor()
                .spawn(async move { copies.cleanup(&used) })
                .await;
        })
        .detach();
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
                        Err(error) => editor.file_notice(error.to_string(), true, cx),
                    }
                    cx.notify();
                });
            });
            if let Some(name) = unused {
                cx.background_executor()
                    .spawn(async move {
                        backgrounds::remove_uninstalled(&directory, &name);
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

    fn file_error(&mut self, key: &str, error: anyhow::Error, cx: &mut Context<Self>) {
        self.file_notice(format!("{}\n{error:#}", self.catalog.text(key)), true, cx);
    }

    fn file_notice(&mut self, text: String, error: bool, cx: &mut Context<Self>) {
        self.notice_sequence = self.notice_sequence.wrapping_add(1);
        let sequence = self.notice_sequence;
        self.file_notice = Some((text, error));
        let timer = cx
            .background_executor()
            .timer(std::time::Duration::from_secs(if error { 5 } else { 3 }));
        cx.spawn(async move |owner, cx| {
            timer.await;
            let _ = owner.update(cx, |editor, cx| {
                if editor.notice_sequence == sequence {
                    editor.file_notice = None;
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn file_toast(&self, window: &Window) -> Option<impl IntoElement + use<>> {
        let (text, error) = self.file_notice.as_ref()?;
        let (icon_kind, tone) = if *error {
            (Icon::CircleAlert, 0xff5a5a)
        } else {
            (Icon::CircleCheck, 0x52c41a)
        };
        let row = mt_ui::line()
            .px(px(12.))
            .py(px(8.))
            .rounded(px(8.))
            .max_w(px(700.))
            .border_1()
            .border_color(rgb(EDGE))
            .bg(rgb(ELEVATED))
            .shadow_lg()
            .child(icon(icon_kind, 16., tone, window))
            .child(div().min_w_0().text_size(px(14.)).child(text.clone()));
        Some(deferred(
            anchored()
                .anchor(gpui::Anchor::TopCenter)
                .position(point(window.viewport_size().width / 2., px(20.)))
                .child(row),
        ))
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

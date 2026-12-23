use super::*;
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

impl Layouts {
    pub(super) fn list_heading(&self, count: u32, window: &Window, cx: &mut Context<Self>) -> Div {
        mt_ui::line()
            .gap(px(8.))
            .child(
                div()
                    .flex_1()
                    .text_sm()
                    .text_color(rgb(MUTED))
                    .child(self.catalog.count("layoutList.layoutsCount", count)),
            )
            .child(self.switch_button(window, cx))
            .child(
                self.button("layout-import", "layoutList.import", false)
                    .px(px(15.))
                    .flex()
                    .flex_row_reverse()
                    .items_center()
                    .gap(px(8.))
                    .child(icon(Icon::Upload, 16., WHITE, window))
                    .aria_disabled(self.file_busy)
                    .on_click(cx.listener(|editor, _, _, cx| editor.import_file(cx))),
            )
            .child(
                self.button("layout-create", "layoutList.newLayout", true)
                    .px(px(16.))
                    .flex()
                    .flex_row_reverse()
                    .items_center()
                    .gap(px(6.))
                    .bg(rgb(WHITE))
                    .text_color(rgb(BACKGROUND))
                    .child(icon(Icon::Plus, 16., BACKGROUND, window))
                    .on_click(cx.listener(|editor, _, window, cx| {
                        editor.begin_create(window, cx);
                    })),
            )
    }

    fn begin_create(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.edit_name(None, "", window, cx);
    }

    pub(super) fn begin_rename(
        &mut self,
        id: String,
        name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.edit_name(Some(id), name, window, cx);
    }

    fn edit_name(
        &mut self,
        id: Option<String>,
        name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.rename_layout_id = id;
        let placeholder = self.catalog.text("layoutList.enterLayoutName");
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(placeholder)
                .default_value(name.to_owned())
        });
        cx.subscribe_in(&input, window, |editor, input, event, _, cx| {
            if editor.new_layout_name.as_ref() != Some(input) {
                return;
            }
            if matches!(event, InputEvent::PressEnter { .. }) {
                editor.submit_create(cx);
            } else {
                cx.notify();
            }
        })
        .detach();
        window.focus(&input.focus_handle(cx), cx);
        self.new_layout_name = Some(input);
        cx.notify();
    }

    fn submit_create(&mut self, cx: &mut Context<Self>) {
        let Some(input) = &self.new_layout_name else {
            return;
        };
        let name = input.read(cx).value().trim().to_owned();
        if name.is_empty() {
            return;
        }
        if let Some(id) = self.rename_layout_id.clone() {
            if self.perform(
                Box::new(move |screens| screens.rename_layout(&id, &name)),
                cx,
            ) {
                self.new_layout_name = None;
                self.rename_layout_id = None;
            }
            return;
        }
        let primary = crate::hud::layout_displays(cx).into_iter().next();
        let id = Uuid::new_v4().to_string();
        let created_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()
            .and_then(|duration| u64::try_from(duration.as_millis()).ok())
            .unwrap_or_default();
        if self.perform(
            Box::new(move |screens| {
                screens.create_layout(
                    &id,
                    &name,
                    created_at,
                    primary
                        .as_ref()
                        .map(|(name, bounds)| (name.as_str(), *bounds)),
                )
            }),
            cx,
        ) {
            self.new_layout_name = None;
        }
    }

    pub(super) fn create_dialog(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<Stateful<Div>> {
        let input = self.new_layout_name.as_ref()?;
        let empty = input.read(cx).value().trim().is_empty();
        let rename = self.rename_layout_id.is_some();
        let title = if rename {
            "layoutList.rename"
        } else {
            "layoutList.createNewLayout"
        };
        let confirm = if rename {
            "layoutList.rename"
        } else {
            "layoutEditor.create"
        };
        Some(
            mt_ui::dialog(
                self.catalog.text(title),
                mt_ui::input::field(input, window, cx).flex_none(),
                mt_ui::line()
                    .child(
                        self.button("layout-create-cancel", "layoutEditor.cancel", false)
                            .on_click(cx.listener(|editor, _, _, cx| {
                                editor.new_layout_name = None;
                                cx.notify();
                            })),
                    )
                    .child(
                        self.button("layout-create-confirm", confirm, !empty)
                            .aria_disabled(empty)
                            .when(empty, |button| button.opacity(0.5).cursor_default())
                            .on_click(cx.listener(|editor, _, _, cx| editor.submit_create(cx))),
                    ),
            )
            .id("layout-create-dialog")
            .on_key_down(cx.listener(|editor, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" {
                    editor.new_layout_name = None;
                    cx.stop_propagation();
                    cx.notify();
                }
            })),
        )
    }
}

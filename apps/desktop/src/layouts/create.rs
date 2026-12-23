use super::*;
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

impl Layouts {
    pub(super) fn list_heading(&self, count: u32, window: &Window, cx: &mut Context<Self>) -> Div {
        mt_ui::line()
            .child(
                div()
                    .flex_1()
                    .text_sm()
                    .text_color(rgb(MUTED))
                    .child(self.catalog.count("layoutList.layoutsCount", count)),
            )
            .child(self.switch_button(cx))
            .child(
                self.button("layout-import", "layoutList.import", false)
                    .aria_disabled(self.file_busy)
                    .on_click(cx.listener(|editor, _, _, cx| editor.import_file(cx))),
            )
            .child(
                self.button("layout-create", "layoutList.newLayout", true)
                    .flex()
                    .flex_row_reverse()
                    .items_center()
                    .gap(px(6.))
                    .bg(rgb(ACCENT))
                    .child(icon(Icon::Plus, 14., WHITE, window))
                    .on_click(cx.listener(|editor, _, window, cx| {
                        editor.begin_create(window, cx);
                    })),
            )
    }

    fn begin_create(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let placeholder = self.catalog.text("layoutList.enterLayoutName");
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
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
        Some(
            mt_ui::dialog(
                self.catalog.text("layoutList.createNewLayout"),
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
                        self.button("layout-create-confirm", "layoutEditor.create", !empty)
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

use super::*;

const CARD_MIN_WIDTH: f32 = 300.;
const CARD_GAP: f32 = 14.;
const PAGE_HORIZONTAL_PADDING: f32 = 52.;
const STRONG_BORDER: u32 = 0x3a3d45;

impl Layouts {
    pub(super) fn layout_cards(
        &mut self,
        width: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let (layouts, live, auto_switch) = {
            let screens = self.screens.borrow();
            (
                screens.layouts().to_vec(),
                screens.active().map(|layout| layout.id.clone()),
                screens.auto_switch_enabled(),
            )
        };
        let available = (width - PAGE_HORIZONTAL_PADDING).max(CARD_MIN_WIDTH);
        let columns = ((available + CARD_GAP) / (CARD_MIN_WIDTH + CARD_GAP))
            .floor()
            .max(1.);
        let width = ((available + CARD_GAP) / columns - CARD_GAP).floor();
        let mut cards = div().flex().flex_wrap().gap(px(CARD_GAP));
        for layout in &layouts {
            let active = live.as_deref() == Some(&layout.id);
            cards = cards.child(self.layout_card(layout, active, auto_switch, width, window, cx));
        }

        div()
            .id("layout-cards")
            .size_full()
            .min_h_0()
            .overflow_y_scroll()
            .pl(px(28.))
            .pr(px(24.))
            .pt(px(14.))
            .pb(px(28.))
            .child(
                self.list_heading(layouts.len() as u32, window, cx)
                    .mb(px(16.)),
            )
            .child(cards)
    }

    fn layout_card(
        &mut self,
        layout: &Layout,
        active: bool,
        auto_switch: bool,
        width: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let edit = layout.id.clone();
        let preview = self
            .thumbnail(layout, width - 26., (width - 26.) / 2., window, cx)
            .rounded(px(6.));
        let monitors = if layout.monitors.is_empty() {
            self.catalog.text("layoutList.noMonitors")
        } else {
            self.catalog
                .count("layoutList.monitorsCount", layout.monitors.len() as u32)
        };
        let widgets = layout
            .monitors
            .iter()
            .flat_map(|screen| &screen.widgets)
            .filter(|widget| widget.enabled)
            .count();
        let pages: usize = layout
            .monitors
            .iter()
            .map(|screen| screen.pages.as_ref().map_or(1, |pages| pages.len().max(1)))
            .sum();
        let metadata = [
            monitors,
            self.catalog
                .count("layoutList.widgetsCount", widgets as u32),
            self.catalog
                .count("layoutEditor.screenPages.count", pages as u32),
        ]
        .join(" · ");

        div()
            .flex()
            .flex_col()
            .p(px(12.))
            .w(px(width))
            .rounded(px(8.))
            .border_1()
            .border_color(rgb(if active { STRONG_BORDER } else { ELEVATED }))
            .bg(rgb(CARD))
            .child(
                div()
                    .id(scoped_id("open-layout-preview", &layout.id))
                    .role(Role::Button)
                    .focusable()
                    .tab_stop(true)
                    .cursor_pointer()
                    .aria_label(format!(
                        "{} {}",
                        self.catalog.text("layoutList.open"),
                        layout.name
                    ))
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(preview)
                    .child(
                        mt_ui::line()
                            .mt(px(6.))
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(14.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(layout.name.clone()),
                            )
                            .when(active, |row| {
                                row.child(
                                    div()
                                        .h(px(20.))
                                        .px(px(8.))
                                        .rounded_full()
                                        .bg(rgb(WHITE))
                                        .text_color(rgb(BACKGROUND))
                                        .flex()
                                        .items_center()
                                        .text_size(px(11.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(self.catalog.text("layoutList.onScreen")),
                                )
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(TEXT_DIM))
                            .child(metadata),
                    )
                    .on_click(
                        cx.listener(move |editor, _, _, cx| editor.open(Some(edit.clone()), cx)),
                    ),
            )
            .child(self.rules_on_card(layout, window, cx))
            .child(self.card_actions(layout, !auto_switch && !active, window, cx))
    }

    fn card_actions(
        &self,
        layout: &Layout,
        manual: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let open = layout.id.clone();
        let active = layout.id.clone();
        let copy = layout.id.clone();
        let export = layout.id.clone();
        let delete = layout.id.clone();
        let rename = layout.id.clone();
        let name = layout.name.clone();
        let label = self.catalog.text("layoutList.open");
        mt_ui::line()
            .mt(px(8.))
            .pt(px(8.))
            .border_t_1()
            .border_color(rgb(ELEVATED))
            .gap(px(2.))
            .child(
                self.card_action(
                    "open-layout",
                    &layout.id,
                    "layoutList.open",
                    Icon::Pencil,
                    false,
                    window,
                )
                .w_auto()
                .px(px(6.))
                .gap(px(5.))
                .child(div().text_size(px(12.)).child(label))
                .on_click(cx.listener(move |editor, _, _, cx| editor.open(Some(open.clone()), cx))),
            )
            .when(manual, |row| {
                row.child(
                    self.card_action(
                        "activate-layout",
                        &layout.id,
                        "layoutList.putOnScreen",
                        Icon::Play,
                        false,
                        window,
                    )
                    .on_click(cx.listener(move |editor, _, _, cx| {
                        let id = active.clone();
                        editor.perform(Box::new(move |screens| screens.activate(&id)), cx);
                    })),
                )
            })
            .child(
                self.card_action(
                    "copy-layout",
                    &layout.id,
                    "layoutList.duplicate",
                    Icon::Copy,
                    false,
                    window,
                )
                .aria_disabled(self.file_busy)
                .on_click(cx.listener(move |editor, _, _, cx| editor.copy_layout(&copy, cx))),
            )
            .child(
                self.card_action(
                    "rename-layout",
                    &layout.id,
                    "layoutList.rename",
                    Icon::Type,
                    false,
                    window,
                )
                .on_click(cx.listener(move |editor, _, window, cx| {
                    editor.begin_rename(rename.clone(), &name, window, cx)
                })),
            )
            .child(
                self.card_action(
                    "export-layout",
                    &layout.id,
                    "layoutList.export",
                    Icon::Download,
                    false,
                    window,
                )
                .aria_disabled(self.file_busy)
                .on_click(cx.listener(move |editor, _, _, cx| editor.export_file(&export, cx))),
            )
            .child(div().flex_1())
            .child(
                self.card_action(
                    "delete-layout",
                    &layout.id,
                    "layoutList.delete",
                    Icon::Trash,
                    true,
                    window,
                )
                .aria_disabled(self.file_busy)
                .on_click(cx.listener(move |editor, event: &ClickEvent, _, cx| {
                    editor.confirm_delete_layout(delete.clone(), event.position(), cx)
                })),
            )
    }

    fn card_action(
        &self,
        scope: &str,
        id: &str,
        key: &str,
        glyph: Icon,
        danger: bool,
        window: &Window,
    ) -> Stateful<Div> {
        let title = self.catalog.text(key);
        div()
            .id(scoped_id(scope, id))
            .role(Role::Button)
            .aria_label(title.clone())
            .focusable()
            .tab_stop(true)
            .size(px(24.))
            .rounded(px(4.))
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_center()
            .hover(|style| style.bg(rgb(EDGE)))
            .text_color(rgb(WHITE))
            .child(icon(
                glyph,
                14.,
                if danger { 0xff5a5a } else { WHITE },
                window,
            ))
            .tooltip(move |_, cx| cx.new(|_| super::TextTooltip(title.clone())).into())
    }
}

impl Layouts {
    pub(super) fn confirm_delete_layout(
        &mut self,
        id: String,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        if !self.file_busy {
            self.delete_layout = Some((id, position));
            cx.notify();
        }
    }

    pub(super) fn delete_popover(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let (id, position) = self.delete_layout.as_ref()?;
        let id = id.clone();
        let card =
            div()
                .id("layout-delete-popover")
                .w(px(272.))
                .p(px(12.))
                .rounded(px(8.))
                .border_1()
                .border_color(rgb(EDGE))
                .bg(rgb(ELEVATED))
                .shadow_lg()
                .occlude()
                .child(
                    mt_ui::line()
                        .items_start()
                        .child(icon(Icon::CircleAlert, 15., 0xfbbf24, window))
                        .child(
                            div()
                                .min_w_0()
                                .flex_1()
                                .text_size(px(13.))
                                .child(div().font_weight(FontWeight::SEMIBOLD).child(
                                    self.catalog.text("layoutList.deleteLayoutConfirmTitle"),
                                ))
                                .child(
                                    div().mt(px(4.)).text_color(rgb(MUTED)).child(
                                        self.catalog
                                            .text("layoutList.deleteLayoutConfirmDescription"),
                                    ),
                                ),
                        ),
                )
                .child(
                    mt_ui::line()
                        .justify_end()
                        .mt(px(10.))
                        .gap(px(6.))
                        .child(
                            self.button("cancel-delete-layout", "layoutEditor.cancel", false)
                                .h(px(24.))
                                .text_size(px(12.))
                                .on_click(cx.listener(|editor, _, _, cx| {
                                    editor.delete_layout = None;
                                    cx.notify();
                                })),
                        )
                        .child(
                            self.button("confirm-delete-layout", "layoutEditor.delete", true)
                                .h(px(24.))
                                .text_size(px(12.))
                                .bg(rgb(0xff5a5a))
                                .text_color(rgb(BACKGROUND))
                                .on_click(cx.listener(move |editor, _, window, cx| {
                                    editor.delete_layout = None;
                                    let id = id.clone();
                                    if editor.perform(
                                        Box::new(move |screens| screens.remove_layout(&id)),
                                        cx,
                                    ) {
                                        editor.backgrounds.retain_used(
                                            &editor.screens.borrow(),
                                            window,
                                            cx,
                                        );
                                    }
                                })),
                        ),
                )
                .on_mouse_down_out(cx.listener(|editor, _, _, cx| {
                    editor.delete_layout = None;
                    cx.notify();
                }));
        Some(deferred(
            anchored()
                .position(*position + point(px(-136.), px(16.)))
                .snap_to_window()
                .child(card),
        ))
    }
}

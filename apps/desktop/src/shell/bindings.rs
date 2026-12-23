use std::{cell::RefCell, collections::BTreeMap, rc::Rc, time::Instant};

use gpui::{prelude::*, *};
use mt_app::bindings::Bindings;
use mt_design::{theme::*, Catalog, FluentArgs, Language};
use mt_model::app::{
    hotkeys::{visibility_action_owner, Binding, HotkeyActionSpec, HotkeyKind, APP_OWNER},
    input::InputDevice,
};
use mt_ui::input::{self, InputEvent, InputState};

use super::icons::{icon, Icon};
use crate::hud::SharedScreens;

const CONFLICT: u32 = 0xf59e0b;
const AMBER: u32 = 0xd89614;
const AMBER_BG: u32 = 0x2b2111;
const GREEN: u32 = 0x52c41a;
const GREEN_BG: u32 = 0x162312;
const BUTTON_EDGE: u32 = 0x3b4469;
const RED: u32 = 0xdc4446;
const SIDE_BY_SIDE: Pixels = px(1000.);
const SEARCH_WIDTH: Pixels = px(240.);

#[derive(Clone, Debug)]
pub enum Edit {
    Capture(bool),
    Add(String, Binding),
    Remove(String, Binding),
    Reset,
}

#[derive(Clone)]
enum Capture {
    Search,
    Action(String),
}

pub struct BindingsPage {
    pub model: Rc<RefCell<Bindings>>,
    screens: Option<SharedScreens>,
    catalog: Catalog,
    edit: Box<dyn Fn(Edit)>,
    field: Entity<InputState>,
    capture: Option<Capture>,
    key_search: Option<Binding>,
    filtered: Option<String>,
    reset: bool,
    errors: BTreeMap<String, String>,
}

impl BindingsPage {
    pub fn new(
        model: Rc<RefCell<Bindings>>,
        screens: Option<SharedScreens>,
        language: Language,
        edit: impl Fn(Edit) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let field = cx.new(|cx| InputState::new(window, cx));
        cx.subscribe(&field, |page, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                page.key_search = None;
                cx.notify();
            }
        })
        .detach();
        Self {
            model,
            screens,
            edit: Box::new(edit),
            field,
            catalog: Catalog::new(language),
            capture: None,
            key_search: None,
            filtered: None,
            reset: false,
            errors: BTreeMap::new(),
        }
    }

    pub fn localize(&mut self, language: Language, cx: &mut Context<Self>) {
        if self.catalog.language() != language {
            self.catalog = Catalog::new(language);
            cx.notify();
        }
    }

    pub fn filter_widget(&mut self, widget: String, cx: &mut Context<Self>) {
        self.filtered = Some(widget);
        cx.notify();
    }

    pub fn clear_widget_filter(&mut self, cx: &mut Context<Self>) {
        if self.filtered.take().is_some() {
            cx.notify();
        }
    }

    fn listen(&mut self, target: Capture, cx: &mut Context<Self>) {
        self.capture = Some(target);
        (self.edit)(Edit::Capture(true));
        cx.notify();
    }

    pub fn cancel(&mut self, cx: &mut Context<Self>) {
        if self.capture.take().is_some() {
            (self.edit)(Edit::Capture(false));
            cx.notify();
        }
        if self.reset {
            self.reset = false;
            cx.notify();
        }
    }

    pub fn captured(
        &mut self,
        binding: Binding,
        focus_search: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.capture.take() {
            Some(Capture::Action(id)) => (self.edit)(Edit::Add(id, binding)),
            Some(Capture::Search) => {
                let text = self.binding_label(&binding, &self.model.borrow().devices());
                self.field
                    .update(cx, |field, cx| field.set_value(text, window, cx));
                self.key_search = Some(binding);
            }
            None => {}
        }
        if focus_search {
            let focus = self.field.focus_handle(cx);
            window.focus(&focus, cx);
        }
        (self.edit)(Edit::Capture(false));
        cx.notify();
    }

    pub fn registration_errors(
        &mut self,
        errors: BTreeMap<String, String>,
        cx: &mut Context<Self>,
    ) {
        self.errors = errors;
        cx.notify();
    }

    pub fn search(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let selected = matches!(self.capture, Some(Capture::Search));
        let placeholder = self.catalog.text(if selected {
            "bindings.searchPressKey"
        } else {
            "bindings.searchPlaceholder"
        });
        let empty = self.field.read(cx).value().is_empty();
        let by_key = self.catalog.text("bindings.searchByKey");
        div()
            .flex()
            .gap(px(8.))
            .items_center()
            .text_size(px(13.))
            .child(
                div()
                    .relative()
                    .w(SEARCH_WIDTH)
                    .child(input::field(&self.field, window, cx))
                    .when(empty, |input| {
                        input.child(
                            div()
                                .absolute()
                                .left(px(12.))
                                .top(px(7.))
                                .text_color(rgb(TEXT_DIM))
                                .child(placeholder),
                        )
                    })
                    .when(!empty, |input| {
                        input.child(
                            icon_button(
                                "clear-binding-search",
                                self.catalog.text("bindings.clearSearch"),
                                Icon::Close,
                                window,
                            )
                            .absolute()
                            .right(px(9.))
                            .top(px(9.))
                            .size(px(14.))
                            .rounded_full()
                            .bg(rgb(RAISED))
                            .on_click(cx.listener(
                                |page, _, window, cx| {
                                    page.cancel(cx);
                                    page.key_search = None;
                                    page.field
                                        .update(cx, |field, cx| field.set_value("", window, cx));
                                    cx.notify();
                                },
                            )),
                        )
                    }),
            )
            .child(
                div()
                    .id("search-bindings-key")
                    .role(Role::Button)
                    .aria_label(by_key.clone())
                    .focusable()
                    .tab_stop(true)
                    .cursor_pointer()
                    .flex()
                    .h(px(24.))
                    .items_center()
                    .gap_2()
                    .px(px(7.))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(rgb(BUTTON_EDGE))
                    .bg(rgb(if selected { TRACK } else { CARD }))
                    .hover(|style| style.bg(rgb(ELEVATED)))
                    .child(icon(Icon::Keyboard, 14., WHITE, window))
                    .child(by_key)
                    .on_click(cx.listener(move |page, _, _, cx| {
                        if selected {
                            page.cancel(cx);
                        } else {
                            page.listen(Capture::Search, cx);
                        }
                    })),
            )
    }

    pub fn modal(&self, window: &Window, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let Some(Capture::Action(id)) = &self.capture else {
            return None;
        };
        let model = self.model.borrow();
        let action = model.entries().iter().find(|action| action.id == *id)?;
        Some(
            div()
                .id("bindings-modal-scrim")
                .absolute()
                .inset_0()
                .bg(rgba(0x00000073))
                .occlude()
                .flex()
                .justify_center()
                .items_start()
                .pt(px(100.))
                .on_click(cx.listener(|page, _, _, cx| page.cancel(cx)))
                .child(
                    div()
                        .id("binding-capture-dialog")
                        .w(px(520.))
                        .max_w_full()
                        .bg(rgb(ELEVATED))
                        .rounded(px(8.))
                        .px(px(24.))
                        .pt(px(20.))
                        .pb(px(32.))
                        .shadow_lg()
                        .on_click(|_, _, cx| cx.stop_propagation())
                        .child(
                            div()
                                .flex()
                                .justify_between()
                                .items_center()
                                .mb_2()
                                .child(
                                    div()
                                        .text_size(px(16.))
                                        .line_height(px(25.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(self.catalog.text("bindings.captureTitle")),
                                )
                                .child(
                                    icon_button(
                                        "close-binding-dialog",
                                        self.catalog.text("appHeader.window.close"),
                                        Icon::Close,
                                        window,
                                    )
                                    .size(px(20.))
                                    .on_click(cx.listener(|page, _, _, cx| page.cancel(cx))),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(15.))
                                .line_height(px(23.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .mb_2()
                                .child(self.action_label(action, &model)),
                        )
                        .child(
                            hint(self.catalog.text("bindings.captureHint"))
                                .text_size(px(13.))
                                .line_height(px(20.4)),
                        ),
                ),
        )
    }

    fn reset_control(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let text = self.catalog.text("bindings.resetAll");
        div()
            .relative()
            .child(
                div()
                    .id("reset-bindings")
                    .role(Role::Button)
                    .aria_label(text.clone())
                    .focusable()
                    .tab_stop(true)
                    .cursor_pointer()
                    .text_color(rgb(RED))
                    .text_size(px(14.))
                    .font_weight(FontWeight::NORMAL)
                    .px_2()
                    .h(px(24.))
                    .flex()
                    .items_center()
                    .child(text)
                    .on_click(cx.listener(|page, _, _, cx| {
                        page.reset = !page.reset;
                        cx.notify();
                    })),
            )
            .when(self.reset, |button| {
                button.child(
                    deferred(
                        div()
                            .id("reset-bindings-confirmation")
                            .absolute()
                            .bottom(px(36.))
                            .right(px(-94.))
                            .w(px(262.))
                            .p_3()
                            .bg(rgb(ELEVATED))
                            .rounded(px(6.))
                            .shadow_lg()
                            .occlude()
                            .on_mouse_down_out(cx.listener(|page, _, _, cx| {
                                page.reset = false;
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .mb_2()
                                    .text_size(px(14.))
                                    .font_weight(FontWeight::NORMAL)
                                    .child(icon(Icon::CircleAlert, 14., AMBER, window))
                                    .child(self.catalog.text("bindings.resetConfirm")),
                            )
                            .child(
                                div()
                                    .flex()
                                    .justify_end()
                                    .gap_2()
                                    .child(
                                        mt_ui::button(
                                            "cancel-reset-bindings",
                                            self.catalog.text("shell.cancel"),
                                            false,
                                        )
                                        .on_click(cx.listener(|page, _, _, cx| page.cancel(cx))),
                                    )
                                    .child(
                                        mt_ui::button(
                                            "confirm-reset-bindings",
                                            self.catalog.text("bindings.confirmReset"),
                                            true,
                                        )
                                        .on_click(
                                            cx.listener(|page, _, _, cx| {
                                                page.reset = false;
                                                (page.edit)(Edit::Reset);
                                                cx.notify();
                                            }),
                                        ),
                                    ),
                            ),
                    )
                    .with_priority(2),
                )
            })
    }

    pub fn summary(
        &self,
        kind: &str,
        window: &Window,
        cx: &mut Context<Self>,
        open: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Div {
        let model = self.model.borrow();
        let devices = model.devices();
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .mb_1()
                    .child(hint(self.catalog.text("widgetSettings.hotkeysShared")))
                    .child(
                        mt_ui::button(
                            "open-widget-hotkeys",
                            self.catalog.text("widgetSettings.hotkeysChange"),
                            false,
                        )
                        .on_click(move |_, window, cx| open(window, cx)),
                    ),
            )
            .children(
                model
                    .entries()
                    .iter()
                    .filter(|action| action.owner == kind)
                    .map(|action| self.row(action, &model, &devices, None, window, cx)),
            )
    }

    fn action_label(&self, action: &HotkeyActionSpec, model: &Bindings) -> String {
        let mut args = FluentArgs::new();
        args.set("widget", self.owner_label(&action.owner));
        let label = self
            .catalog
            .format(&format!("bindings.actions.{}", action.label_key), &args);
        model
            .target_label(&action.id)
            .map_or_else(|| label.clone(), |target| format!("{label} · {target}"))
    }

    fn owner_label(&self, owner: &str) -> String {
        match owner {
            APP_OWNER => self.catalog.text("bindings.groups.app"),
            "abs" => "ABS".into(),
            "drs" => "DRS".into(),
            "g-meter" => "G-Meter".into(),
            "rpm-lights" => "RPM Lights".into(),
            "led-flags" => "LED Flags".into(),
            "wheel-to-wheel" => "Wheel to Wheel".into(),
            _ => crate::widgets::Widgets::title(owner),
        }
    }

    pub(super) fn binding_label(&self, binding: &Binding, devices: &[InputDevice]) -> String {
        let (device_id, button) = match binding {
            Binding::Keyboard { accelerator } => return accelerator.clone(),
            Binding::Device { device_id, button } => (device_id, button),
        };
        let device = devices
            .iter()
            .find(|device| device.id == *device_id)
            .map_or_else(
                || self.catalog.text("bindings.chip.unknownDevice"),
                |device| device.product_name.clone(),
            );
        let mut args = FluentArgs::new();
        let pov = mt_input::dinput::POV_BUTTON_BASE;
        let label = if *button >= pov {
            let index = button - pov;
            args.set("hat", index / 4 + 1);
            args.set(
                "direction",
                self.catalog
                    .text(&format!("bindings.chip.direction.{}", index % 4)),
            );
            self.catalog.format("bindings.chip.hat", &args)
        } else {
            args.set("button", button + 1);
            self.catalog.format("bindings.chip.button", &args)
        };
        format!("{device} · {label}")
    }

    fn row(
        &self,
        action: &HotkeyActionSpec,
        model: &Bindings,
        devices: &[InputDevice],
        index: Option<usize>,

        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let summary = index.is_none();
        let bindings = model.bindings_for(&action.id);
        let id = action.id.clone();
        let mut row = div()
            .id(SharedString::from(id.clone()))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(if summary { 12. } else { 16. }))
            .text_size(px(13.))
            .when(index.is_some_and(|index| index > 0), |row| {
                row.mt_2().pt_2().border_t_1().border_color(rgb(ELEVATED))
            })
            .child(div().min_w_0().child(self.action_label(action, model)));
        let mut chips = div()
            .flex()
            .flex_wrap()
            .justify_end()
            .items_center()
            .gap(px(6.));
        if bindings.is_empty() {
            chips =
                chips.child(hint(self.catalog.text("bindings.unbound")).text_color(rgb(TEXT_DIM)));
        }
        for (index, binding) in bindings.iter().enumerate() {
            let conflicts = model.conflicts(&id, binding);
            let offline = matches!(binding, Binding::Device { device_id, .. } if !devices.iter().any(|device| device.id == *device_id && device.connected));
            let registration = match binding {
                Binding::Keyboard { accelerator } => self.errors.get(accelerator),
                Binding::Device { .. } => None,
            };
            let game = action.kind == HotkeyKind::Sim
                || conflicts
                    .iter()
                    .any(|action| action.kind == HotkeyKind::Sim);
            let label = self.binding_label(binding, devices);
            let color = if registration.is_some() || (!conflicts.is_empty() && game) {
                RED
            } else if !conflicts.is_empty() {
                CONFLICT
            } else if offline {
                MUTED
            } else {
                WHITE
            };
            let mut messages = Vec::new();
            if !conflicts.is_empty() {
                let mut args = FluentArgs::new();
                args.set(
                    "actions",
                    conflicts
                        .iter()
                        .map(|action| self.action_label(action, model))
                        .collect::<Vec<_>>()
                        .join(", "),
                );
                messages.push(self.catalog.format("bindings.conflictWith", &args));
            }
            if offline {
                messages.push(self.catalog.text("bindings.deviceOffline"));
            }
            if let Some(error) = registration {
                let mut args = FluentArgs::new();
                args.set("key", label.clone());
                let message = self.catalog.format("bindings.registrationFailed", &args);
                messages.push(if error.is_empty() {
                    message
                } else {
                    format!("{message} {error}")
                });
            }
            let id = id.clone();
            let binding = binding.clone();
            let message = SharedString::from(messages.join("\n"));
            chips = chips.child(
                div()
                    .id(("binding-chip", index))
                    .flex()
                    .items_center()
                    .gap(px(if summary { 4. } else { 6. }))
                    .py(px(if summary { 2. } else { 3. }))
                    .px(px(if summary { 8. } else { 10. }))
                    .rounded(px(if summary { 4. } else { 6. }))
                    .border_1()
                    .border_color(rgb(if color == WHITE || offline {
                        EDGE
                    } else {
                        color
                    }))
                    .bg(rgb(if summary { BACKGROUND } else { RAISED }))
                    .text_color(rgb(if !conflicts.is_empty() {
                        CONFLICT
                    } else {
                        color
                    }))
                    .text_size(px(if summary { 11. } else { 12. }))
                    .font_family("JetBrains Mono")
                    .when(!message.is_empty(), |chip| {
                        chip.tooltip(move |_, cx| {
                            let message = message.clone();
                            cx.new(|_| super::header::Tooltip(message)).into()
                        })
                    })
                    .child(label)
                    .child(
                        icon_button(
                            ("remove-binding", index),
                            self.catalog.text("bindings.removeBinding"),
                            Icon::Close,
                            window,
                        )
                        .on_click(cx.listener(move |page, _, _, _| {
                            (page.edit)(Edit::Remove(id.clone(), binding.clone()))
                        })),
                    ),
            );
        }
        row = row.child(
            chips.child(
                icon_button(
                    "add-binding",
                    self.catalog.text("bindings.addBinding"),
                    Icon::Plus,
                    window,
                )
                .rounded(px(6.))
                .border_1()
                .border_color(rgb(BUTTON_EDGE))
                .bg(rgb(CARD))
                .w(px(24.))
                .h(px(24.))
                .on_click(
                    cx.listener(move |page, _, _, cx| page.listen(Capture::Action(id.clone()), cx)),
                ),
            ),
        );
        row
    }

    fn devices(&self, devices: &[InputDevice]) -> Div {
        let mut body = div().child(hint(self.catalog.text("bindings.devicesIntro")).mb(px(16.)));
        if devices.is_empty() {
            body = body.child(hint(self.catalog.text("bindings.noDevices")));
        }
        for device in devices {
            let mut args = FluentArgs::new();
            args.set("vendor", format!("{:04x}", device.vendor_id));
            args.set("product", format!("{:04x}", device.product_id));
            args.set("buttons", device.button_count);
            let status = self.catalog.text(if device.connected {
                "bindings.deviceConnected"
            } else {
                "bindings.deviceOfflineTag"
            });
            body = body.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .mt_3()
                    .pt_3()
                    .border_t_1()
                    .border_color(rgb(ELEVATED))
                    .child(
                        div()
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .line_height(px(20.4))
                                    .child(device.product_name.clone()),
                            )
                            .child(
                                hint(self.catalog.format("bindings.deviceMeta", &args))
                                    .text_color(rgb(TEXT_DIM))
                                    .text_size(px(11.))
                                    .line_height(px(17.3))
                                    .font_family("JetBrains Mono"),
                            ),
                    )
                    .child(tag(
                        status,
                        if device.connected { GREEN } else { MUTED },
                        if device.connected { GREEN_BG } else { RAISED },
                    )),
            );
        }
        card(self.catalog.text("bindings.devicesTitle"), None, body)
    }
}

impl Render for BindingsPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let model = self.model.borrow();
        let devices = model.devices();
        let query = self.field.read(cx).value().trim().to_lowercase();
        let mut groups = BTreeMap::<String, Vec<&HotkeyActionSpec>>::new();
        for action in model.entries() {
            if self
                .filtered
                .as_ref()
                .is_some_and(|filter| *filter != action.owner)
            {
                continue;
            }
            let assigned = model.bindings_for(&action.id);
            let matches = self.key_search.as_ref().map_or_else(
                || {
                    query.is_empty()
                        || self
                            .action_label(action, &model)
                            .to_lowercase()
                            .contains(&query)
                        || assigned.iter().any(|binding| {
                            self.binding_label(binding, &devices)
                                .to_lowercase()
                                .contains(&query)
                        })
                },
                |binding| assigned.contains(binding),
            );
            if matches {
                groups.entry(action.owner.clone()).or_default().push(action);
            }
        }
        let reset = self.reset_control(window, cx);
        let mut body = div().child(hint(self.catalog.text("bindings.intro")).mb(px(16.)));
        if let Some(widget) = &self.filtered {
            let mut args = FluentArgs::new();
            args.set("widget", self.owner_label(widget));
            body = body.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .mb_4()
                    .child(hint(self.catalog.format("bindings.filteredTo", &args)))
                    .child(
                        mt_ui::button("all-bindings", self.catalog.text("bindings.showAll"), false)
                            .on_click(cx.listener(|page, _, _, cx| {
                                page.clear_widget_filter(cx);
                            })),
                    ),
            );
        }
        if groups.is_empty() {
            let no_results = if let Some(binding) = &self.key_search {
                let mut args = FluentArgs::new();
                args.set("key", self.binding_label(binding, &devices));
                self.catalog.format("bindings.keyIsFree", &args)
            } else {
                self.catalog.text("bindings.noMatches")
            };
            body = body.child(hint(no_results));
        }
        let screens = self.screens.as_ref().map(|screens| screens.borrow());
        let mut groups = groups.into_iter().collect::<Vec<_>>();
        groups
            .sort_by_key(|(owner, _)| (owner != APP_OWNER, self.owner_label(owner).to_lowercase()));
        for (group_index, (owner, mut actions)) in groups.into_iter().enumerate() {
            actions.sort_by_key(|action| visibility_action_owner(&action.id).is_none());
            let mut args = FluentArgs::new();
            args.set(
                "bound",
                actions
                    .iter()
                    .filter(|action| !model.bindings_for(&action.id).is_empty())
                    .count(),
            );
            args.set("total", actions.len());
            let inactive = owner != APP_OWNER
                && !Bindings::on_screen(screens.as_deref(), &owner, Instant::now());
            let rows = actions
                .iter()
                .enumerate()
                .map(|(index, action)| self.row(action, &model, &devices, Some(index), window, cx));
            body = body.child(
                div()
                    .when(group_index > 0, |group| group.mt(px(32.)))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .pb_2()
                            .child(
                                div()
                                    .text_size(px(16.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(self.owner_label(&owner)),
                            )
                            .child(
                                hint(self.catalog.format("bindings.boundCount", &args))
                                    .ml_auto()
                                    .text_size(px(11.))
                                    .font_family("JetBrains Mono"),
                            )
                            .when(inactive, |title| {
                                title.child(tag(
                                    self.catalog.text("bindings.notInLayout"),
                                    AMBER,
                                    AMBER_BG,
                                ))
                            }),
                    )
                    .child(div().py(px(4.)).children(rows)),
            );
        }
        let wide = window.viewport_size().width > SIDE_BY_SIDE;
        div()
            .flex()
            .gap(px(14.))
            .items_start()
            .when(!wide, |root| root.flex_col())
            .child(
                div()
                    .min_w_0()
                    .when(wide, |pane| pane.flex_grow(1.7).flex_basis(px(0.)))
                    .when(!wide, |pane| pane.w_full())
                    .child(card(self.catalog.text("bindings.title"), Some(reset), body)),
            )
            .child(
                div()
                    .min_w_0()
                    .when(wide, |pane| pane.flex_grow(1.).flex_basis(px(0.)))
                    .when(!wide, |pane| pane.w_full())
                    .child(self.devices(&devices)),
            )
            .into_any_element()
    }
}

fn hint(text: String) -> Div {
    div()
        .text_size(px(12.))
        .line_height(px(18.86))
        .text_color(rgb(MUTED))
        .child(text)
}

fn tag(text: String, color: u32, background: u32) -> Div {
    div()
        .px(px(8.))
        .rounded(px(4.))
        .text_size(px(12.))
        .line_height(px(22.))
        .text_color(rgb(color))
        .bg(rgb(background))
        .child(text)
}

fn card(title: String, action: Option<Div>, content: Div) -> Div {
    div()
        .w_full()
        .rounded(px(10.))
        .border_1()
        .border_color(rgb(ELEVATED))
        .bg(rgba(0x15161acc))
        .child(
            div()
                .flex()
                .min_h(px(if action.is_some() { 48. } else { 46. }))
                .items_center()
                .justify_between()
                .px(px(16.))
                .py(px(12.))
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .border_b_1()
                .border_color(rgb(ELEVATED))
                .child(title)
                .children(action),
        )
        .child(div().px(px(16.)).py(px(14.)).child(content))
}

fn icon_button(
    id: impl Into<ElementId>,
    title: String,
    glyph: Icon,
    window: &Window,
) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(title)
        .focusable()
        .tab_stop(true)
        .cursor_pointer()
        .flex()
        .justify_center()
        .items_center()
        .hover(|style| style.bg(rgb(ELEVATED)))
        .child(icon(glyph, 12., MUTED, window))
}

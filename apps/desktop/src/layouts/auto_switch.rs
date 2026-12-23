use super::*;
use mt_app::screens::{switch_catalogue, AutoRule, RuleContext, SwitchSituation};

const SWITCH_FILL: u32 = 0x11312a;
const SWITCH_GREEN: u32 = 0x19b394;
const PICKER_WIDTH: f32 = 424.;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Selector {
    Class,
    Car,
}

pub(super) struct RuleDraft {
    rule: AutoRule,
    position: Point<Pixels>,
    selector: Option<Selector>,
    search: Entity<InputState>,
    focus: FocusHandle,
}

impl Layouts {
    pub(super) fn switch_button(&self, window: &Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let enabled = self.screens.borrow().auto_switch_enabled();
        let description = self.catalog.text("layoutList.autoSwitch.description");
        let tooltip = if let Some(now) = self.switch_now() {
            format!("{description}\n\n{now}")
        } else {
            description
        };
        self.button("auto-switch-toggle", "layoutList.autoSwitch.title", false)
            .px(px(15.))
            .aria_selected(enabled)
            .flex()
            .flex_row_reverse()
            .items_center()
            .gap(px(8.))
            .child(icon(
                Icon::Repeat,
                16.,
                if enabled { SWITCH_GREEN } else { WHITE },
                window,
            ))
            .when(enabled, |button| {
                button
                    .bg(rgb(SWITCH_FILL))
                    .border_color(rgba(0x19b39499))
                    .text_color(rgb(SWITCH_GREEN))
            })
            .tooltip(move |_, cx| cx.new(|_| TextTooltip(tooltip.clone())).into())
            .on_click(cx.listener(move |editor, _, _, cx| {
                editor.perform(
                    Box::new(move |screens| {
                        screens.set_auto_switch_enabled(!enabled);
                        Ok(())
                    }),
                    cx,
                );
            }))
    }

    fn switch_now(&self) -> Option<String> {
        let screens = self.screens.borrow();
        let situation = screens.situation()?;
        let layout = screens
            .layout_for(situation)
            .and_then(|id| screens.layout(id));
        let target = layout.map_or_else(
            || self.catalog.text("layoutList.autoSwitch.noLayout"),
            |layout| layout.name.clone(),
        );
        let label = self.catalog.text("layoutList.autoSwitch.now");
        if situation.context.is_some() {
            return Some(format!(
                "{label} {} → {target}",
                self.situation_label(situation)
            ));
        }
        Some(format!("{label} {target}"))
    }

    pub(super) fn rules_on_card(
        &self,
        layout: &Layout,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let screens = self.screens.borrow();
        let rules = screens.auto_rules();
        let mut chips = mt_ui::line().min_h(px(22.)).flex_wrap().gap(px(4.));
        let mut assigned = false;
        for rule in rules.iter().filter(|rule| rule.layout_id == layout.id) {
            assigned = true;
            let situation =
                SwitchSituation::new(rule.context, rule.car_id, rule.car_class.as_deref());
            let remove = rule.id.clone();
            let redundant = screens
                .rule_redundant(&rule.id, &self.switch_cars)
                .map(|ids| {
                    if ids.is_empty() {
                        return self.catalog.text("layoutList.autoSwitch.shadowed");
                    }
                    let labels = rules
                        .iter()
                        .filter(|rule| ids.contains(&rule.id))
                        .map(|rule| {
                            self.situation_label(&SwitchSituation::new(
                                rule.context,
                                rule.car_id,
                                rule.car_class.as_deref(),
                            ))
                        })
                        .collect::<Vec<_>>()
                        .join(", ");
                    self.message("layoutList.autoSwitch.redundant", "rules", &labels)
                });
            let (fill, border) = match rule.context {
                Some(RuleContext::Garage) => (0x382b14, 0xe5b82266),
                Some(RuleContext::Practice) => (0x182945, 0x4a85e866),
                Some(RuleContext::Qualify) => (0x2b174d, 0xc49bff66),
                Some(RuleContext::Race) => (SWITCH_FILL, 0x19b39466),
                None => (CARD, 0x2a2c32ff),
            };
            let compact = !screens.auto_switch_enabled() || redundant.is_some();
            let chip = mt_ui::line()
                .id(scoped_id("switch-rule", &rule.id))
                .gap(px(2.))
                .h(px(22.))
                .rounded_full()
                .border_1()
                .bg(rgb(fill))
                .border_color(rgba(border))
                .pl(px(8.))
                .pr(px(2.))
                .text_size(px(11.))
                .text_color(rgb(WHITE))
                .child(self.situation_label(&situation))
                .when(compact, |chip| chip.opacity(0.55).border_dashed())
                .child(
                    self.rule_icon(
                        scoped_id("remove-switch-rule", &rule.id),
                        "layoutList.autoSwitch.removeSituation",
                        Icon::Close,
                        16.,
                        window,
                    )
                    .on_click(cx.listener(move |editor, _, _, cx| {
                        let id = remove.clone();
                        editor.perform(Box::new(move |screens| screens.remove_rule(&id)), cx);
                    })),
                )
                .when_some(redundant, |chip, hint| {
                    chip.tooltip(move |_, cx| cx.new(|_| TextTooltip(hint.clone())).into())
                });
            chips = chips.child(chip);
        }
        if !assigned {
            chips = chips.child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(TEXT_DIM))
                    .child(self.catalog.text("layoutList.notAutoSwitched")),
            );
        }
        let layout_id = layout.id.clone();
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .mt(px(8.))
            .pt(px(8.))
            .border_t_1()
            .border_color(rgb(ELEVATED))
            .child(
                div()
                    .text_size(px(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(TEXT_DIM))
                    .child(
                        self.catalog
                            .text("layoutList.autoSwitch.showWhen")
                            .to_uppercase(),
                    ),
            )
            .child(
                chips.child(
                    self.rule_icon(
                        scoped_id("add-switch-rule", &layout.id),
                        "layoutList.autoSwitch.addSituation",
                        Icon::Plus,
                        24.,
                        window,
                    )
                    .on_click(cx.listener(
                        move |editor, event: &ClickEvent, window, cx| {
                            editor.begin_rule(layout_id.clone(), event.position(), window, cx);
                        },
                    )),
                ),
            )
    }

    fn rule_icon(
        &self,
        id: ElementId,
        key: &str,
        glyph: Icon,
        extent: f32,
        window: &Window,
    ) -> Stateful<Div> {
        let label = self.catalog.text(key);
        div()
            .id(id)
            .role(Role::Button)
            .aria_label(label.clone())
            .focusable()
            .tab_stop(true)
            .size(px(extent))
            .rounded_full()
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_center()
            .hover(|style| style.bg(rgb(EDGE)))
            .child(icon(
                glyph,
                if extent <= 16. { 12. } else { 14. },
                MUTED,
                window,
            ))
            .tooltip(move |_, cx| cx.new(|_| TextTooltip(label.clone())).into())
    }

    fn car_label(&self, id: i32) -> String {
        self.screens
            .borrow()
            .switch_car_name(&self.switch_cars, id)
            .map_or_else(
                || self.message("layoutList.autoSwitch.carById", "id", &id.to_string()),
                str::to_owned,
            )
    }

    fn situation_label(&self, situation: &SwitchSituation) -> String {
        let context = self.context_label(situation.context);
        let car = situation
            .car_id
            .map(|id| self.car_label(id))
            .or_else(|| situation.car_class.clone());
        car.map_or_else(|| context.clone(), |car| format!("{context} · {car}"))
    }

    fn context_label(&self, context: Option<RuleContext>) -> String {
        context.map_or_else(
            || self.catalog.text("layoutList.autoSwitch.anySession"),
            |context| {
                self.catalog.text(&format!(
                    "layoutList.sessions.{}",
                    context.name().to_ascii_lowercase()
                ))
            },
        )
    }

    fn begin_rule(
        &mut self,
        layout: String,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self
            .rule_draft
            .as_ref()
            .is_some_and(|draft| draft.rule.layout_id == layout)
        {
            self.close_rule(cx);
            return;
        }
        let search = cx.new(|cx| InputState::new(window, cx));
        cx.subscribe(&search, |_, _, _: &InputEvent, cx| cx.notify())
            .detach();
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        self.rule_draft = Some(RuleDraft {
            rule: AutoRule {
                id: uuid::Uuid::new_v4().to_string(),
                context: None,
                car_class: None,
                car_id: None,
                layout_id: layout,
            },
            position,
            selector: None,
            search,
            focus,
        });
        self.error = None;
        self.success = None;
        cx.notify();
    }

    pub(super) fn rule_picker(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let draft = self.rule_draft.as_ref()?;
        let held = self.held_note(
            draft.rule.context,
            draft.rule.car_class.as_deref(),
            draft.rule.car_id,
        );
        let ready = held.is_none();
        let context = mt_ui::line()
            .w_full()
            .gap(px(2.))
            .bg(rgb(TRACK_SUNKEN))
            .p(px(2.))
            .rounded(px(7.))
            .children(
                [
                    None,
                    Some(RuleContext::Garage),
                    Some(RuleContext::Practice),
                    Some(RuleContext::Qualify),
                    Some(RuleContext::Race),
                ]
                .into_iter()
                .map(|context| {
                    let label = context.map_or_else(
                        || self.catalog.text("layoutList.autoSwitch.anySessionShort"),
                        |context| self.context_label(Some(context)),
                    );
                    let selected = draft.rule.context == context;
                    div()
                        .id(scoped_id(
                            "switch-context",
                            context.map_or("any", RuleContext::name),
                        ))
                        .role(Role::Button)
                        .aria_label(label.clone())
                        .aria_selected(selected)
                        .focusable()
                        .tab_stop(true)
                        .px(px(6.))
                        .h(px(22.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(5.))
                        .cursor_pointer()
                        .text_size(px(13.))
                        .text_color(rgb(if selected { WHITE } else { MUTED }))
                        .when(selected, |segment| segment.bg(rgb(TRACK)))
                        .child(label)
                        .on_click(cx.listener(move |editor, _, _, cx| {
                            if let Some(draft) = &mut editor.rule_draft {
                                draft.rule.context = context;
                                cx.notify();
                            }
                        }))
                }),
            );
        let badge = draft
            .rule
            .car_id
            .and_then(|id| {
                self.screens
                    .borrow()
                    .rule_cars(&self.switch_cars, &draft.rule)
                    .into_iter()
                    .find(|car| car.car_id == id)
            })
            .map(|car| car.badge)
            .filter(|badge| !badge.is_empty());
        let class = draft
            .rule
            .car_class
            .clone()
            .unwrap_or_else(|| self.catalog.text("layoutList.autoSwitch.anyClass"));
        let car = draft.rule.car_id.map_or_else(
            || self.catalog.text("layoutList.autoSwitch.anyCar"),
            |id| self.car_label(id),
        );
        let card = div()
            .id("switch-rule-popover")
            .track_focus(&draft.focus)
            .w(px(PICKER_WIDTH))
            .flex()
            .flex_col()
            .gap(px(8.))
            .rounded(px(8.))
            .p(px(12.))
            .border_1()
            .border_color(rgb(EDGE))
            .bg(rgb(ELEVATED))
            .shadow_lg()
            .occlude()
            .child(context)
            .when_some(badge.clone(), |body, badge| {
                body.child(
                    mt_ui::line()
                        .h(px(32.))
                        .text_size(px(13.))
                        .child(
                            div()
                                .text_color(rgb(MUTED))
                                .child(self.catalog.text("layoutList.autoSwitch.carClass")),
                        )
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(badge)),
                )
            })
            .when(badge.is_none(), |body| {
                body.child(self.select_field(Selector::Class, class, window, cx))
            })
            .when(draft.selector == Some(Selector::Class), |body| {
                body.child(self.rule_options(draft, Selector::Class, window, cx))
            })
            .child(self.select_field(Selector::Car, car, window, cx))
            .when(draft.selector == Some(Selector::Car), |body| {
                body.child(self.rule_options(draft, Selector::Car, window, cx))
            })
            .child(
                mt_ui::line()
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(12.))
                            .text_color(rgb(MUTED))
                            .children(held),
                    )
                    .child(
                        self.button("save-switch-rule", "layoutList.autoSwitch.add", ready)
                            .h(px(24.))
                            .text_size(px(12.))
                            .when(ready, |button| {
                                button.bg(rgb(WHITE)).text_color(rgb(BACKGROUND))
                            })
                            .aria_disabled(!ready)
                            .when(!ready, |button| button.opacity(0.55))
                            .on_click(cx.listener(move |editor, _, _, cx| {
                                if ready {
                                    editor.save_rule(cx);
                                }
                            })),
                    ),
            )
            .on_mouse_down_out(cx.listener(|editor, _, _, cx| editor.close_rule(cx)))
            .on_key_down(cx.listener(|editor, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" {
                    editor.close_rule(cx);
                    cx.stop_propagation();
                }
            }));
        Some(deferred(
            anchored()
                .position(draft.position + point(px(-12.), px(23.)))
                .snap_to_window()
                .child(card),
        ))
    }

    fn select_field(
        &self,
        selector: Selector,
        value: String,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let (id, label) = match selector {
            Selector::Class => ("switch-class-select", "layoutList.autoSwitch.carClass"),
            Selector::Car => ("switch-car-select", "layoutList.autoSwitch.car"),
        };
        div()
            .id(id)
            .role(Role::Button)
            .aria_label(self.catalog.text(label))
            .focusable()
            .tab_stop(true)
            .h(px(32.))
            .rounded(px(6.))
            .border_1()
            .border_color(rgb(EDGE))
            .bg(rgb(BACKGROUND))
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(11.))
            .cursor_pointer()
            .text_size(px(14.))
            .child(div().flex_1().truncate().child(value))
            .child(icon(Icon::ChevronDown, 12., MUTED, window))
            .on_click(cx.listener(move |editor, _, window, cx| {
                if let Some(draft) = &mut editor.rule_draft {
                    if draft.selector == Some(selector) {
                        draft.selector = None;
                    } else {
                        draft.selector = Some(selector);
                        draft
                            .search
                            .update(cx, |input, cx| input.set_value("", window, cx));
                        window.focus(&draft.search.focus_handle(cx), cx);
                    }
                    cx.notify();
                }
            }))
    }

    fn held_note(
        &self,
        context: Option<RuleContext>,
        class: Option<&str>,
        car: Option<i32>,
    ) -> Option<String> {
        let screens = self.screens.borrow();
        let layout = screens.rule_layout(context, class, car)?;
        Some(self.message("layoutList.autoSwitch.onLayout", "name", &layout.name))
    }

    fn rule_options(
        &self,
        draft: &RuleDraft,
        selector: Selector,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let query = draft.search.read(cx).value().trim().to_lowercase();
        let search = mt_ui::input::field(&draft.search, window, cx).flex_none();
        let mut rows = div()
            .id("auto-switch-options")
            .max_h(px(184.))
            .overflow_y_scroll();
        let any = match selector {
            Selector::Class => self.catalog.text("layoutList.autoSwitch.anyClass"),
            Selector::Car => self.catalog.text("layoutList.autoSwitch.anyCar"),
        };
        if any.to_lowercase().contains(&query) {
            let class = if selector == Selector::Car {
                draft.rule.car_class.as_deref()
            } else {
                None
            };
            rows = rows.child(self.option(draft, RuleChoice::Any(selector), any, class, cx));
        }
        let available = self
            .screens
            .borrow()
            .rule_cars(&self.switch_cars, &draft.rule);
        if selector == Selector::Class {
            let classes = available
                .iter()
                .map(|car| car.badge.as_str())
                .filter(|badge| !badge.is_empty() && badge.to_lowercase().contains(&query))
                .collect::<std::collections::BTreeSet<_>>();
            for class in classes {
                rows = rows.child(self.option(
                    draft,
                    RuleChoice::Class(class.to_owned()),
                    class.to_owned(),
                    Some(class),
                    cx,
                ));
            }
        } else {
            let mut groups = std::collections::BTreeMap::<(bool, &str), Vec<_>>::new();
            for car in available.iter().filter(|car| draft.rule.allows_car(car)) {
                if self.car_label(car.car_id).to_lowercase().contains(&query)
                    || car.car_id.to_string() == query
                {
                    groups
                        .entry((car.badge.is_empty(), &car.badge))
                        .or_default()
                        .push(car);
                }
            }
            for ((unbadged, badge), cars) in groups {
                let badge = if unbadged {
                    self.catalog.text("layoutList.autoSwitch.noClass")
                } else {
                    badge.to_owned()
                };
                rows = rows.child(
                    div()
                        .px(px(8.))
                        .py(px(4.))
                        .text_size(px(11.))
                        .text_color(rgb(MUTED))
                        .child(badge),
                );
                for car in cars {
                    rows = rows.child(self.option(
                        draft,
                        RuleChoice::Car(car.car_id),
                        self.car_label(car.car_id),
                        None,
                        cx,
                    ));
                }
            }
        }
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .rounded(px(6.))
            .p(px(4.))
            .bg(rgb(RAISED))
            .child(search)
            .child(rows)
    }

    fn option(
        &self,
        draft: &RuleDraft,
        choice: RuleChoice,
        label: String,
        class: Option<&str>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let car = match &choice {
            RuleChoice::Car(id) => Some(*id),
            _ => None,
        };
        let note = self.held_note(draft.rule.context, class, car);
        let disabled = note.is_some();
        let selected = draft.rule.car_class.as_deref() == class && draft.rule.car_id == car;
        let id = match &choice {
            RuleChoice::Any(_) => "switch-option-any".into(),
            RuleChoice::Class(class) => scoped_id("switch-option-class", class),
            RuleChoice::Car(id) => scoped_id("switch-option-car", id.to_string()),
        };
        mt_ui::line()
            .id(id)
            .role(Role::Button)
            .aria_label(label.clone())
            .aria_disabled(disabled)
            .min_h(px(28.))
            .px(px(8.))
            .rounded(px(4.))
            .text_size(px(13.))
            .when(selected, |row| row.bg(rgb(TRACK)))
            .when(disabled, |row| row.opacity(0.55))
            .when(!disabled, |row| {
                row.focusable()
                    .tab_stop(true)
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(EDGE)))
            })
            .child(div().flex_1().truncate().child(label))
            .children(note.map(|note| div().text_size(px(11.)).text_color(rgb(MUTED)).child(note)))
            .on_click(cx.listener(move |editor, _, window, cx| {
                if !disabled {
                    if let Some(draft) = &mut editor.rule_draft {
                        match &choice {
                            RuleChoice::Car(id) => draft.rule.choose_car(Some(*id)),
                            RuleChoice::Class(badge) => {
                                draft.rule.choose_class(Some(badge.clone()))
                            }
                            RuleChoice::Any(Selector::Class) => draft.rule.choose_class(None),
                            RuleChoice::Any(Selector::Car) => draft.rule.choose_car(None),
                        }
                        draft.selector = None;
                        window.focus(&draft.focus, cx);
                        cx.notify();
                    }
                }
            }))
    }

    fn close_rule(&mut self, cx: &mut Context<Self>) {
        self.rule_draft = None;
        cx.notify();
    }

    fn save_rule(&mut self, cx: &mut Context<Self>) {
        if let Some(draft) = &self.rule_draft {
            let rule = draft.rule.clone();
            if self.perform(Box::new(move |screens| screens.add_rule(rule)), cx) {
                self.close_rule(cx);
            }
        }
    }
}

enum RuleChoice {
    Any(Selector),
    Class(String),
    Car(i32),
}

pub(super) fn available_cars() -> Vec<mt_app::screens::SwitchCar> {
    let mut cars = switch_catalogue();
    cars.sort_by(|left, right| left.name.cmp(&right.name));
    cars
}

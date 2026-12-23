use super::*;
use mt_app::screens::{switch_catalogue, AutoRule, RuleContext, SwitchSituation};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Scope {
    Any,
    Class,
    Car,
}

pub(super) struct RuleDraft {
    rule: AutoRule,
    editing: bool,
    scope: Scope,
    search: Entity<InputState>,
}

impl Layouts {
    pub(super) fn switch_button(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let enabled = self.screens.borrow().auto_switch_enabled();
        self.button("auto-switch-toggle", "layoutList.autoSwitch.title", enabled)
            .aria_selected(enabled)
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

    pub(super) fn switch_now(&self) -> Option<Div> {
        let screens = self.screens.borrow();
        let situation = screens.situation()?;
        let layout = screens
            .layout_for(situation)
            .and_then(|id| screens.layout(id));
        let target = layout.map_or_else(
            || self.catalog.text("layoutList.autoSwitch.noLayout"),
            |layout| layout.name.clone(),
        );
        let target = if situation.context.is_some() {
            format!("{} → {target}", self.situation_label(situation))
        } else {
            target
        };
        Some(
            mt_ui::line()
                .text_sm()
                .text_color(rgb(MUTED))
                .child(self.catalog.text("layoutList.autoSwitch.now"))
                .child(target),
        )
    }

    pub(super) fn rules_on_card(&self, layout: &Layout, cx: &mut Context<Self>) -> Div {
        let screens = self.screens.borrow();
        let rules = screens.auto_rules();
        let mut content = div().flex().flex_col().gap(px(4.)).child(
            div()
                .text_sm()
                .text_color(rgb(MUTED))
                .child(self.catalog.text("layoutList.autoSwitch.showWhen")),
        );
        for rule in rules.iter().filter(|rule| rule.layout_id == layout.id) {
            let situation =
                SwitchSituation::new(rule.context, rule.car_id, rule.car_class.as_deref());
            let edit = rule.clone();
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
            content = content.child(
                mt_ui::line()
                    .flex_wrap()
                    .child(
                        mt_ui::button(
                            scoped_id("edit-switch-rule", &rule.id),
                            self.situation_label(&situation),
                            false,
                        )
                        .on_click(cx.listener(
                            move |editor, _, window, cx| {
                                editor.begin_rule(edit.clone(), true, window, cx);
                            },
                        )),
                    )
                    .child(
                        mt_ui::button(scoped_id("remove-switch-rule", &rule.id), "×", false)
                            .aria_label(self.catalog.text("layoutList.autoSwitch.removeSituation"))
                            .on_click(cx.listener(move |editor, _, _, cx| {
                                let id = remove.clone();
                                editor
                                    .perform(Box::new(move |screens| screens.remove_rule(&id)), cx);
                            })),
                    )
                    .children(
                        redundant
                            .map(|reason| div().text_sm().text_color(rgb(MUTED)).child(reason)),
                    ),
            );
        }
        let layout_id = layout.id.clone();
        content.child(
            self.button(
                scoped_id("add-switch-rule", &layout.id),
                "layoutList.autoSwitch.addSituation",
                false,
            )
            .on_click(cx.listener(move |editor, _, window, cx| {
                editor.begin_rule(
                    AutoRule {
                        id: uuid::Uuid::new_v4().to_string(),
                        context: None,
                        car_class: None,
                        car_id: None,
                        layout_id: layout_id.clone(),
                    },
                    false,
                    window,
                    cx,
                );
            })),
        )
    }

    fn situation_label(&self, situation: &SwitchSituation) -> String {
        let context = self.context_label(situation.context);
        let car = situation
            .car_id
            .map(|id| {
                self.switch_cars
                    .iter()
                    .find(|car| car.car_id == id)
                    .map_or_else(
                        || self.message("layoutList.autoSwitch.carById", "id", &id.to_string()),
                        |car| car.name.clone(),
                    )
            })
            .or_else(|| situation.car_class.clone());
        match car {
            Some(car) => format!("{context} · {car}"),
            None => context,
        }
    }

    fn context_label(&self, context: Option<RuleContext>) -> String {
        match context {
            Some(context) => self.catalog.text(&format!(
                "layoutList.sessions.{}",
                context.name().to_ascii_lowercase()
            )),
            None => self.catalog.text("layoutList.autoSwitch.anySession"),
        }
    }

    fn begin_rule(
        &mut self,
        rule: AutoRule,
        editing: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let scope = match (rule.car_id, rule.car_class.as_ref()) {
            (Some(_), _) => Scope::Car,
            (None, Some(_)) => Scope::Class,
            _ => Scope::Any,
        };
        let search = cx.new(|cx| InputState::new(window, cx));
        cx.subscribe(&search, |_, _, _: &InputEvent, cx| cx.notify())
            .detach();
        self.rule_draft = Some(RuleDraft {
            rule,
            editing,
            scope,
            search,
        });
        self.error = None;
        self.success = None;
        cx.notify();
    }

    pub(super) fn rule_dialog(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<Stateful<Div>> {
        let draft = self.rule_draft.as_ref()?;
        let ready = match draft.scope {
            Scope::Any => true,
            Scope::Class => draft.rule.car_class.is_some(),
            Scope::Car => draft.rule.car_id.is_some(),
        };
        let context = mt_ui::line().flex_wrap().children(
            std::iter::once(None)
                .chain(RuleContext::ALL.into_iter().map(Some))
                .map(|context| {
                    mt_ui::button(
                        scoped_id("switch-context", context.map_or("any", RuleContext::name)),
                        self.context_label(context),
                        draft.rule.context == context,
                    )
                    .on_click(cx.listener(move |editor, _, _, cx| {
                        if let Some(draft) = &mut editor.rule_draft {
                            draft.rule.context = context;
                            cx.notify();
                        }
                    }))
                }),
        );
        let scopes = mt_ui::line().flex_wrap().children(
            [
                (
                    Scope::Any,
                    "switch-scope-any",
                    "layoutList.autoSwitch.anyCar",
                ),
                (
                    Scope::Class,
                    "switch-scope-class",
                    "layoutList.autoSwitch.carClass",
                ),
                (Scope::Car, "switch-scope-car", "layoutList.autoSwitch.car"),
            ]
            .map(|(scope, id, label)| {
                self.button(id, label, draft.scope == scope)
                    .on_click(cx.listener(move |editor, _, window, cx| {
                        if let Some(draft) = &mut editor.rule_draft {
                            if draft.scope != scope {
                                draft.scope = scope;
                                draft.rule.car_class = None;
                                draft.rule.car_id = None;
                            }
                            if scope != Scope::Any {
                                window.focus(&draft.search.focus_handle(cx), cx);
                            }
                            cx.notify();
                        }
                    }))
            }),
        );
        let body = div()
            .flex()
            .flex_col()
            .gap_3()
            .child(context)
            .child(scopes)
            .when(draft.scope != Scope::Any, |body| {
                body.child(mt_ui::input::field(&draft.search, window, cx))
                    .child(self.car_options(draft, cx))
            })
            .children(
                self.error
                    .as_ref()
                    .map(|message| div().bg(rgb(DANGER_SOFT)).child(message.clone())),
            );
        let title = self.context_label(draft.rule.context);
        Some(
            mt_ui::dialog(
                if draft.editing {
                    title
                } else {
                    self.catalog.text("layoutList.autoSwitch.addSituation")
                },
                body,
                mt_ui::line()
                    .child(
                        self.button("cancel-switch-rule", "layoutEditor.cancel", false)
                            .on_click(cx.listener(|editor, _, _, cx| editor.close_rule(cx))),
                    )
                    .child(
                        self.button(
                            "save-switch-rule",
                            if draft.editing {
                                "layoutList.autoSwitch.save"
                            } else {
                                "layoutList.autoSwitch.add"
                            },
                            ready,
                        )
                        .aria_disabled(!ready)
                        .on_click(cx.listener(move |editor, _, _, cx| {
                            if ready {
                                editor.save_rule(cx);
                            }
                        })),
                    ),
            )
            .id("switch-rule-dialog")
            .on_key_down(cx.listener(|editor, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" {
                    editor.close_rule(cx);
                    cx.stop_propagation();
                }
            })),
        )
    }

    fn car_options(&self, draft: &RuleDraft, cx: &mut Context<Self>) -> Stateful<Div> {
        let query = draft.search.read(cx).value().trim().to_ascii_lowercase();
        let mut options = div()
            .id("auto-switch-options")
            .max_h(px(210.))
            .overflow_y_scroll();
        if draft.scope == Scope::Car {
            for car in self.switch_cars.iter().filter(|car| {
                car.name.to_ascii_lowercase().contains(&query) || car.car_id.to_string() == query
            }) {
                let id = car.car_id;
                options = options.child(
                    mt_ui::button(
                        scoped_id("switch-car", id.to_string()),
                        car.name.clone(),
                        draft.rule.car_id == Some(id),
                    )
                    .w_full()
                    .on_click(cx.listener(move |editor, _, _, cx| {
                        if let Some(draft) = &mut editor.rule_draft {
                            draft.rule.car_id = Some(id);
                            cx.notify();
                        }
                    })),
                );
            }
        } else {
            let existing = draft.rule.car_class.as_deref();
            let classes = self
                .switch_cars
                .iter()
                .map(|car| car.badge.as_str())
                .chain(existing)
                .filter(|class| class.to_ascii_lowercase().contains(&query))
                .collect::<std::collections::BTreeSet<_>>();
            for class in classes {
                let selected = class.to_owned();
                options = options.child(
                    mt_ui::button(
                        scoped_id("switch-class", class),
                        class.to_owned(),
                        existing == Some(class),
                    )
                    .w_full()
                    .on_click(cx.listener(move |editor, _, _, cx| {
                        if let Some(draft) = &mut editor.rule_draft {
                            draft.rule.car_class = Some(selected.clone());
                            cx.notify();
                        }
                    })),
                );
            }
        }
        options
    }

    fn close_rule(&mut self, cx: &mut Context<Self>) {
        self.rule_draft = None;
        self.error = None;
        cx.notify();
    }

    fn save_rule(&mut self, cx: &mut Context<Self>) {
        if let Some(draft) = &self.rule_draft {
            let editing = draft.editing;
            let rule = draft.rule.clone();
            if self.perform(
                Box::new(move |screens| {
                    if editing {
                        screens.update_rule(rule)
                    } else {
                        screens.add_rule(rule)
                    }
                }),
                cx,
            ) {
                self.close_rule(cx);
            }
        }
    }
}

pub(super) fn available_cars() -> Vec<mt_app::screens::SwitchCar> {
    let mut cars = switch_catalogue();
    cars.sort_by(|left, right| left.name.cmp(&right.name));
    cars
}

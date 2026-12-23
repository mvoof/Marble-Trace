use std::collections::{BTreeMap, HashMap, HashSet};

use mt_model::app::hotkeys::{Binding, HotkeyActionSpec, HotkeyKind, HotkeyTrigger};

use crate::dispatch::BindingMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionEdge {
    pub id: String,
    pub pressed: bool,
}

#[derive(Default)]
pub struct InputState {
    down: HashSet<Binding>,
    held: BTreeMap<String, HashSet<Binding>>,
    capturing: bool,
    captured: Option<Binding>,
}

#[derive(Default)]
pub struct InputResult {
    pub actions: Vec<ActionEdge>,
    pub captured: Option<Binding>,
}

impl InputState {
    pub fn set_capture(&mut self, capture: bool) -> Vec<ActionEdge> {
        self.capturing = capture;
        if capture {
            self.captured = None;
            return self.release_where(|_, _| true);
        }
        Vec::new()
    }

    pub fn is_held(&self, action: &str, binding: &Binding) -> bool {
        self.held
            .get(action)
            .is_some_and(|sources| sources.contains(binding))
    }

    pub fn needs_device_input(&self) -> bool {
        self.capturing || matches!(self.captured, Some(Binding::Device { .. }))
    }

    pub fn release_actions(&mut self, release: impl Fn(&str) -> bool) -> Vec<ActionEdge> {
        self.release_where(|id, _| release(id))
    }

    pub fn disconnect(&mut self, id: &str) -> Vec<ActionEdge> {
        let matches = |binding: &Binding| matches!(binding, Binding::Device { device_id, .. } if device_id == id);
        self.down.retain(|binding| !matches(binding));
        if self.captured.as_ref().is_some_and(matches) {
            self.captured = None;
        }
        self.release_where(|_, binding| matches(binding))
    }

    pub fn seed_down(&mut self, binding: Binding) {
        self.down.insert(binding);
    }

    pub fn assignments_changed(&mut self, bindings: &BindingMap) -> Vec<ActionEdge> {
        self.release_where(|id, binding| {
            !bindings
                .get(id)
                .is_some_and(|assigned| assigned.contains(binding))
        })
    }

    fn release_where(&mut self, predicate: impl Fn(&str, &Binding) -> bool) -> Vec<ActionEdge> {
        let mut released = Vec::new();
        self.held.retain(|id, sources| {
            sources.retain(|binding| !predicate(id, binding));
            if sources.is_empty() {
                released.push(ActionEdge {
                    id: id.clone(),
                    pressed: false,
                });
                return false;
            }
            true
        });
        released
    }

    pub fn edge(
        &mut self,
        binding: Binding,
        pressed: bool,
        bindings: &BindingMap,
        catalog: &Catalog,
        available: impl Fn(&HotkeyActionSpec) -> bool,
    ) -> InputResult {
        if !pressed {
            self.down.remove(&binding);
            if self.captured.as_ref() == Some(&binding) {
                self.captured = None;
            }
            return InputResult {
                actions: self.release_where(|_, source| *source == binding),
                captured: None,
            };
        }
        if !self.down.insert(binding.clone()) {
            return InputResult::default();
        }
        if self.captured.is_some() {
            return InputResult::default();
        }
        if self.capturing {
            self.capturing = false;
            self.captured = Some(binding.clone());
            return InputResult {
                captured: Some(binding),
                actions: Vec::new(),
            };
        }
        let mut actions = Vec::new();
        for (id, assigned) in bindings {
            if !assigned.contains(&binding) {
                continue;
            }
            let Some(action) = catalog.by_id(id).filter(|action| available(action)) else {
                continue;
            };
            if action.trigger == HotkeyTrigger::Hold {
                let sources = self.held.entry(id.clone()).or_default();
                let first = sources.is_empty();
                sources.insert(binding.clone());
                if !first {
                    continue;
                }
            }
            actions.push(ActionEdge {
                id: id.clone(),
                pressed: true,
            });
        }
        InputResult {
            actions,
            captured: None,
        }
    }
}

#[derive(Default)]
pub struct Catalog {
    entries: Vec<HotkeyActionSpec>,
    indices: HashMap<String, usize>,
}

impl Catalog {
    pub fn new(actions: impl IntoIterator<Item = HotkeyActionSpec>) -> Self {
        let mut catalog = Self::default();
        for action in actions {
            if catalog.indices.contains_key(&action.id) {
                continue;
            }
            catalog
                .indices
                .insert(action.id.clone(), catalog.entries.len());
            catalog.entries.push(action);
        }
        catalog
    }

    pub fn entries(&self) -> &[HotkeyActionSpec] {
        &self.entries
    }

    pub fn set_trigger(&mut self, id: &str, trigger: HotkeyTrigger) {
        if let Some(&index) = self.indices.get(id) {
            self.entries[index].trigger = trigger;
        }
    }

    pub fn by_id(&self, id: &str) -> Option<&HotkeyActionSpec> {
        self.indices.get(id).map(|&index| &self.entries[index])
    }

    pub fn effective(&self, overrides: &BindingMap) -> BindingMap {
        self.entries
            .iter()
            .filter_map(|action| {
                let bindings = overrides
                    .get(&action.id)
                    .cloned()
                    .or_else(|| action.default_binding.clone().map(|binding| vec![binding]))?;
                let mut seen = HashSet::new();
                Some((
                    action.id.clone(),
                    bindings
                        .into_iter()
                        .filter(|binding| seen.insert(binding.clone()))
                        .collect(),
                ))
            })
            .collect()
    }

    pub fn conflicts<'a>(
        &'a self,
        bindings: &BindingMap,
        binding: &Binding,
        action_id: &str,
    ) -> Vec<&'a HotkeyActionSpec> {
        self.entries
            .iter()
            .filter(|action| {
                action.id != action_id
                    && bindings
                        .get(&action.id)
                        .is_some_and(|assigned| assigned.contains(binding))
            })
            .collect()
    }
}

pub fn settings_action(
    id: String,
    owner: String,
    label_key: String,
    trigger: HotkeyTrigger,
) -> HotkeyActionSpec {
    HotkeyActionSpec {
        id,
        owner,
        label_key,
        kind: HotkeyKind::Settings,
        trigger,
        default_binding: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mt_model::app::hotkeys::HOTKEY_ACTIONS;

    const INTERACT: &str = "app:toggle-interact-mode";
    const PTT: &str = "app:push-to-talk";

    fn key(accelerator: &str) -> Binding {
        Binding::Keyboard {
            accelerator: accelerator.into(),
        }
    }

    fn wheel() -> Binding {
        Binding::Device {
            device_id: "wheel".into(),
            button: 7,
        }
    }

    fn edge(id: &str, pressed: bool) -> ActionEdge {
        ActionEdge {
            id: id.into(),
            pressed,
        }
    }

    #[test]
    fn capture_releases_holds_and_ignores_keys_already_down() {
        let catalog = Catalog::new(HOTKEY_ACTIONS.iter().map(HotkeyActionSpec::from));
        let bindings = catalog.effective(&BindingMap::new());
        let mut input = InputState::default();
        assert_eq!(
            input
                .edge(key("F8"), true, &bindings, &catalog, |_| true)
                .actions,
            [edge(INTERACT, true)]
        );
        assert_eq!(input.set_capture(true), [edge(INTERACT, false)]);
        assert!(input
            .edge(key("F8"), true, &bindings, &catalog, |_| true)
            .captured
            .is_none());
        assert_eq!(
            input
                .edge(key("F9"), true, &bindings, &catalog, |_| true)
                .captured,
            Some(key("F9"))
        );
        assert!(input
            .edge(key("F9"), true, &bindings, &catalog, |_| true)
            .actions
            .is_empty());
        assert!(input
            .edge(key("F9"), false, &bindings, &catalog, |_| true)
            .actions
            .is_empty());
        assert_eq!(
            input
                .edge(key("F9"), true, &bindings, &catalog, |_| true)
                .actions,
            [edge("app:toggle-drag-mode", true)]
        );
    }

    #[test]
    fn seeded_buttons_and_a_diagonal_do_not_dispatch_during_capture() {
        let catalog = Catalog::new(HOTKEY_ACTIONS.iter().map(HotkeyActionSpec::from));
        let up = wheel();
        let right = Binding::Device {
            device_id: "wheel".into(),
            button: 1001,
        };
        let bindings = catalog.effective(&BindingMap::from([(
            "app:toggle-drag-mode".into(),
            vec![right.clone()],
        )]));
        let mut input = InputState::default();
        input.set_capture(true);
        input.seed_down(up.clone());
        assert!(input
            .edge(up.clone(), true, &bindings, &catalog, |_| true)
            .captured
            .is_none());
        input.edge(up.clone(), false, &bindings, &catalog, |_| true);
        let first = input.edge(up.clone(), true, &bindings, &catalog, |_| true);
        assert_eq!(first.captured, Some(up.clone()));
        let simultaneous = input.edge(right.clone(), true, &bindings, &catalog, |_| true);
        assert!(simultaneous.captured.is_none());
        assert!(simultaneous.actions.is_empty());
        input.edge(up, false, &bindings, &catalog, |_| true);
        assert!(input
            .edge(right.clone(), true, &bindings, &catalog, |_| true)
            .actions
            .is_empty());
        input.edge(right.clone(), false, &bindings, &catalog, |_| true);
        assert_eq!(
            input
                .edge(right, true, &bindings, &catalog, |_| true)
                .actions,
            [edge("app:toggle-drag-mode", true)]
        );
    }

    #[test]
    fn disconnect_releases_only_the_last_source_of_a_hold() {
        let catalog = Catalog::new(HOTKEY_ACTIONS.iter().map(HotkeyActionSpec::from));
        let bindings =
            catalog.effective(&BindingMap::from([(PTT.into(), vec![wheel(), key("F6")])]));
        let mut input = InputState::default();
        assert_eq!(
            input
                .edge(wheel(), true, &bindings, &catalog, |_| true)
                .actions,
            [edge(PTT, true)]
        );
        assert!(input
            .edge(key("F6"), true, &bindings, &catalog, |_| true)
            .actions
            .is_empty());
        assert!(input.disconnect("wheel").is_empty());
        assert_eq!(
            input
                .edge(key("F6"), false, &bindings, &catalog, |_| false)
                .actions,
            [edge(PTT, false)]
        );
        assert_eq!(
            input
                .edge(wheel(), true, &bindings, &catalog, |_| true)
                .actions,
            [edge(PTT, true)]
        );
        assert_eq!(input.disconnect("wheel"), [edge(PTT, false)]);
    }

    #[test]
    fn only_known_eligible_actions_fire_in_stable_order() {
        let catalog = Catalog::new(HOTKEY_ACTIONS.iter().map(HotkeyActionSpec::from));
        let overrides = BindingMap::from([
            ("future:action".into(), vec![key("F9")]),
            (
                "app:toggle-hide-all-widgets".into(),
                vec![key("F9"), key("F9")],
            ),
            ("pit-service:toggle".into(), vec![key("F9")]),
            (INTERACT.into(), vec![]),
        ]);
        let bindings = catalog.effective(&overrides);
        assert!(bindings[INTERACT].is_empty());
        assert!(!bindings.contains_key("future:action"));
        assert_eq!(bindings["app:toggle-hide-all-widgets"], [key("F9")]);
        assert_eq!(
            InputState::default()
                .edge(key("F9"), true, &bindings, &catalog, |action| action.owner
                    == "app")
                .actions,
            [
                edge("app:toggle-drag-mode", true),
                edge("app:toggle-hide-all-widgets", true)
            ]
        );
    }
}

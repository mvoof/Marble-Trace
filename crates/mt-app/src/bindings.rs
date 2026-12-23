use std::{
    collections::{BTreeMap, BTreeSet},
    io,
    time::Instant,
};

use mt_hotkeys::{
    assignments::{settings_action, ActionEdge, Catalog, InputResult, InputState},
    dispatch::BindingMap,
};
use mt_input::identity::{merge_device_lists, resolve_remaps, DeviceIdentity};
use mt_model::app::{
    hotkeys::{
        find_action, visibility_action_owner, Binding, HotkeyActionSpec, HotkeyEffect, HotkeyKind,
        HotkeyTrigger, InteractHotkeyMode, APP_OWNER, HOTKEY_ACTIONS,
        WIDGET_VISIBILITY_ACTION_PREFIX, WIDGET_VISIBILITY_ACTION_SUFFIX,
    },
    input::InputDevice,
};

use crate::{
    profile::{schema::Layout, Settings},
    screens::{Direction, ScreenId, Screens},
};

const INTERACT: &str = "app:toggle-interact-mode";
const PAGE_PREFIX: &str = "screen-pages:";
const STEPS: [(&str, &str, Direction); 2] = [
    ("next", "nextPage", Direction::Next),
    ("previous", "previousPage", Direction::Previous),
];

#[derive(Clone)]
enum Target {
    StepFocused(Direction),
    StepKey(String, Direction),
    StepScreen(ScreenId, Direction),
    CycleFocused(Direction),
    Select(ScreenId, String),
    Hold(ScreenId, String),
}

#[derive(Clone, Debug)]
pub enum Command {
    HideAll,
    Dispatch(HotkeyEffect, bool),
    ScreensChanged,
    HeldPage,
    NoPagingTarget,
    Unsupported(String),
}

pub struct Bindings {
    overrides: BindingMap,
    effective: BindingMap,
    catalog: Catalog,
    targets: BTreeMap<String, Target>,
    labels: BTreeMap<String, String>,
    devices: Vec<InputDevice>,
    observed: Vec<DeviceIdentity>,
    input: InputState,
    ptt: tokio::sync::watch::Sender<bool>,
    canonicalize: fn(&str) -> Option<String>,
    interact_mode: InteractHotkeyMode,
}

impl Bindings {
    pub fn new(settings: Option<&Settings>, canonicalize: fn(&str) -> Option<String>) -> Self {
        let read = |key: &str| settings.and_then(|settings| settings.value().get(key));
        let app = read("app");
        Self {
            overrides: read("bindings")
                .and_then(|value| serde_json::from_value(value.clone()).ok())
                .unwrap_or_default(),
            devices: read("inputDevices")
                .and_then(|value| serde_json::from_value(value.clone()).ok())
                .unwrap_or_default(),
            observed: Vec::new(),
            effective: BindingMap::new(),
            catalog: Catalog::default(),
            targets: BTreeMap::new(),
            labels: BTreeMap::new(),
            input: InputState::default(),
            ptt: tokio::sync::watch::channel(false).0,
            canonicalize,
            interact_mode: app
                .and_then(|app| serde_json::from_value(app["interactHotkeyMode"].clone()).ok())
                .unwrap_or_default(),
        }
    }

    pub fn cancel_interaction_hold(&mut self) {
        self.input.release_actions(|action| action == INTERACT);
    }

    pub fn interaction_hold_source(&self) -> Option<&Binding> {
        self.bindings_for(INTERACT)
            .iter()
            .find(|binding| self.input.is_held(INTERACT, binding))
    }

    pub fn set_interact_behavior(&mut self, mode: InteractHotkeyMode) {
        if self.interact_mode != mode {
            self.cancel_interaction_hold();
            self.interact_mode = mode;
            let trigger = if mode == InteractHotkeyMode::Toggle {
                HotkeyTrigger::Press
            } else {
                HotkeyTrigger::Hold
            };
            self.catalog.set_trigger(INTERACT, trigger);
        }
    }

    pub fn refresh(&mut self, layouts: &[Layout], widget_types: &[String]) -> Vec<ActionEdge> {
        let mut actions = HOTKEY_ACTIONS
            .iter()
            .map(HotkeyActionSpec::from)
            .collect::<Vec<_>>();
        if self.interact_mode == InteractHotkeyMode::Toggle {
            if let Some(interact) = actions.iter_mut().find(|action| action.id == INTERACT) {
                interact.trigger = HotkeyTrigger::Press;
            }
        }
        for kind in widget_types {
            let id =
                format!("{WIDGET_VISIBILITY_ACTION_PREFIX}{kind}{WIDGET_VISIBILITY_ACTION_SUFFIX}");
            actions.push(settings_action(
                id,
                kind.clone(),
                "widgetToggleVisibility".into(),
                HotkeyTrigger::Press,
            ));
        }
        self.targets.clear();
        self.labels.clear();

        for (operation, _, direction) in STEPS {
            self.add_page(
                &mut actions,
                page_id(&format!("{operation}-screen"), "", "", ""),
                &format!("{operation}Screen"),
                None,
                Target::CycleFocused(direction),
            );
        }
        for (operation, label, direction) in STEPS {
            self.add_page(
                &mut actions,
                page_id(operation, "", "", ""),
                label,
                None,
                Target::StepFocused(direction),
            );
        }
        for layout in layouts {
            for screen in &layout.monitors {
                let key = screen.paging_key();
                let id = ScreenId::new(&layout.id, &screen.name);
                let label =
                    if let Some(slug) = screen.slug.as_ref().filter(|slug| *slug != &screen.name) {
                        format!("{} · {slug}", screen.name)
                    } else {
                        screen.name.clone()
                    };
                for (operation, label_key, direction) in STEPS {
                    let legacy = page_id(operation, &layout.id, &screen.name, "");
                    let shared = key
                        .as_ref()
                        .map_or_else(|| legacy.clone(), |key| page_id(operation, "", key, ""));
                    if shared != legacy {
                        if let Some(previous) = self.overrides.remove(&legacy) {
                            let merged = self.overrides.entry(shared.clone()).or_default();
                            for binding in previous {
                                if !merged.contains(&binding) {
                                    merged.push(binding);
                                }
                            }
                        }
                    }
                    if screen.pages.as_ref().is_some_and(|pages| pages.len() > 1) {
                        let target = key.as_ref().map_or_else(
                            || Target::StepScreen(id.clone(), direction),
                            |key| Target::StepKey(key.clone(), direction),
                        );
                        self.add_page(&mut actions, shared, label_key, Some(label.clone()), target);
                    }
                }
                let Some(pages) = screen.pages.as_ref().filter(|pages| pages.len() > 1) else {
                    continue;
                };
                for (index, page) in pages.iter().enumerate() {
                    let page_name = if page.name.is_empty() {
                        (index + 1).to_string()
                    } else {
                        page.name.clone()
                    };
                    let label = format!("{} · {} · {page_name}", layout.name, screen.name);
                    if page.hold_to_show != Some(true) {
                        self.add_page(
                            &mut actions,
                            page_id("show", &layout.id, &screen.name, &page.id),
                            "showPage",
                            Some(label.clone()),
                            Target::Select(id.clone(), page.id.clone()),
                        );
                    }
                    if page.hold_to_show != Some(false) {
                        self.add_page(
                            &mut actions,
                            page_id("hold", &layout.id, &screen.name, &page.id),
                            "holdPage",
                            Some(label),
                            Target::Hold(id.clone(), page.id.clone()),
                        );
                    }
                }
            }
        }
        self.catalog = Catalog::new(actions);
        self.update_effective()
    }

    fn add_page(
        &mut self,
        actions: &mut Vec<HotkeyActionSpec>,
        id: String,
        label_key: &str,
        label: Option<String>,
        target: Target,
    ) {
        if self.targets.contains_key(&id) {
            return;
        }
        let trigger = if matches!(target, Target::Hold(..)) {
            HotkeyTrigger::Hold
        } else {
            HotkeyTrigger::Press
        };
        actions.push(settings_action(
            id.clone(),
            APP_OWNER.into(),
            label_key.into(),
            trigger,
        ));
        if let Some(label) = label {
            self.labels.insert(id.clone(), label);
        }
        self.targets.insert(id, target);
    }

    fn update_effective(&mut self) -> Vec<ActionEdge> {
        self.effective = self.catalog.effective(&self.overrides);
        for bindings in self.effective.values_mut() {
            let mut seen = std::collections::HashSet::new();
            for binding in bindings.iter_mut() {
                if let Binding::Keyboard { accelerator } = binding {
                    if let Some(name) = (self.canonicalize)(accelerator) {
                        *accelerator = name;
                    }
                }
            }
            bindings.retain(|binding| seen.insert(binding.clone()));
        }
        self.input.assignments_changed(&self.effective)
    }

    pub fn entries(&self) -> &[HotkeyActionSpec] {
        self.catalog.entries()
    }

    pub fn target_label(&self, id: &str) -> Option<&str> {
        self.labels.get(id).map(String::as_str)
    }

    pub fn on_screen(screens: Option<&Screens>, owner: &str, now: Instant) -> bool {
        screens.and_then(Screens::active).is_some_and(|layout| {
            layout.monitors.iter().any(|monitor| {
                screens
                    .and_then(|screens| {
                        screens.projection(&ScreenId::new(&layout.id, &monitor.name), now)
                    })
                    .is_some_and(|widgets| widgets.iter().any(|widget| widget.r#type == owner))
            })
        })
    }

    pub fn bindings_for(&self, id: &str) -> &[Binding] {
        self.effective.get(id).map_or(&[], Vec::as_slice)
    }

    pub fn conflicts(&self, id: &str, binding: &Binding) -> Vec<&HotkeyActionSpec> {
        self.catalog.conflicts(&self.effective, binding, id)
    }

    pub fn add(&mut self, id: &str, binding: Binding) -> Vec<ActionEdge> {
        let mut bindings = self.bindings_for(id).to_vec();
        if self.catalog.by_id(id).is_some() && !bindings.contains(&binding) {
            self.remember(&binding);
            bindings.push(binding);
            self.overrides.insert(id.into(), bindings);
        }
        self.update_effective()
    }

    pub fn remove(&mut self, id: &str, binding: &Binding) -> Vec<ActionEdge> {
        if self.catalog.by_id(id).is_some() {
            let mut bindings = self.bindings_for(id).to_vec();
            bindings.retain(|candidate| candidate != binding);
            self.overrides.insert(id.into(), bindings);
        }
        self.prune_devices();
        self.update_effective()
    }

    pub fn reset(&mut self) -> Vec<ActionEdge> {
        self.overrides.clear();
        self.prune_devices();
        self.update_effective()
    }

    pub fn devices(&self) -> Vec<InputDevice> {
        merge_device_lists(&self.devices, &self.observed)
    }

    pub fn observe_devices(&mut self, attached: Vec<DeviceIdentity>) -> Vec<ActionEdge> {
        for remap in resolve_remaps(&self.devices, &attached) {
            for bindings in self.overrides.values_mut() {
                for binding in bindings {
                    if let Binding::Device { device_id, .. } = binding {
                        if *device_id == remap.previous_id {
                            device_id.clone_from(&remap.next_id);
                        }
                    }
                }
            }
            self.devices.retain(|device| device.id != remap.previous_id);
            if let Some(device) = attached
                .iter()
                .find(|candidate| candidate.id == remap.next_id)
            {
                self.devices.push(device.to_device(true));
            }
        }
        self.observed = attached;
        self.prune_devices();
        self.update_effective()
    }

    pub fn remember(&mut self, binding: &Binding) {
        if let Binding::Device { device_id, .. } = binding {
            if let Some(device) = self.observed.iter().find(|device| device.id == *device_id) {
                if !self.devices.iter().any(|known| known.id == *device_id) {
                    self.devices.push(device.to_device(true));
                }
            }
        }
    }

    fn assigned_device_ids(overrides: &BindingMap) -> BTreeSet<&str> {
        overrides
            .values()
            .flatten()
            .filter_map(|binding| match binding {
                Binding::Device { device_id, .. } => Some(device_id.as_str()),
                Binding::Keyboard { .. } => None,
            })
            .collect()
    }

    fn prune_devices(&mut self) {
        let ids = Self::assigned_device_ids(&self.overrides);
        self.devices
            .retain(|device| ids.contains(device.id.as_str()));
    }

    pub fn persist(&self, current: &Settings) -> io::Result<Settings> {
        let ids = Self::assigned_device_ids(&self.overrides);
        let mut value = current.value().clone();
        value["bindings"] = serde_json::to_value(&self.overrides)?;
        value["inputDevices"] = serde_json::to_value(
            self.devices()
                .into_iter()
                .filter(|device| ids.contains(device.id.as_str()))
                .collect::<Vec<_>>(),
        )?;
        Settings::checked(value)
    }

    pub fn keyboards(&self) -> Vec<String> {
        mt_hotkeys::dispatch::keyboard_accelerators(&self.effective)
    }

    pub fn device_polling_required(&self) -> bool {
        self.input.needs_device_input()
            || self
                .effective
                .values()
                .flatten()
                .any(|binding| matches!(binding, Binding::Device { .. }))
    }

    pub fn set_capture(&mut self, capture: bool) -> Vec<ActionEdge> {
        self.input.set_capture(capture)
    }

    pub fn disconnect(&mut self, id: &str) -> Vec<ActionEdge> {
        self.input.disconnect(id)
    }

    pub fn seed_down(&mut self, binding: Binding) {
        self.input.seed_down(binding);
    }

    pub fn edge(
        &mut self,
        binding: Binding,
        pressed: bool,
        screens: Option<&Screens>,
        connected: bool,
        now: Instant,
    ) -> InputResult {
        self.input
            .edge(binding, pressed, &self.effective, &self.catalog, |action| {
                (action.kind != HotkeyKind::Sim || connected)
                    && (action.owner == APP_OWNER
                        || visibility_action_owner(&action.id).is_some()
                        || Self::on_screen(screens, &action.owner, now))
            })
    }

    /// Voice owns the subscriber. The input owner publishes both edges even if
    /// the device disappears or the action stops being eligible while held.
    pub fn push_to_talk(&self) -> tokio::sync::watch::Receiver<bool> {
        self.ptt.subscribe()
    }

    pub fn lost_connection(&mut self) -> Vec<ActionEdge> {
        self.input.release_actions(|id| {
            self.catalog
                .by_id(id)
                .is_some_and(|action| action.kind == HotkeyKind::Sim)
        })
    }

    pub fn apply(
        &self,
        edge: &ActionEdge,
        screens: Option<&mut Screens>,
        now: Instant,
    ) -> Option<Command> {
        if edge.id == "app:toggle-hide-all-widgets" {
            return edge.pressed.then_some(Command::HideAll);
        }
        if !edge.pressed && edge.id.starts_with("screen-pages:hold:") {
            screens?.release("hotkey", &edge.id);
            return Some(Command::ScreensChanged);
        }
        if let Some(target) = self.targets.get(&edge.id) {
            let screens = screens?;
            let active = |id: &ScreenId, screens: &Screens| {
                screens
                    .active()
                    .is_some_and(|layout| layout.id == id.layout)
            };
            match target {
                Target::CycleFocused(direction) => {
                    if screens.cycle_target(*direction).is_err() {
                        return Some(Command::NoPagingTarget);
                    }
                }
                Target::StepFocused(direction) => {
                    let Ok(id) = screens.paging_target() else {
                        return Some(Command::NoPagingTarget);
                    };
                    screens.cycle(&id, *direction, now).ok()?;
                }
                Target::StepKey(key, direction) => screens.step_key(key, *direction, now).ok()?,
                Target::StepScreen(id, direction) if active(id, screens) => {
                    screens.cycle(id, *direction, now).ok()?
                }
                Target::Select(id, page) if active(id, screens) => screens.select(id, page).ok()?,
                Target::Hold(id, page) => {
                    screens.press(id, page, "hotkey", &edge.id, now).ok()?;
                    return Some(Command::HeldPage);
                }
                _ => return None,
            }
            return Some(Command::ScreensChanged);
        }
        if let Some(owner) = visibility_action_owner(&edge.id) {
            if screens?.toggle_hotkey_visibility(owner, now) {
                return Some(Command::ScreensChanged);
            }
            return None;
        }
        if edge.id == "standings:cycle-view-mode" || edge.id == "delta:cycle-reference" {
            if screens?.cycle_hotkey_setting(&edge.id, now) {
                return Some(Command::ScreensChanged);
            }
            return None;
        }
        let action = find_action(&edge.id)?;
        match action.effect {
            HotkeyEffect::PushToTalk => {
                self.ptt.send_replace(edge.pressed);
                None
            }
            HotkeyEffect::InteractMode | HotkeyEffect::ToggleDragMode => {
                Some(Command::Dispatch(action.effect, edge.pressed))
            }
            _ => Some(Command::Unsupported(edge.id.clone())),
        }
    }
}

fn page_id(operation: &str, layout: &str, screen: &str, page: &str) -> String {
    use std::fmt::Write;
    let encode = |part: &str| {
        let mut result = String::new();
        for byte in part.bytes() {
            if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
                result.push(char::from(byte));
            } else {
                let _ = write!(result, "%{byte:02X}");
            }
        }
        result
    };
    format!(
        "{PAGE_PREFIX}{operation}:{}:{}:{}",
        encode(layout),
        encode(screen),
        encode(page)
    )
}

/// Types in imported layouts remain assignable while their renderers are ported.
pub fn imported_widget_types() -> Result<Vec<String>, serde_json::Error> {
    serde_json::from_str::<BTreeMap<String, serde_json::Value>>(include_str!(
        "screens/layout_exchange/tauri_fields.json"
    ))
    .map(|widgets| widgets.into_keys().collect())
}

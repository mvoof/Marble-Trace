//! Layout state on the command owner. Only persistent choices enter the profile.
use crate::profile::{
    schema::{Fields, Layout, Monitor, Page, ProfileData, Size, Template, Widget},
    Settings,
};
use serde::Deserialize;
use std::{
    collections::{HashMap, HashSet},
    io,
    time::{Duration, Instant},
};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ScreenId {
    pub layout: String,
    pub name: String,
}
impl ScreenId {
    pub fn new(layout: &str, name: &str) -> Self {
        Self {
            layout: layout.into(),
            name: name.into(),
        }
    }
}
#[derive(Clone, Copy)]
pub enum Direction {
    Next,
    Previous,
}
impl Direction {
    fn step(self, index: usize, len: usize) -> usize {
        match self {
            Self::Next => (index + 1) % len,
            Self::Previous => (index + len - 1) % len,
        }
    }
}
#[derive(Debug, PartialEq)]
pub enum Error {
    InvalidProfile,
    Missing,
    Duplicate,
    Inactive,
    LastPage,
    NoPagingTarget,
    Original,
}
type Result<T> = std::result::Result<T, Error>;
pub const HOLD_DELAY: Duration = Duration::from_millis(250);
#[derive(Clone)]
struct Press {
    screen: ScreenId,
    page: String,
    device: String,
    binding: String,
    start: Instant,
}

/// The widget manifest checks overrides and resolves content-dependent dimensions.
pub type ResolveSettings = fn(&Widget, &mut Fields) -> Option<Size>;

#[derive(Clone)]
pub struct Screens {
    gestures: Vec<editor::ActiveGesture>,
    screen_moves: HashMap<editor::ScreenMove, ScreenId>,
    gesture_sequence: u64,
    grid_changed: bool,
    edited_templates: HashSet<String>,
    template_layers: HashMap<String, f64>,
    resolvers: HashMap<String, ResolveSettings>,
    data: ProfileData,
    situation: Option<SwitchSituation>,
    live_switch_cars: Vec<SwitchCar>,
    hide_in_garage: bool,
    switch_changed: bool,
    editor: Option<String>,
    target: Option<String>,
    presses: Vec<Press>,
}

impl Page {
    fn blank(id: &str) -> Self {
        Self {
            id: id.into(),
            name: String::new(),
            hold_to_show: None,
            extra: Default::default(),
        }
    }
}

impl Monitor {
    pub fn remote(&self) -> bool {
        self.kind.as_deref() == Some("remote")
    }
    pub fn paging_key(&self) -> Option<String> {
        if self.remote() {
            self.slug
                .as_ref()
                .filter(|slug| !slug.is_empty())
                .map(|slug| format!("remote:{slug}"))
        } else {
            Some(format!("display:{}", self.name))
        }
    }
    fn ordered(&self) -> &[Page] {
        self.pages.as_deref().unwrap_or_default()
    }
    fn has(&self, page: &str) -> bool {
        self.ordered().iter().any(|entry| entry.id == page)
    }
    fn permanent(&self) -> &str {
        self.last_page_id
            .as_deref()
            .filter(|page| self.has(page))
            .unwrap_or(&self.ordered()[0].id)
    }
    fn normalize(&mut self) {
        let pages = self.pages.get_or_insert_default();
        if pages.is_empty() {
            pages.push(Page::blank("first"));
        }
        // Early v9 stored an initial page. It must not override later deletions.
        let initial = self.start_page_id.take();
        if self.last_page_id.is_none() {
            self.last_page_id = initial.filter(|id| pages.iter().any(|page| page.id == *id));
        }
        for widget in &mut self.widgets {
            let requested = widget.page_id.as_deref().unwrap_or("first");
            let page = pages
                .iter()
                .find(|page| page.id == requested)
                .unwrap_or(&pages[0]);
            widget.page_id = Some(page.id.clone());
        }
    }
}

fn unique<'a>(ids: impl Iterator<Item = &'a str>) -> Result<()> {
    let mut seen = HashSet::new();
    for id in ids {
        if id.is_empty() || !seen.insert(id) {
            return Err(Error::Duplicate);
        }
    }
    Ok(())
}
impl Screens {
    pub fn load(settings: &Settings) -> Result<Self> {
        let mut data =
            ProfileData::deserialize(settings.value()).map_err(|_| Error::InvalidProfile)?;
        unique(data.layouts.iter().map(|layout| layout.id.as_str()))?;
        for layout in &mut data.layouts {
            unique(layout.monitors.iter().map(|screen| screen.name.as_str()))?;
            unique(
                layout
                    .monitors
                    .iter()
                    .flat_map(|screen| screen.widgets.iter().map(|widget| widget.id.as_str())),
            )?;
            for screen in &mut layout.monitors {
                screen.normalize();
                unique(screen.ordered().iter().map(|page| page.id.as_str()))?;
            }
        }
        Ok(Self {
            gestures: Vec::new(),
            screen_moves: HashMap::new(),
            gesture_sequence: 0,
            grid_changed: false,
            edited_templates: HashSet::new(),
            template_layers: HashMap::new(),
            resolvers: HashMap::new(),
            editor: None,
            situation: None,
            live_switch_cars: Vec::new(),
            hide_in_garage: false,
            switch_changed: false,
            data,
            target: None,
            presses: Vec::new(),
        })
    }
    /// Merge into the latest profile so unrelated settings survive edits.
    pub fn settings(&self, current: &Settings) -> io::Result<Settings> {
        let mut value = current.value().clone();
        value["layouts"] = serde_json::to_value(&self.data.layouts)?;
        value["activeLayoutId"] = serde_json::to_value(&self.data.active_layout_id)?;
        if self.switch_changed {
            value["app"]["autoSwitchLayouts"] = self.auto_switch_enabled().into();
            value["autoSwitchRules"] = serde_json::to_value(&self.data.auto_switch_rules)?;
        }
        if self.grid_changed {
            for key in ["editorShowGrid", "editorSnapToGrid", "editorGridSize"] {
                if let Some(setting) = self.data.app.get(key) {
                    value["app"][key] = setting.clone();
                }
            }
        }
        for kind in &self.edited_templates {
            let Some(template) = self.data.widget_templates.get(kind) else {
                continue;
            };
            let destination = &mut value["widgetTemplates"][kind];
            destination["enabled"] = template.enabled.into();
            destination["size"] = serde_json::to_value(&template.size)?;
            if template.design.is_some() {
                destination["design"] = serde_json::to_value(&template.design)?;
            }
            destination["settings"] = serde_json::to_value(&template.settings)?;
        }
        Settings::checked(value)
    }
    pub fn hide_all_widgets(&self) -> bool {
        self.data
            .app
            .get("hideAllWidgets")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false)
    }

    pub fn language(&self) -> Option<&str> {
        self.data
            .app
            .get("language")
            .and_then(serde_json::Value::as_str)
    }

    pub fn layouts(&self) -> &[Layout] {
        &self.data.layouts
    }
    pub fn layout(&self, id: &str) -> Option<&Layout> {
        self.layouts().iter().find(|layout| layout.id == id)
    }
    pub fn active(&self) -> Option<&Layout> {
        self.layout(self.data.active_layout_id.as_deref()?)
    }
    pub fn editor(&self) -> Option<&str> {
        self.editor.as_deref()
    }
    pub fn edit(&mut self, id: &str) -> Result<()> {
        self.layout(id).ok_or(Error::Missing)?;
        if self.editor.as_deref() != Some(id) {
            self.cancel_geometry_source(GestureSource::Layouts);
            self.screen_moves.clear();
            self.editor = Some(id.into());
        }
        Ok(())
    }
    pub fn close_editor(&mut self) {
        self.editor = None;
        self.cancel_geometry_source(GestureSource::Layouts);
        self.screen_moves.clear();
    }
    pub fn activate(&mut self, id: &str) -> Result<()> {
        let layout = self.layout(id).ok_or(Error::Missing)?;
        if self.data.active_layout_id.as_ref() != Some(&layout.id) {
            self.cancel_geometry_source(GestureSource::Overlay);
            self.data.active_layout_id = Some(id.into());
            self.presses.clear();
        }
        Ok(())
    }
    pub fn screen(&self, id: &ScreenId) -> Option<&Monitor> {
        self.layout(&id.layout)?
            .monitors
            .iter()
            .find(|screen| screen.name == id.name)
    }
    fn screen_mut(&mut self, id: &ScreenId) -> Result<&mut Monitor> {
        self.data
            .layouts
            .iter_mut()
            .find(|layout| layout.id == id.layout)
            .and_then(|layout| {
                layout
                    .monitors
                    .iter_mut()
                    .find(|screen| screen.name == id.name)
            })
            .ok_or(Error::Missing)
    }
    pub fn remote(&self, slug: &str) -> Option<ScreenId> {
        self.active()
            .into_iter()
            .chain(self.layouts())
            .find_map(|layout| {
                layout
                    .monitors
                    .iter()
                    .find(|screen| {
                        screen.remote() && !slug.is_empty() && screen.slug.as_deref() == Some(slug)
                    })
                    .map(|screen| ScreenId::new(&layout.id, &screen.name))
            })
    }
    pub fn visible(&self, id: &ScreenId, now: Instant) -> Option<&str> {
        let screen = self.screen(id)?;
        Some(
            self.presses
                .iter()
                .rev()
                .find(|press| {
                    press.screen == *id && now.saturating_duration_since(press.start) >= HOLD_DELAY
                })
                .map_or_else(|| screen.permanent(), |press| press.page.as_str()),
        )
    }
    pub fn widget_types(&self) -> impl Iterator<Item = &str> {
        self.data.widget_templates.keys().map(String::as_str)
    }

    pub fn projection(&self, id: &ScreenId, now: Instant) -> Option<Vec<&Widget>> {
        let page = self.visible(id, now)?;
        let mut widgets: Vec<_> = self
            .screen(id)?
            .widgets
            .iter()
            .filter(|widget| widget.enabled && widget.page_id.as_deref() == Some(page))
            .collect();
        widgets.sort_by(|left, right| {
            left.frame
                .z
                .unwrap_or_default()
                .total_cmp(&right.frame.z.unwrap_or_default())
        });
        Some(widgets)
    }
    pub fn press(
        &mut self,
        id: &ScreenId,
        page: &str,
        device: &str,
        binding: &str,
        start: Instant,
    ) -> Result<()> {
        if self.data.active_layout_id.as_ref() != Some(&id.layout) {
            return Err(Error::Inactive);
        }
        if !self.screen(id).is_some_and(|screen| screen.has(page)) {
            return Err(Error::Missing);
        }
        if !self
            .presses
            .iter()
            .any(|press| press.device == device && press.binding == binding)
        {
            self.presses.push(Press {
                screen: id.clone(),
                page: page.into(),
                device: device.into(),
                binding: binding.into(),
                start,
            });
        }
        Ok(())
    }
    pub fn release(&mut self, device: &str, binding: &str) {
        self.presses
            .retain(|press| press.device != device || press.binding != binding)
    }
    pub fn disconnect(&mut self, device: &str) {
        self.presses.retain(|press| press.device != device)
    }
    pub fn unbind(&mut self, binding: &str) {
        self.presses.retain(|press| press.binding != binding)
    }
    pub fn select(&mut self, id: &ScreenId, page: &str) -> Result<()> {
        let screen = self.screen_mut(id)?;
        if !screen.has(page) {
            return Err(Error::Missing);
        }
        screen.last_page_id = Some(page.into());
        self.cancel_geometry_where(|target| target.screen == *id && target.page != page);
        Ok(())
    }
    pub fn cycle(&mut self, id: &ScreenId, direction: Direction, now: Instant) -> Result<()> {
        let current = self.visible(id, now).ok_or(Error::Missing)?;
        let pages = self.screen(id).ok_or(Error::Missing)?.ordered();
        let index = pages
            .iter()
            .position(|page| page.id == current)
            .ok_or(Error::Missing)?;
        let next = pages[direction.step(index, pages.len())].id.clone();
        self.select(id, &next)
    }
}

mod pages;

mod instances;
mod widget_settings;
pub use widget_settings::{PanelTarget, WidgetEdit};

mod editor;
mod pickers;
pub use pickers::{EditorMonitorChoice, EditorMonitorKind, EditorPageChoice, EditorPagePicker};
mod layouts;
pub use editor::{
    Anchor, Edge, EditorGrid, EditorWidgetGeometry, Geometry, GeometryGesture, GestureSource,
    Handle, InstanceId, OverlayEditorScreen, PlacedEditorScreen, PlacedWidget, Position, Resize,
    ResizeRule, ScreenMove, Viewport, WidgetDrag, WidgetOutline, GRID_STEPS,
};

mod layout_exchange;
pub use layout_exchange::{encode_layout_file, IncomingLayout, LayoutFileError, MAX_LAYOUT_BYTES};

mod auto_switch;
pub use auto_switch::{switch_catalogue, AutoRule, RuleContext, SwitchCar, SwitchSituation};

mod backgrounds;
pub use backgrounds::background_source;

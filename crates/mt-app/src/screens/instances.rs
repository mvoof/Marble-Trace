use super::*;
use crate::profile::schema::Rect;

const OFFSET: f64 = 24.;
const CASCADE: f64 = 40.;

impl Widget {
    fn matches(&self, page: &str, kind: &str) -> bool {
        self.page_id.as_deref() == Some(page) && self.r#type == kind
    }
    fn clamp(&mut self, bounds: &Rect) {
        let geometry = Geometry::from(&self.frame)
            .clamped(Geometry::from(bounds), ResizeRule::for_widget(&self.r#type));
        self.frame.x = geometry.origin.x;
        self.frame.y = geometry.origin.y;
    }
}
impl Layout {
    fn instances(&self) -> impl Iterator<Item = &Widget> {
        self.monitors.iter().flat_map(|screen| &screen.widgets)
    }
    fn fresh(&self, kind: &str, copy: bool) -> String {
        let taken: HashSet<_> = self.instances().map(|widget| widget.id.as_str()).collect();
        if !copy && !taken.contains(kind) {
            return kind.into();
        }
        let mut ordinal = 2;
        loop {
            let candidate = format!("{kind}-{ordinal}");
            if !taken.contains(candidate.as_str()) {
                return candidate;
            }
            ordinal += 1;
        }
    }
    fn top(&self) -> f64 {
        self.instances()
            .filter_map(|widget| widget.frame.z)
            .fold(0., f64::max)
            + 1.
    }
    pub fn primary(&self, kind: &str) -> Option<&Widget> {
        self.monitors
            .iter()
            .flat_map(|screen| screen.widgets.iter().map(move |widget| (screen, widget)))
            .filter(|(_, widget)| widget.r#type == kind)
            .min_by_key(|(screen, widget)| {
                (
                    !widget.enabled,
                    widget.hotkeys == Some(false),
                    screen.remote(),
                )
            })
            .map(|(_, widget)| widget)
    }
}

impl Screens {
    pub(super) fn instance(&self, id: &ScreenId, key: &str) -> Result<&Widget> {
        self.screen(id)
            .and_then(|screen| screen.widgets.iter().find(|widget| widget.id == key))
            .ok_or(Error::Missing)
    }
    pub(super) fn instance_mut(&mut self, id: &ScreenId, key: &str) -> Result<&mut Widget> {
        self.screen_mut(id)?
            .widgets
            .iter_mut()
            .find(|widget| widget.id == key)
            .ok_or(Error::Missing)
    }
    pub fn ordinal(&self, id: &ScreenId, key: &str) -> Option<(usize, usize)> {
        let source = self.instance(id, key).ok()?;
        let group: Vec<_> = self
            .screen(id)?
            .widgets
            .iter()
            .filter(|widget| widget.page_id == source.page_id && widget.r#type == source.r#type)
            .collect();
        Some((
            group.iter().position(|widget| widget.id == key)? + 1,
            group.len(),
        ))
    }
    pub fn duplicate(&mut self, id: &ScreenId, key: &str) -> Result<String> {
        let mut copy = self.instance(id, key)?.clone();
        let layout = self.layout(&id.layout).ok_or(Error::Missing)?;
        copy.id = layout.fresh(&copy.r#type, true);
        copy.frame.z = Some(layout.top());
        copy.frame.x += OFFSET;
        copy.frame.y += OFFSET;
        let screen = self.screen_mut(id)?;
        copy.clamp(&screen.bounds);
        let index = screen
            .widgets
            .iter()
            .position(|widget| widget.id == key)
            .ok_or(Error::Missing)?;
        let result = copy.id.clone();
        screen.widgets.insert(index + 1, copy);
        Ok(result)
    }
    pub fn transfer(
        &mut self,
        from: &ScreenId,
        key: &str,
        to: &ScreenId,
        page: &str,
    ) -> Result<()> {
        if from.layout != to.layout || !self.screen(to).is_some_and(|screen| screen.has(page)) {
            return Err(Error::Missing);
        }
        let source = self.screen_mut(from)?;
        let index = source
            .widgets
            .iter()
            .position(|widget| widget.id == key)
            .ok_or(Error::Missing)?;
        if from == to {
            source.widgets[index].page_id = Some(page.into());
            self.cancel_geometry_where(|target| {
                target.screen == *from && target.widget == key && target.page != page
            });
            return Ok(());
        }
        let (width, height) = (source.bounds.width, source.bounds.height);
        let mut widget = source.widgets.remove(index);
        let target = self.screen_mut(to)?;
        widget.page_id = Some(page.into());
        if width > 0. && height > 0. {
            widget.frame.x = (widget.frame.x * target.bounds.width / width).round();
            widget.frame.y = (widget.frame.y * target.bounds.height / height).round();
        }
        widget.clamp(&target.bounds);
        target.widgets.push(widget);
        self.cancel_geometry_where(|target| target.screen == *from && target.widget == key);
        Ok(())
    }
    /// Fill absent templates without replacing the user's saved overrides.
    pub fn register_type(&mut self, kind: &str, shipped: Template, resolve: ResolveSettings) {
        self.data
            .widget_templates
            .entry(kind.into())
            .or_insert(shipped);
        self.resolvers.insert(kind.into(), resolve);
    }
    pub fn reset_settings(&mut self, id: &ScreenId, key: &str) -> Result<()> {
        self.replace_settings(id, key, Fields::new())
    }
    pub(super) fn replace_settings(
        &mut self,
        id: &ScreenId,
        key: &str,
        mut settings: Fields,
    ) -> Result<()> {
        let target = self.instance(id, key)?;
        let size = self.resolved_size(target, &mut settings)?;
        let geometry_owned = self.has_geometry_gesture(id, key);
        let widget = self.instance_mut(id, key)?;
        widget.settings = settings;
        if let Some(size) = size.filter(|_| !geometry_owned) {
            widget.frame.width = size.width;
            widget.frame.height = size.height;
        }
        Ok(())
    }
    pub fn copy_settings(&mut self, id: &ScreenId, key: &str, source: &str) -> Result<()> {
        let target = self.instance(id, key)?;
        let other = self
            .layout(&id.layout)
            .ok_or(Error::Missing)?
            .instances()
            .find(|widget| widget.id == source && source != key && widget.r#type == target.r#type)
            .ok_or(Error::Missing)?;
        self.replace_settings(id, key, other.settings.clone())
    }
    pub fn remove_copy(&mut self, id: &ScreenId, key: &str) -> Result<()> {
        if self.ordinal(id, key).ok_or(Error::Missing)?.0 == 1 {
            return Err(Error::Original);
        }
        self.screen_mut(id)?
            .widgets
            .retain(|widget| widget.id != key);
        self.cancel_geometry_where(|target| target.screen == *id && target.widget == key);
        Ok(())
    }
    pub fn remove_type(&mut self, id: &ScreenId, page: &str, kind: &str) -> Result<usize> {
        let widgets = &mut self.screen_mut(id)?.widgets;
        let before = widgets.len();
        let mut first = true;
        widgets.retain_mut(|widget| {
            if !widget.matches(page, kind) {
                return true;
            }
            widget.enabled = false;
            std::mem::take(&mut first)
        });
        let removed = before - widgets.len();
        self.prune_geometry();
        Ok(removed)
    }
    pub fn disable(&mut self, id: &ScreenId, page: &str, kind: &str) -> Result<()> {
        for widget in &mut self.screen_mut(id)?.widgets {
            if widget.matches(page, kind) {
                widget.enabled = false
            }
        }
        self.prune_geometry();
        Ok(())
    }
    pub fn enable(&mut self, id: &ScreenId, page: &str, kind: &str) -> Result<String> {
        self.place(id, page, kind, false)
    }
    pub fn add_widget(&mut self, id: &ScreenId, page: &str, kind: &str) -> Result<String> {
        self.place(id, page, kind, true)
    }
    fn place(&mut self, id: &ScreenId, page: &str, kind: &str, center: bool) -> Result<String> {
        let screen = self
            .screen(id)
            .filter(|screen| screen.has(page))
            .ok_or(Error::Missing)?;
        let existing = screen
            .widgets
            .iter()
            .filter(|widget| widget.matches(page, kind))
            .min_by_key(|widget| !widget.enabled);
        let layout = self.layout(&id.layout).ok_or(Error::Missing)?;
        let mut widget = if let Some(source) = existing {
            if source.enabled && !center {
                return Ok(source.id.clone());
            }
            let mut widget = source.clone();
            if source.enabled {
                widget.id = layout.fresh(kind, true);
            }
            widget
        } else {
            let template = self.data.widget_templates.get(kind).ok_or(Error::Missing)?;
            Widget {
                id: layout.fresh(kind, false),
                r#type: kind.into(),
                page_id: Some(page.into()),
                enabled: true,
                hotkeys: None,
                settings: template.settings.clone(),
                design: template.design.clone(),
                extra: Fields::new(),
                frame: Rect {
                    x: 0.,
                    y: 0.,
                    width: template.size.width,
                    height: template.size.height,
                    z: None,
                    extra: Fields::new(),
                },
            }
        };
        widget.enabled = true;
        if center || existing.is_none() {
            widget.frame.z = Some(layout.top());
            widget.frame.x = ((screen.bounds.width - widget.frame.width) / 2.).round();
            widget.frame.y = ((screen.bounds.height - widget.frame.height) / 2.).round();
            if !center {
                for _ in 0..screen.widgets.len() {
                    if !screen.widgets.iter().any(|other| {
                        other.enabled
                            && other.page_id == widget.page_id
                            && (other.frame.x - widget.frame.x).abs() < CASCADE
                            && (other.frame.y - widget.frame.y).abs() < CASCADE
                    }) {
                        break;
                    }
                    widget.frame.x += CASCADE;
                    widget.frame.y += CASCADE;
                }
            }
            widget.clamp(&screen.bounds);
        }
        let insert_after = existing
            .filter(|source| source.enabled)
            .map(|source| source.id.clone());
        let key = widget.id.clone();
        let widgets = &mut self.screen_mut(id)?.widgets;
        if let Some(entry) = widgets.iter_mut().find(|entry| entry.id == key) {
            *entry = widget
        } else if let Some(index) = widgets
            .iter()
            .position(|entry| Some(&entry.id) == insert_after.as_ref())
        {
            widgets.insert(index + 1, widget);
        } else {
            widgets.push(widget)
        }
        Ok(key)
    }
}

impl Screens {
    fn hotkey_pages(&self, now: Instant) -> Vec<(String, String)> {
        let Some(layout) = self.active() else {
            return Vec::new();
        };
        layout
            .monitors
            .iter()
            .filter_map(|monitor| {
                let id = ScreenId::new(&layout.id, &monitor.name);
                Some((monitor.name.clone(), self.visible(&id, now)?.to_string()))
            })
            .collect()
    }

    pub(crate) fn toggle_hotkey_visibility(&mut self, kind: &str, now: Instant) -> bool {
        let pages = self.hotkey_pages(now);
        let Some(layout) = self
            .data
            .layouts
            .iter_mut()
            .find(|layout| Some(&layout.id) == self.data.active_layout_id.as_ref())
        else {
            return false;
        };
        let targets = layout
            .monitors
            .iter_mut()
            .filter_map(|monitor| {
                let (_, page) = pages.iter().find(|(name, _)| *name == monitor.name)?;
                Some(monitor.widgets.iter_mut().filter(move |widget| {
                    widget.matches(page, kind) && widget.hotkeys != Some(false)
                }))
            })
            .flatten()
            .collect::<Vec<_>>();
        let enabled = !targets.iter().any(|widget| widget.enabled);
        let changed = !targets.is_empty();
        for widget in targets {
            widget.enabled = enabled;
        }
        changed
    }

    pub(crate) fn cycle_hotkey_setting(&mut self, action: &str, now: Instant) -> bool {
        let (kind, setting, values): (&str, &str, &[&str]) = match action {
            "standings:cycle-view-mode" => {
                ("standings", "viewMode", &["all", "grouped", "cycling"])
            }
            "delta:cycle-reference" => (
                "delta",
                "reference",
                &[
                    "personal_best",
                    "personal_optimal",
                    "session_best",
                    "session_optimal",
                    "session_last",
                ],
            ),
            _ => return false,
        };
        let pages = self.hotkey_pages(now);
        let Some(layout) = self.active() else {
            return false;
        };
        let leader = layout
            .monitors
            .iter()
            .filter_map(|monitor| {
                let (_, page) = pages.iter().find(|(name, _)| *name == monitor.name)?;
                Some(
                    monitor
                        .widgets
                        .iter()
                        .filter(move |widget| widget.matches(page, kind))
                        .map(move |widget| (monitor, widget)),
                )
            })
            .flatten()
            .min_by_key(|(monitor, widget)| {
                (
                    !widget.enabled,
                    widget.hotkeys == Some(false),
                    monitor.remote(),
                )
            });
        let marked = || {
            layout
                .monitors
                .iter()
                .filter_map(|monitor| {
                    let (_, page) = pages.iter().find(|(name, _)| *name == monitor.name)?;
                    Some(
                        monitor
                            .widgets
                            .iter()
                            .filter(move |widget| {
                                widget.matches(page, kind) && widget.hotkeys != Some(false)
                            })
                            .map(move |widget| {
                                (ScreenId::new(&layout.id, &monitor.name), widget.id.clone())
                            }),
                    )
                })
                .flatten()
        };
        let Some((id, widget)) = leader
            .filter(|(_, widget)| widget.hotkeys != Some(false))
            .map(|(monitor, widget)| (ScreenId::new(&layout.id, &monitor.name), widget.id.clone()))
            .or_else(|| marked().next())
        else {
            return false;
        };
        let targets = marked().collect::<Vec<_>>();
        let current = self.panel_widget(&super::PanelTarget::Instance {
            layout: id.layout,
            widget,
        });
        let value = current
            .as_ref()
            .and_then(|current| current.settings.get(setting))
            .and_then(serde_json::Value::as_str)
            .or_else(|| {
                self.data
                    .widget_templates
                    .get(kind)
                    .and_then(|template| template.settings.get(setting))
                    .and_then(serde_json::Value::as_str)
            })
            .or_else(|| values.first().copied());
        let next = value
            .and_then(|value| values.iter().position(|candidate| *candidate == value))
            .map_or(0, |index| (index + 1) % values.len());
        for (screen, widget) in targets {
            if let Ok(widget) = self.instance_mut(&screen, &widget) {
                widget.settings.insert(setting.into(), values[next].into());
            }
        }
        true
    }
}

use super::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EditorMonitorKind {
    Attached,
    Physical { widget_count: usize },
    Remote { widget_count: usize },
}

#[derive(Clone, Debug)]
pub struct EditorMonitorChoice {
    pub id: ScreenId,
    pub bounds: Geometry,
    pub kind: EditorMonitorKind,
}

pub struct EditorPagePicker<'screen> {
    pub selected: &'screen str,
    pub pages: Vec<EditorPageChoice<'screen>>,
}

impl EditorPagePicker<'_> {
    pub fn can_cycle(&self) -> bool {
        self.pages.len() > 1
    }
}

pub struct EditorPageChoice<'screen> {
    pub id: &'screen str,
    pub name: &'screen str,
    pub number: usize,
}

impl Screens {
    pub fn editor_monitor_choices(
        &self,
        attached: &[(String, Geometry)],
    ) -> Vec<EditorMonitorChoice> {
        let Some(layout) = self.editor().and_then(|id| self.layout(id)) else {
            return Vec::new();
        };
        let widget_count = |monitor: &Monitor| {
            monitor
                .widgets
                .iter()
                .filter(|widget| widget.enabled)
                .count()
        };
        let physical = attached.iter().filter_map(|(name, bounds)| {
            let existing = layout.monitors.iter().find(|monitor| &monitor.name == name);
            let kind = match existing {
                Some(monitor) if monitor.remote() => return None,
                Some(monitor) => EditorMonitorKind::Physical {
                    widget_count: widget_count(monitor),
                },
                None => EditorMonitorKind::Attached,
            };

            Some(EditorMonitorChoice {
                id: ScreenId::new(&layout.id, name),
                bounds: *bounds,
                kind,
            })
        });
        let remote = layout
            .monitors
            .iter()
            .filter(|monitor| monitor.remote())
            .map(|monitor| EditorMonitorChoice {
                id: ScreenId::new(&layout.id, &monitor.name),
                bounds: Geometry::from(&monitor.bounds),
                kind: EditorMonitorKind::Remote {
                    widget_count: widget_count(monitor),
                },
            });

        physical.chain(remote).collect()
    }

    pub fn choose_editor_monitor(&mut self, choice: &EditorMonitorChoice) -> Result<()> {
        self.ensure_editor_target(&choice.id)?;
        if let Some(monitor) = self.screen(&choice.id) {
            if monitor.remote() == matches!(choice.kind, EditorMonitorKind::Remote { .. }) {
                return Ok(());
            }

            return Err(Error::Inactive);
        }

        if choice.kind != EditorMonitorKind::Attached {
            return Err(Error::Missing);
        }

        self.add_physical_screen(&choice.id, choice.bounds)
    }

    pub fn remove_editor_monitor(&mut self, id: &ScreenId) -> Result<()> {
        self.ensure_editor_target(id)?;
        self.remove_screen(id)
    }

    pub fn editor_page_picker(&self, id: &ScreenId) -> Option<EditorPagePicker<'_>> {
        self.ensure_editor_target(id).ok()?;
        let monitor = self.screen(id)?;
        let pages = monitor
            .ordered()
            .iter()
            .enumerate()
            .map(|(index, page)| EditorPageChoice {
                id: &page.id,
                name: &page.name,
                number: index + 1,
            })
            .collect();

        Some(EditorPagePicker {
            selected: monitor.permanent(),
            pages,
        })
    }

    pub fn select_editor_page(&mut self, id: &ScreenId, page: &str) -> Result<()> {
        self.ensure_editor_target(id)?;
        self.select(id, page)
    }

    pub fn add_editor_page(&mut self, id: &ScreenId, page: &str) -> Result<()> {
        self.ensure_editor_target(id)?;
        self.add_page(id, page)
    }

    pub fn cycle_editor_page(&mut self, id: &ScreenId, direction: Direction) -> Result<()> {
        let options = self.editor_page_picker(id).ok_or(Error::Inactive)?;
        let index = options
            .pages
            .iter()
            .position(|page| page.id == options.selected)
            .ok_or(Error::Missing)?;
        let next = options.pages[direction.step(index, options.pages.len())]
            .id
            .to_owned();

        self.select_editor_page(id, &next)
    }

    fn ensure_editor_target(&self, id: &ScreenId) -> Result<()> {
        if self.editor() == Some(&id.layout) {
            Ok(())
        } else {
            Err(Error::Inactive)
        }
    }
}

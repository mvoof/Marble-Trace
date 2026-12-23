use super::*;
use crate::profile::schema::Rect;
use serde_json::Value;

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum PanelTarget {
    Template(String),
    Instance { layout: String, widget: String },
}

#[derive(Clone, Debug)]
pub enum WidgetEdit {
    Setting(String, Value),
    Layer(f64),
    Enabled(bool),
    Hotkeys(bool),
    Reset,
}

fn apply(widget: &mut Widget, edit: WidgetEdit) -> Result<()> {
    match edit {
        WidgetEdit::Setting(key, value) => {
            widget.settings.insert(key, value);
        }
        WidgetEdit::Layer(value) => {
            if !value.is_finite() {
                return Err(Error::InvalidProfile);
            }
            widget.frame.z = Some(value);
        }
        WidgetEdit::Enabled(enabled) => widget.enabled = enabled,
        WidgetEdit::Hotkeys(enabled) => widget.hotkeys = Some(enabled),
        WidgetEdit::Reset => widget.settings.clear(),
    }
    Ok(())
}

impl Screens {
    fn locate(&self, layout: &str, widget: &str) -> Option<ScreenId> {
        let screen = self
            .layout(layout)?
            .monitors
            .iter()
            .find(|screen| screen.widgets.iter().any(|entry| entry.id == widget))?;
        Some(ScreenId::new(layout, &screen.name))
    }

    pub fn panel_widget(&self, target: &PanelTarget) -> Option<Widget> {
        match target {
            PanelTarget::Template(kind) => {
                let template = self.data.widget_templates.get(kind)?;
                Some(Widget {
                    id: kind.clone(),
                    r#type: kind.clone(),
                    page_id: None,
                    enabled: template.enabled,
                    hotkeys: None,
                    frame: Rect {
                        x: 0.,
                        y: 0.,
                        width: template.size.width,
                        height: template.size.height,
                        z: self.template_layers.get(kind).copied(),
                        extra: Fields::new(),
                    },
                    design: template.design.clone(),
                    settings: template.settings.clone(),
                    extra: Fields::new(),
                })
            }
            PanelTarget::Instance { layout, widget } => self
                .instance(&self.locate(layout, widget)?, widget)
                .ok()
                .cloned(),
        }
    }

    pub fn edit_widget(&mut self, target: &PanelTarget, edit: WidgetEdit) -> Result<()> {
        let previous = self.panel_widget(target).ok_or(Error::Missing)?;
        let mut next = previous.clone();
        if matches!(edit, WidgetEdit::Reset) {
            if let PanelTarget::Instance { layout, widget } = target {
                let owner = self.locate(layout, widget).ok_or(Error::Missing)?;
                return self.reset_settings(&owner, widget);
            }
        }
        let settings_changed = matches!(edit, WidgetEdit::Setting(..) | WidgetEdit::Reset);
        let layer_changed = matches!(edit, WidgetEdit::Layer(_));
        apply(&mut next, edit)?;
        match target {
            PanelTarget::Template(kind) => {
                if layer_changed {
                    if let Some(layer) = next.frame.z {
                        self.template_layers.insert(kind.clone(), layer);
                    }
                    return Ok(());
                }
                if settings_changed {
                    if let Some(size) = self.resolved_size(&previous, &mut next.settings)? {
                        next.frame.width = size.width;
                        next.frame.height = size.height;
                    }
                }
                self.store_template(kind, next)
            }
            PanelTarget::Instance { layout, widget } => {
                let owner = self.locate(layout, widget).ok_or(Error::Missing)?;
                if settings_changed {
                    return self.replace_settings(&owner, widget, next.settings);
                }
                *self.instance_mut(&owner, widget)? = next;
                self.prune_geometry();
                Ok(())
            }
        }
    }

    pub(super) fn resolved_size(
        &self,
        previous: &Widget,
        settings: &mut Fields,
    ) -> Result<Option<Size>> {
        let size = self
            .resolvers
            .get(&previous.r#type)
            .and_then(|resolve| resolve(previous, settings));
        if let Some(size) = size.as_ref() {
            if !size.width.is_finite()
                || !size.height.is_finite()
                || size.width <= 0.
                || size.height <= 0.
            {
                return Err(Error::InvalidProfile);
            }
        }
        Ok(size)
    }

    fn store_template(&mut self, kind: &str, next: Widget) -> Result<()> {
        let template = self
            .data
            .widget_templates
            .get_mut(kind)
            .ok_or(Error::Missing)?;
        template.enabled = next.enabled;
        template.size.width = next.frame.width;
        template.size.height = next.frame.height;
        template.settings = next.settings;
        self.edited_templates.insert(kind.into());
        Ok(())
    }
}

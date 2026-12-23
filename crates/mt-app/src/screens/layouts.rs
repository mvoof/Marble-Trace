use super::*;

impl Screens {
    pub fn create_layout(
        &mut self,
        id: &str,
        name: &str,
        created_at: u64,
        primary: Option<(&str, Geometry)>,
    ) -> Result<()> {
        let name = name.trim();
        if id.is_empty() || name.is_empty() {
            return Err(Error::InvalidProfile);
        }
        if self.layout(id).is_some() {
            return Err(Error::Duplicate);
        }
        let monitors = primary
            .map(|(name, bounds)| Monitor::physical(name, bounds))
            .transpose()?
            .into_iter()
            .collect();
        self.data.layouts.push(Layout {
            id: id.into(),
            name: name.into(),
            created_at: created_at.into(),
            monitors,
            extra: Fields::new(),
        });
        Ok(())
    }

    /// Background storage is supplied by the owner. Return screens whose images were skipped.
    pub fn clone_layout(
        &mut self,
        source: &str,
        id: &str,
        created_at: u64,
        mut copy_image: impl FnMut(&str, &str) -> Option<String>,
    ) -> Result<Vec<String>> {
        if id.is_empty() || self.layout(id).is_some() {
            return Err(Error::Duplicate);
        }
        let mut layout = self.layout(source).ok_or(Error::Missing)?.clone();
        layout.id = id.into();
        layout.created_at = created_at.into();
        layout.name.push_str(" (Copy)");
        let mut skipped = Vec::new();
        let legacy = layout.extra.remove("backgroundImages");
        for screen in &mut layout.monitors {
            let image = screen
                .extra
                .remove("backgroundImage")
                .or_else(|| legacy.as_ref()?.get(&screen.name).cloned());
            if let Some(image) = image {
                if let Some(path) = image.as_str().and_then(|path| copy_image(path, id)) {
                    screen.extra.insert("backgroundImage".into(), path.into());
                } else {
                    skipped.push(screen.name.clone())
                }
            }
        }
        self.data.layouts.push(layout);
        Ok(skipped)
    }
    pub fn rename_layout(&mut self, id: &str, name: &str) -> Result<()> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::InvalidProfile);
        }
        let layout = self
            .data
            .layouts
            .iter_mut()
            .find(|layout| layout.id == id)
            .ok_or(Error::Missing)?;
        layout.name = name.into();
        Ok(())
    }

    pub fn remove_layout(&mut self, id: &str) -> Result<()> {
        let index = self
            .data
            .layouts
            .iter()
            .position(|layout| layout.id == id)
            .ok_or(Error::Missing)?;
        self.data.layouts.remove(index);
        if self.editor() == Some(id) {
            self.close_editor();
        }
        if self.data.active_layout_id.as_deref() == Some(id) {
            if let Some(first) = self.data.layouts.first() {
                let fallback = first.id.clone();
                self.activate(&fallback)?;
            } else {
                self.data.active_layout_id = None;
                self.cancel_geometry_source(GestureSource::Overlay);
                self.presses.clear();
            }
        }
        self.remove_layout_rules(id);
        Ok(())
    }

    pub fn remove_screen(&mut self, id: &ScreenId) -> Result<()> {
        let layout = self
            .data
            .layouts
            .iter_mut()
            .find(|layout| layout.id == id.layout)
            .ok_or(Error::Missing)?;
        let index = layout
            .monitors
            .iter()
            .position(|screen| screen.name == id.name)
            .ok_or(Error::Missing)?;
        layout.monitors.remove(index);
        backgrounds::remove_legacy_background(layout, &id.name);
        self.presses.retain(|press| press.screen != *id);
        self.cancel_geometry_where(|target| target.screen == *id);
        self.screen_moves.retain(|_, screen| screen != id);
        Ok(())
    }
}

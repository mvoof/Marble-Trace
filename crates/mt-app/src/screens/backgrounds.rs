use super::*;

pub fn background_source<'layout>(
    layout: &'layout Layout,
    screen: &'layout Monitor,
) -> Option<&'layout str> {
    screen
        .extra
        .get("backgroundImage")
        .and_then(serde_json::Value::as_str)
        .or_else(|| {
            layout
                .extra
                .get("backgroundImages")?
                .get(&screen.name)?
                .as_str()
        })
}

pub(super) fn remove_legacy_background(layout: &mut Layout, screen: &str) {
    if let Some(images) = layout
        .extra
        .get_mut("backgroundImages")
        .and_then(serde_json::Value::as_object_mut)
    {
        images.remove(screen);
        if images.is_empty() {
            layout.extra.remove("backgroundImages");
        }
    }
}

impl Screens {
    pub fn background(&self, id: &ScreenId) -> Option<&str> {
        background_source(self.layout(&id.layout)?, self.screen(id)?)
    }

    pub fn set_background(&mut self, id: &ScreenId, source: Option<String>) -> Result<()> {
        let layout = self
            .data
            .layouts
            .iter_mut()
            .find(|layout| layout.id == id.layout)
            .ok_or(Error::Missing)?;
        let screen = layout
            .monitors
            .iter_mut()
            .find(|screen| screen.name == id.name)
            .ok_or(Error::Missing)?;
        if let Some(source) = source {
            screen.extra.insert("backgroundImage".into(), source.into());
        } else {
            screen.extra.remove("backgroundImage");
        }
        remove_legacy_background(layout, &id.name);
        Ok(())
    }
}

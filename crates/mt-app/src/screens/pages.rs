use super::*;

impl Screens {
    pub fn paging_target(&self) -> Result<ScreenId> {
        self.target_at(None)
    }
    pub fn cycle_target(&mut self, direction: Direction) -> Result<ScreenId> {
        let target = self.target_at(Some(direction))?;
        self.target = Some(target.name.clone());
        Ok(target)
    }
    fn target_at(&self, direction: Option<Direction>) -> Result<ScreenId> {
        let layout = self.active().ok_or(Error::NoPagingTarget)?;
        let targets: Vec<_> = layout
            .monitors
            .iter()
            .filter(|screen| screen.ordered().len() > 1)
            .collect();
        if targets.is_empty() {
            return Err(Error::NoPagingTarget);
        }
        let current = targets
            .iter()
            .position(|screen| Some(&screen.name) == self.target.as_ref())
            .unwrap_or_default();
        let index = direction.map_or(current, |direction| direction.step(current, targets.len()));
        Ok(ScreenId::new(&layout.id, &targets[index].name))
    }
    pub fn step_key(&mut self, key: &str, direction: Direction, now: Instant) -> Result<()> {
        let layout = self.active().ok_or(Error::Inactive)?;
        let screen = layout
            .monitors
            .iter()
            .find(|screen| screen.paging_key().as_deref() == Some(key))
            .ok_or(Error::Missing)?;
        self.cycle(&ScreenId::new(&layout.id, &screen.name), direction, now)
    }
    pub fn add_page(&mut self, id: &ScreenId, page: &str) -> Result<()> {
        let screen = self.screen_mut(id)?;
        if page.is_empty() || screen.has(page) {
            return Err(Error::Duplicate);
        }
        screen.pages.get_or_insert_default().push(Page::blank(page));
        screen.last_page_id = Some(page.into());
        self.cancel_geometry_where(|target| target.screen == *id && target.page != page);
        Ok(())
    }
    pub fn configure_page(
        &mut self,
        id: &ScreenId,
        page: &str,
        name: &str,
        hold: Option<bool>,
    ) -> Result<()> {
        let entry = self
            .screen_mut(id)?
            .pages
            .iter_mut()
            .flatten()
            .find(|entry| entry.id == page)
            .ok_or(Error::Missing)?;
        entry.name = name.trim().into();
        if entry.hold_to_show != hold {
            entry.hold_to_show = hold;
            self.cancel_page(id, page);
        }
        Ok(())
    }
    pub fn rename_page(&mut self, id: &ScreenId, page: &str, name: &str) -> Result<()> {
        let hold = self
            .screen(id)
            .and_then(|screen| screen.ordered().iter().find(|entry| entry.id == page))
            .ok_or(Error::Missing)?
            .hold_to_show;
        self.configure_page(id, page, name, hold)
    }

    pub fn set_page_hold(&mut self, id: &ScreenId, page: &str, hold: bool) -> Result<()> {
        let name = self
            .screen(id)
            .and_then(|screen| screen.ordered().iter().find(|entry| entry.id == page))
            .ok_or(Error::Missing)?
            .name
            .clone();
        self.configure_page(id, page, &name, Some(hold))
    }
    fn cancel_page(&mut self, id: &ScreenId, page: &str) {
        self.presses
            .retain(|press| press.screen != *id || press.page != page)
    }
    pub fn move_page(&mut self, id: &ScreenId, page: &str, to: usize) -> Result<()> {
        let pages = self.screen_mut(id)?.pages.as_mut().ok_or(Error::Missing)?;
        let from = pages
            .iter()
            .position(|entry| entry.id == page)
            .ok_or(Error::Missing)?;
        if to >= pages.len() {
            return Err(Error::Missing);
        }
        let moved = pages.remove(from);
        pages.insert(to, moved);
        Ok(())
    }
    pub fn delete_page(&mut self, id: &ScreenId, page: &str) -> Result<()> {
        let screen = self.screen_mut(id)?;
        if !screen.has(page) {
            return Err(Error::Missing);
        }
        if screen.ordered().len() == 1 {
            return Err(Error::LastPage);
        }
        screen
            .widgets
            .retain(|widget| widget.page_id.as_deref() != Some(page));
        screen
            .pages
            .as_mut()
            .ok_or(Error::Missing)?
            .retain(|entry| entry.id != page);
        if screen.last_page_id.as_deref() == Some(page) {
            screen.last_page_id = None;
        }
        self.cancel_page(id, page);
        self.cancel_geometry_where(|target| target.screen == *id && target.page == page);
        Ok(())
    }
}

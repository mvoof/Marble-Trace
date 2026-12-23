use gpui::{prelude::*, *};
use gpui_base::ElementExt;
use std::{cell::Cell, rc::Rc};

#[derive(Clone)]
pub struct PopoverAnchor {
    trigger_bounds: Rc<Cell<Bounds<Pixels>>>,
    panel_bounds: Rc<Cell<Bounds<Pixels>>>,
    trigger_focus: FocusHandle,
    first_item: FocusHandle,
}

#[derive(Clone, Copy)]
pub enum Placement {
    BelowTrigger,
    BelowTriggerEnd,
    BelowCenter(Bounds<Pixels>),
    At(Point<Pixels>),
}

pub struct Position {
    pub placement: Placement,
    pub gap: Pixels,
    pub priority: usize,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Dismiss {
    Outside(Point<Pixels>),
    Escape,
}

impl PopoverAnchor {
    pub fn new(cx: &App) -> Self {
        Self {
            trigger_bounds: Default::default(),
            panel_bounds: Default::default(),
            trigger_focus: cx.focus_handle(),
            first_item: cx.focus_handle(),
        }
    }

    pub fn trigger_focus(&self) -> &FocusHandle {
        &self.trigger_focus
    }

    pub fn first_item(&self) -> &FocusHandle {
        &self.first_item
    }

    pub fn original_width(&self) -> Pixels {
        self.trigger_bounds.get().size.width
    }

    pub fn contains_panel(&self, position: Point<Pixels>) -> bool {
        self.panel_bounds.get().contains(&position)
    }

    pub fn restore(&self, window: &mut Window, cx: &mut App) {
        window.focus(&self.trigger_focus, cx);
    }

    pub fn track<V: Render>(
        &self,
        trigger: Stateful<Div>,
        open: bool,
        cx: &Context<V>,
    ) -> Stateful<Div> {
        let bounds = self.trigger_bounds.clone();
        let owner = cx.weak_entity();

        trigger
            .track_focus(&self.trigger_focus)
            .aria_expanded(open)
            .on_prepaint(move |area, window, cx| {
                if bounds.replace(area) != area && open {
                    let owner = owner.clone();
                    window.defer(cx, move |_, cx| {
                        let _ = owner.update(cx, |_, cx| cx.notify());
                    });
                }
            })
    }

    pub fn popup<V: Render>(
        &self,
        content: Stateful<Div>,
        position: Position,
        cx: &Context<V>,
        on_dismiss: impl Fn(&mut V, Dismiss, &mut Window, &mut Context<V>) + 'static,
    ) -> Deferred {
        let trigger = self.trigger_bounds.clone();
        let panel = self.panel_bounds.clone();
        let outside = Rc::new(on_dismiss);
        let escape = outside.clone();
        let anchor = self.clone();
        let content = content
            .on_mouse_down_out(
                cx.listener(move |view, event: &MouseDownEvent, window, cx| {
                    if outside_click(event.position, trigger.get(), panel.get()) {
                        outside(view, Dismiss::Outside(event.position), window, cx);
                    }
                }),
            )
            .on_key_down(cx.listener(move |view, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" && !event.is_held {
                    anchor.restore(window, cx);
                    escape(view, Dismiss::Escape, window, cx);
                    cx.stop_propagation();
                }
            }));
        let panel = self.panel_bounds.clone();
        let aligned = anchored().snap_to_window_with_margin(crate::toolbar::GAP);
        let aligned = match position.placement {
            Placement::BelowTrigger => {
                aligned.attach(self.trigger_bounds.get(), Anchor::BottomLeft)
            }
            Placement::BelowTriggerEnd => aligned
                .anchor(Anchor::TopRight)
                .attach(self.trigger_bounds.get(), Anchor::BottomRight),
            Placement::BelowCenter(bounds) => aligned
                .anchor(Anchor::TopCenter)
                .attach(bounds, Anchor::BottomCenter),
            Placement::At(point) => aligned.position(point),
        };

        deferred(
            aligned
                .offset(point(px(0.), position.gap))
                .child(content.on_prepaint(move |area, _, _| panel.set(area))),
        )
        .with_priority(position.priority)
    }
}

fn outside_click(position: Point<Pixels>, trigger: Bounds<Pixels>, panel: Bounds<Pixels>) -> bool {
    !trigger.contains(&position) && !panel.contains(&position)
}

#[cfg(test)]
mod tests {
    use super::{Bounds, outside_click, point, px, size};

    #[test]
    fn pressing_the_trigger_or_panel_does_not_dismiss_before_click() {
        let trigger = Bounds::new(point(px(12.), px(10.)), size(px(38.), px(26.)));
        let panel = Bounds::new(point(px(12.), px(42.)), size(px(220.), px(60.)));
        assert!(!outside_click(point(px(28.), px(21.)), trigger, panel));
        assert!(!outside_click(point(px(28.), px(58.)), trigger, panel));
        assert!(outside_click(point(px(52.), px(21.)), trigger, panel));
    }
}

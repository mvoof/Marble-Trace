use crate::{
    control, dialog,
    input::{InputState, field},
    line, parse_color, swatch,
};
use gpui::{prelude::*, *};
use mt_design::Catalog;

const COLORS: [u32; 8] = [
    0xe0e0e0, 0x8b8e98, 0xff5a5a, 0xfbbf24, 0x4ade80, 0x38bdf8, 0xb366ff, 0xff75b5,
];
const HEX: usize = COLORS.len();
const CANCEL: usize = HEX + 1;
const SAVE: usize = CANCEL + 1;

pub struct ColorPicker {
    title: String,
    catalog: Catalog,
    focus: Vec<FocusHandle>,
    field: Entity<InputState>,
}
#[derive(Clone, Copy)]
pub enum Choice {
    Cancel,
    Save(u32),
}
impl EventEmitter<Choice> for ColorPicker {}
impl ColorPicker {
    pub fn new(
        title: String,
        catalog: Catalog,
        color: u32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut focus: Vec<_> = (0..=SAVE).map(|_| cx.focus_handle()).collect();
        let field = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(format!("#{color:06X}"))
                .placeholder("#RRGGBB")
        });
        focus[HEX] = field.focus_handle(cx);
        cx.observe(&field, |_, _, cx| cx.notify()).detach();
        window.focus(&focus[HEX], cx);
        Self {
            title,
            catalog,
            focus,
            field,
        }
    }
    fn activate(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        match index {
            CANCEL => cx.emit(Choice::Cancel),
            SAVE | HEX => {
                if let Some(value) = parse_color(&self.field.read(cx).value()) {
                    cx.emit(Choice::Save(value))
                } else {
                    window.focus(&self.focus[HEX], cx)
                }
            }
            _ => {
                window.focus(&self.focus[index], cx);
                self.field.update(cx, |field, cx| {
                    field.set_value(format!("#{:06X}", COLORS[index]), window, cx);
                });
            }
        }
    }
    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self
            .focus
            .iter()
            .position(|handle| handle.is_focused(window))
        else {
            return;
        };
        match event.keystroke.key.as_str() {
            "escape" => cx.emit(Choice::Cancel),
            "enter" if index == HEX => self.activate(HEX, window, cx),
            "tab" => {
                let step = if event.keystroke.modifiers.shift {
                    SAVE
                } else {
                    1
                };
                window.focus(&self.focus[(index + step) % self.focus.len()], cx);
            }
            _ => return,
        }
        cx.stop_propagation();
    }
    fn button(&self, index: usize, body: Div, cx: &Context<Self>) -> Stateful<Div> {
        control(
            ("picker", index),
            &self.focus[index],
            body.p(px(6.)).rounded(px(5.)),
        )
        .on_click(cx.listener(move |picker, _, window, cx| picker.activate(index, window, cx)))
    }
}
impl Render for ColorPicker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let catalog = &self.catalog;
        let mut palette = line().gap(px(4.));
        for (index, color) in COLORS.iter().enumerate() {
            palette = palette.child(self.button(index, div().child(swatch(*color)), cx));
        }
        let value = parse_color(&self.field.read(cx).value());
        let body = div().flex().flex_col().gap(px(10.)).child(palette).child(
            line()
                .child(field(&self.field, window, cx))
                .child(match value {
                    Some(color) => swatch(color),
                    None => div().text_color(rgb(0xff5a5a)).child("#RRGGBB"),
                }),
        );
        let actions = line()
            .child(self.button(CANCEL, div().child(catalog.text("layoutEditor.cancel")), cx))
            .child(
                self.button(
                    SAVE,
                    div()
                        .when(value.is_none(), |button| button.opacity(0.45))
                        .child(catalog.text("crewPage.save")),
                    cx,
                ),
            );
        dialog(self.title.clone(), body, actions).capture_key_down(cx.listener(Self::key))
    }
}

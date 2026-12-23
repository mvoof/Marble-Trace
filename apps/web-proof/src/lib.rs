//! Temporary single-threaded GPUI browser probe for migration issue 10.
#![cfg(target_arch = "wasm32")]
use gpui::{AppContext, Application, Render, WindowBackgroundAppearance, WindowOptions};
use gpui_platform_web::{WebBackendPreference, WebPlatform};
use std::{rc::Rc, sync::Arc, time::Duration};
use wasm_bindgen::prelude::*;

#[path = "../../desktop/src/disc.rs"]
mod disc;
#[path = "../../desktop/src/proof_frame.rs"]
mod proof_frame;
use mt_presentation::{Appearance, Content, Item};
use mt_screen::standings;

#[wasm_bindgen]
pub fn launch(auto: bool, control: bool, json: &str) -> Result<(), JsError> {
    let frame: proof_frame::Frame = serde_json::from_str(json)?;
    gpui_platform::web_init();
    let backend = if auto {
        WebBackendPreference::Auto
    } else {
        WebBackendPreference::WebGl
    };
    Application::with_platform(Rc::new(WebPlatform::new_with_backend(false, backend))).run(
        move |app| {
            if let Err(error) = standings::load_fonts(app) {
                wasm_bindgen::throw_str(&error.to_string());
            }
            let options = WindowOptions {
                window_background: WindowBackgroundAppearance::Transparent,
                ..Default::default()
            };
            if control {
                let window = app.open_window(options, |_, app| app.new(|_| Control));
                app.spawn(async move |_| {
                    if let Err(error) = window.await {
                        wasm_bindgen::throw_str(&error.to_string());
                    }
                })
                .detach();
                return;
            }

            let window = app.open_window(options, move |_, app| {
                app.new(|_| Screen {
                    frame: Some(frame),
                    scene: None,
                })
            });
            app.spawn(async move |_| {
                if let Err(error) = window.await {
                    wasm_bindgen::throw_str(&error.to_string());
                }
            })
            .detach();
        },
    );
    Ok(())
}

struct Screen {
    frame: Option<proof_frame::Frame>,
    scene: Option<Scene>,
}

struct Scene {
    scale: f32,
    table: Item,
    map: [Arc<gpui::RenderImage>; 2],
    radar: Arc<gpui::RenderImage>,
    meter: Arc<gpui::RenderImage>,
    trace: Arc<gpui::RenderImage>,
}

impl Render for Screen {
    fn render(
        &mut self,
        window: &mut gpui::Window,
        context: &mut gpui::Context<Self>,
    ) -> impl gpui::IntoElement {
        use gpui::{div, img, prelude::*, px};
        let viewport = window.viewport_size();
        let scale = (viewport.width / px(1680.)).min(viewport.height / px(810.));
        if scale <= 0. {
            return div().into_any_element();
        }
        if let Some(mut frame) = self.frame.take() {
            frame.table.fit(scale);
            let density = scale * window.scale_factor();
            let mut fonts = disc::fonts();
            for font in [
                include_bytes!("../../desktop/assets/inter400.ttf").as_slice(),
                include_bytes!("../../desktop/assets/inter900.ttf").as_slice(),
                include_bytes!("../../desktop/assets/jetbrains-mono400.ttf").as_slice(),
            ] {
                fonts.fontdb_mut().load_font_data(font.to_vec());
            }
            let raster = |svg, width: f32, height: f32| {
                disc::raster_panel(
                    svg,
                    &fonts,
                    width,
                    (width * density).round() as u32,
                    (height * density).round() as u32,
                )
                .unwrap_or_else(|| wasm_bindgen::throw_str("Invalid vector layer"))
            };
            self.scene = Some(Scene {
                scale,
                table: Item {
                    id: "standings".into(),
                    frame: mt_presentation::Frame {
                        left: (1010. - frame.table.data.panel[2]) * scale / 2.,
                        top: (500. - frame.table.data.panel[3]) * scale / 2.,
                        width: frame.table.data.panel[2] * scale,
                        height: frame.table.data.panel[3] * scale,
                    },
                    appearance: Appearance {
                        opacity: 1.,
                        background: None,
                        border: None,
                    },
                    content: Content::Standings(Arc::new(frame.table.0)),
                },
                map: frame.map.map(|svg| raster(svg, 600., 600.)),
                radar: raster(frame.radar, 180., 180.),
                meter: raster(frame.meter, 240., 240.),
                trace: raster(frame.trace, 526., 120.),
            });
        }
        let Some(scene) = &self.scene else {
            return div().into_any_element();
        };
        let map = div().relative().size_full().children(
            scene
                .map
                .iter()
                .cloned()
                .map(|layer| img(layer).absolute().size_full()),
        );
        proof_frame::layout(
            scene.scale,
            mt_screen::compose(std::slice::from_ref(&scene.table), context),
            map,
            img(scene.radar.clone()).size_full(),
            img(scene.meter.clone()).size_full(),
            img(scene.trace.clone()).size_full(),
        )
        .into_any_element()
    }
}

struct Control;
impl Render for Control {
    fn render(
        &mut self,
        _: &mut gpui::Window,
        _: &mut gpui::Context<Self>,
    ) -> impl gpui::IntoElement {
        use gpui::prelude::*;
        let frame = gpui::ImageFrame::from_bgra(
            120,
            120,
            [0, 0, 255, 255].repeat(120 * 120),
            Duration::ZERO,
        )
        .unwrap_or_else(|_| wasm_bindgen::throw_str("Invalid control image"));
        let image = std::sync::Arc::new(gpui::RenderImage::from_frames([frame]));
        gpui::div()
            .size(gpui::px(400.))
            .bg(gpui::rgb(0x003366))
            .child(gpui::img(image).size(gpui::px(300.)))
    }
}

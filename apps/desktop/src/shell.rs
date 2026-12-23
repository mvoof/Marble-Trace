use std::{
    borrow::Cow,
    cell::{Cell, RefCell},
    collections::{HashMap, VecDeque},
    rc::Rc,
};

use gpui::{prelude::*, *};
pub use mt_app::interaction::HudMode;
use mt_app::{
    interaction::{InteractExit, Interaction},
    shell::ShellPreferences,
};
use mt_design::{theme::*, Catalog, Language};
use mt_model::app::hotkeys::Binding;
use std::time::Instant;

mod appearance;
mod bindings;
pub(crate) use bindings::{BindingsPage, Edit as BindingEdit};
pub(crate) mod header;
pub(crate) mod icons;
mod settings;
pub use settings::Tab as SettingsSection;

pub type ShellSettings = ShellPreferences;

type AppCallback = Rc<dyn Fn(&mut App)>;
type SaveCallback = Rc<dyn Fn(ShellSettings, &mut App)>;
type ModeCallback = Rc<dyn Fn(HudMode, Option<InteractExit>, &mut App)>;

pub struct ShellCallbacks {
    pub save: SaveCallback,
    pub exit: AppCallback,
    pub hide_to_tray: AppCallback,
    pub mode: ModeCallback,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum SimStatus {
    #[default]
    Idle,
    Waiting,
    Connected,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Section {
    #[default]
    Home,
    Widgets,
    Layouts,
    Crew,
    Analysis,
    Settings,
}

impl Section {
    fn title(self) -> &'static str {
        match self {
            Self::Home => "appHeader.sections.home",
            Self::Widgets => "appHeader.sections.widgets",
            Self::Layouts => "appHeader.sections.layouts",
            Self::Crew => "appHeader.sections.crew",
            Self::Analysis => "appHeader.sections.analysis",
            Self::Settings => "appHeader.sections.settings",
        }
    }
}

pub fn catalog_for(settings: &ShellSettings) -> Catalog {
    let locale = sys_locale::get_locale();
    let tag = settings.language.resolve(locale.as_deref()).tag();
    Catalog::new(Language::from_tag(tag).unwrap_or(Language::En))
}

type SelectBounds = Rc<Cell<Option<Bounds<Pixels>>>>;

type SectionView = Rc<dyn Fn(&Catalog, &mut Window, &mut App) -> AnyElement>;
type SectionExit = Rc<dyn Fn(&mut Window, &mut App)>;

pub struct Shell {
    settings: ShellSettings,
    callbacks: ShellCallbacks,
    catalog: Catalog,
    focus: FocusHandle,
    section: Section,
    views: HashMap<Section, SectionView>,
    section_exits: HashMap<Section, SectionExit>,
    settings_views: HashMap<settings::Tab, SectionView>,
    bindings: Option<Entity<BindingsPage>>,
    notices: VecDeque<String>,
    exit_requested: bool,
    exit_pending: bool,
    interaction: Interaction,
    settings_tab: settings::Tab,
    settings_scroll: ScrollHandle,
    settings_nav_scroll: ScrollHandle,
    settings_focus: RefCell<HashMap<ElementId, FocusHandle>>,
    reveal_focus: Rc<RefCell<Option<FocusHandle>>>,
    animation: Entity<appearance::Animation>,
    cursor_trail: Entity<appearance::CursorTrail>,
    page: Entity<ShellPage>,
    sim_status: SimStatus,
    open_select: Option<settings::OpenSelect>,
    select_bounds: RefCell<HashMap<&'static str, SelectBounds>>,
}

impl Shell {
    pub fn load_fonts(app: &App) -> anyhow::Result<()> {
        app.text_system().add_fonts(vec![
            Cow::Borrowed(include_bytes!("../assets/exo2.ttf")),
            Cow::Borrowed(include_bytes!("../assets/jetbrains-mono400.ttf")),
            Cow::Borrowed(include_bytes!(
                "../../../public/fonts/NotoSansSC-Regular.otf"
            )),
        ])
    }

    pub fn new(
        settings: ShellSettings,
        callbacks: ShellCallbacks,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let shell = cx.entity();
        let page = cx.new(|cx| ShellPage {
            shell: shell.downgrade(),
            _subscription: cx.observe(&shell, |_, _, cx| cx.notify()),
        });
        let mut interaction = Interaction::default();
        interaction.set_hidden(settings.hud.hide_all_widgets);
        Self {
            catalog: catalog_for(&settings),
            settings,
            callbacks,
            focus: cx.focus_handle(),
            section: Section::default(),
            views: Default::default(),
            section_exits: Default::default(),
            settings_views: Default::default(),
            bindings: None,
            notices: VecDeque::new(),
            exit_requested: false,
            exit_pending: false,
            interaction,
            settings_tab: settings::Tab::default(),
            settings_scroll: ScrollHandle::new(),
            settings_nav_scroll: ScrollHandle::new(),
            settings_focus: Default::default(),
            reveal_focus: Default::default(),
            animation: cx.new(|_| appearance::Animation::new(settings)),
            cursor_trail: cx.new(|cx| appearance::CursorTrail::new(window, cx)),
            page,
            sim_status: Default::default(),
            open_select: None,
            select_bounds: Default::default(),
        }
    }

    pub fn focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
    }

    pub fn set_sim_status(&mut self, status: SimStatus, cx: &mut Context<Self>) {
        if self.sim_status != status {
            self.sim_status = status;
            self.animation.update(cx, |animation, cx| {
                animation.set_connected(status == SimStatus::Connected, cx);
            });
            cx.notify();
        }
    }

    fn shows_cursor_trail(&self) -> bool {
        self.settings.header_animation
            && self.header_style() == mt_app::shell::HeaderAnimationMode::Holiday
            && self.settings.holiday_options.cursor_trail
    }

    fn header_style(&self) -> mt_app::shell::HeaderAnimationMode {
        appearance::style(&self.settings)
    }

    /// The callback owns its section content and receives the active locale on each render.
    pub fn attach_section(
        &mut self,
        section: Section,
        render: impl Fn(&Catalog, &mut Window, &mut App) -> AnyElement + 'static,
        cx: &mut Context<Self>,
    ) {
        self.views.insert(section, Rc::new(render));
        cx.notify();
    }

    pub fn on_section_exit(
        &mut self,
        section: Section,
        exit: impl Fn(&mut Window, &mut App) + 'static,
    ) {
        self.section_exits.insert(section, Rc::new(exit));
    }

    fn select_section(&mut self, next: Section, window: &mut Window, cx: &mut Context<Self>) {
        if next == Section::Settings {
            self.clear_binding_widget_filter(cx);
        }
        if self.section != next {
            if let Some(exit) = self.section_exits.get(&self.section) {
                exit(window, cx);
            }
            self.cancel_binding_capture(cx);
            self.section = next;
            cx.notify();
        }
    }

    /// The callback owns one Settings sidebar destination.
    pub fn attach_settings_section(
        &mut self,
        tab: SettingsSection,
        render: impl Fn(&Catalog, &mut Window, &mut App) -> AnyElement + 'static,
        cx: &mut Context<Self>,
    ) {
        self.settings_views.insert(tab, Rc::new(render));
        cx.notify();
    }

    pub fn attach_bindings(&mut self, page: Entity<BindingsPage>, cx: &mut Context<Self>) {
        self.bindings = Some(page.clone());
        cx.observe(&page, |_, _, cx| cx.notify()).detach();
        self.attach_settings_section(
            SettingsSection::Hotkeys,
            move |catalog, _, cx| {
                page.update(cx, |page, cx| page.localize(catalog.language(), cx));
                page.clone().into_any_element()
            },
            cx,
        );
    }

    pub fn cancel_binding_capture(&self, cx: &mut Context<Self>) {
        if let Some(page) = &self.bindings {
            page.update(cx, |page, cx| page.cancel(cx));
        }
    }

    fn clear_binding_widget_filter(&self, cx: &mut Context<Self>) {
        if let Some(page) = &self.bindings {
            page.update(cx, |page, cx| page.clear_widget_filter(cx));
        }
    }

    pub fn shows_bindings(&self) -> bool {
        self.section == Section::Settings && self.settings_tab == SettingsSection::Hotkeys
    }

    pub fn show_widget_bindings(
        &mut self,
        widget: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_section(Section::Settings, window, cx);
        if let Some(page) = &self.bindings {
            page.update(cx, |page, cx| page.filter_widget(widget, cx));
            self.settings_tab = SettingsSection::Hotkeys;
            self.settings_scroll.set_offset(point(px(0.), px(0.)));
            cx.notify();
        }
    }

    pub fn hotkey_drag(&mut self, cx: &mut Context<Self>) {
        self.set_mode(HudMode::Drag, cx);
    }

    pub fn hotkey_interact(
        &mut self,
        pressed: bool,
        source: Option<&Binding>,
        cx: &mut Context<Self>,
    ) {
        let label = source.map_or_else(String::new, |source| {
            self.interaction_binding_label(source, cx)
        });
        let before = self.interaction.mode();
        self.interaction.hotkey_interact(
            pressed,
            self.settings.interact_behavior,
            self.settings.interact_seconds,
            label,
            Instant::now(),
        );
        self.publish_mode(before, cx);
    }

    pub fn sync_interaction_hold(&mut self, source: &Binding, cx: &mut Context<Self>) {
        if !matches!(self.interaction.exit(), Some(InteractExit::Release(_))) {
            return;
        }
        let label = self.interaction_binding_label(source, cx);
        if self.interaction.update_hold_label(label) {
            (self.callbacks.mode)(HudMode::Interact, self.interaction.exit().cloned(), cx);
        }
    }

    fn interaction_binding_label(&self, source: &Binding, cx: &App) -> String {
        self.bindings.as_ref().map_or_else(String::new, |page| {
            let page = page.read(cx);
            let devices = page.model.borrow().devices();
            page.binding_label(source, &devices)
        })
    }

    fn cancel_interaction_hold(&self, cx: &App) {
        if let Some(page) = &self.bindings {
            page.read(cx).model.borrow_mut().cancel_interaction_hold();
        }
    }

    fn publish_mode(&mut self, before: HudMode, cx: &mut Context<Self>) {
        let mode = self.interaction.mode();
        if before == mode {
            return;
        }

        if before == HudMode::Interact {
            self.cancel_interaction_hold(cx);
        }

        (self.callbacks.mode)(mode, self.interaction.exit().cloned(), cx);
        cx.notify();
        if let Some(deadline) = self.interaction.deadline() {
            cx.spawn(async move |shell, cx| {
                cx.background_executor()
                    .timer(deadline.saturating_duration_since(Instant::now()))
                    .await;
                let _ = shell.update(cx, |shell, cx| {
                    let before = shell.interaction.mode();
                    shell.interaction.expire(Instant::now());
                    shell.publish_mode(before, cx);
                });
            })
            .detach();
        }
    }

    pub fn hotkey_unsupported(&mut self, id: &str, cx: &mut Context<Self>) {
        let mut args = mt_design::FluentArgs::new();
        let action = mt_model::app::hotkeys::find_action(id).map_or_else(
            || id.to_string(),
            |action| {
                self.catalog
                    .text(&format!("bindings.actions.{}", action.label_key))
            },
        );
        args.set("action", action);
        self.notify_error(self.catalog.format("bindings.actionUnavailable", &args), cx);
    }

    pub fn hotkey_no_pages(&mut self, cx: &mut Context<Self>) {
        self.notify_error(
            self.catalog
                .text("layoutEditor.screenPages.navigationUnavailable"),
            cx,
        );
    }

    pub fn hotkey_hide(&mut self, cx: &mut Context<Self>) {
        self.change(
            |settings| settings.hud.hide_all_widgets = !settings.hud.hide_all_widgets,
            cx,
        );
    }

    pub fn notify_error(&mut self, message: String, cx: &mut Context<Self>) {
        const MAX_NOTICES: usize = 8;
        if self.notices.back() == Some(&message) {
            return;
        }

        if self.notices.len() == MAX_NOTICES {
            self.notices.pop_front();
        }

        self.notices.push_back(message);
        cx.notify();
    }

    pub fn request_exit(&mut self, cx: &mut Context<Self>) {
        self.reset_mode(cx);

        if !self.exit_pending {
            self.exit_requested = true;
            cx.notify();
        }
    }

    pub fn reset_mode(&mut self, cx: &mut Context<Self>) {
        self.cancel_interaction_hold(cx);
        let before = self.interaction.mode();
        self.interaction.reset();
        self.publish_mode(before, cx);
    }

    fn set_mode(&mut self, mode: HudMode, cx: &mut Context<Self>) {
        let before = self.interaction.mode();
        if mode == HudMode::Drag {
            self.cancel_interaction_hold(cx);
        }
        self.interaction.toggle(
            mode,
            self.settings.interact_behavior,
            self.settings.interact_seconds,
            Instant::now(),
        );
        self.publish_mode(before, cx);
    }

    fn change(&mut self, change: impl FnOnce(&mut ShellSettings), cx: &mut Context<Self>) {
        let language = self.settings.language;
        let behavior = self.settings.interact_behavior;
        let hidden = self.settings.hud.hide_all_widgets;
        change(&mut self.settings);
        if behavior != self.settings.interact_behavior {
            if let Some(page) = &self.bindings {
                page.read(cx)
                    .model
                    .borrow_mut()
                    .set_interact_behavior(self.settings.interact_behavior);
            }
            if self.interaction.mode() == HudMode::Interact {
                self.reset_mode(cx);
            }
        }
        if hidden != self.settings.hud.hide_all_widgets {
            let before = self.interaction.mode();
            self.interaction
                .set_hidden(self.settings.hud.hide_all_widgets);
            self.cancel_interaction_hold(cx);
            self.publish_mode(before, cx);
        }
        if self.settings.language != language {
            self.catalog = catalog_for(&self.settings);
        }

        if !self.shows_cursor_trail() {
            self.cursor_trail.update(cx, |trail, _| trail.reset());
        }

        self.animation.update(cx, |animation, cx| {
            animation.update_settings(self.settings, cx)
        });
        (self.callbacks.save)(self.settings, cx);
        cx.notify();
    }

    fn prompt_exit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.exit_requested = false;
        self.exit_pending = true;
        let reply = window.prompt(
            PromptLevel::Info,
            &self.catalog.text("shell.exitTitle"),
            Some(&self.catalog.text("shell.exitDescription")),
            &[
                PromptButton::cancel(self.catalog.text("shell.cancel")),
                PromptButton::new(self.catalog.text("shell.hideToTray")),
                PromptButton::new(self.catalog.text("shell.trayExit")),
            ],
            cx,
        );
        cx.spawn_in(window, async move |shell, cx| {
            let answer = reply.await.ok();
            let _ = shell.update(cx, |shell, cx| {
                shell.exit_pending = false;
                match answer {
                    Some(1) => (shell.callbacks.hide_to_tray)(cx),
                    Some(2) => (shell.callbacks.exit)(cx),
                    _ => {}
                }
            });
        })
        .detach();
    }

    fn notice(&self, message: &str, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .items_center()
            .gap_3()
            .rounded_md()
            .px_3()
            .py_2()
            .mx_4()
            .mb_4()
            .border_1()
            .border_color(rgb(EDGE))
            .bg(rgb(ELEVATED))
            .child(div().flex_1().min_w_0().child(message.to_owned()))
            .child(
                mt_ui::button(
                    "dismiss-notification",
                    self.catalog.text("appHeader.window.close"),
                    false,
                )
                .on_click(cx.listener(|shell, _, _, cx| {
                    shell.notices.pop_front();
                    cx.notify();
                })),
            )
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.exit_requested {
            let shell = cx.entity();
            window.defer(cx, move |window, cx| {
                shell.update(cx, |shell, cx| {
                    if shell.exit_requested {
                        shell.prompt_exit(window, cx);
                    }
                });
            });
        }

        let fullscreen_editor = self.section == Section::Layouts && window.is_fullscreen();
        let show_cursor_trail = !fullscreen_editor && self.shows_cursor_trail();
        div()
            .id("shell")
            .relative()
            .when(show_cursor_trail, |root| {
                root.on_mouse_move(cx.listener(|shell, event: &MouseMoveEvent, window, cx| {
                    if window.is_window_active() && appearance::allows_motion() {
                        shell
                            .cursor_trail
                            .update(cx, |trail, cx| trail.move_pointer(event.position, cx));
                    }
                }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|shell, event: &MouseDownEvent, window, cx| {
                        if window.is_window_active() && appearance::allows_motion() {
                            shell
                                .cursor_trail
                                .update(cx, |trail, cx| trail.click(event.position, cx));
                        }
                    }),
                )
            })
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|shell, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    shell.cancel_binding_capture(cx);
                }
                if event.keystroke.key == "tab"
                    && !event.keystroke.modifiers.control
                    && !event.keystroke.modifiers.alt
                    && !event.keystroke.modifiers.platform
                {
                    if shell.open_select.take().is_some() {
                        cx.notify();
                    }
                    if event.keystroke.modifiers.shift {
                        window.focus_prev(cx);
                    } else {
                        window.focus_next(cx);
                    }
                    *shell.reveal_focus.borrow_mut() = window.focused(cx);
                    cx.stop_propagation();
                }
            }))
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(BACKGROUND))
            .text_color(rgb(WHITE))
            .text_sm()
            .font_family(if self.catalog.language() == Language::Zh {
                "Noto Sans SC"
            } else {
                "Exo 2"
            })
            .when(!window.is_maximized() && !fullscreen_editor, |root| {
                root.rounded(px(10.)).overflow_hidden()
            })
            .when(!fullscreen_editor, |root| {
                root.child(self.render_header(window, cx))
            })
            .child(
                self.page
                    .clone()
                    .cached(StyleRefinement::default().flex_1().min_h_0()),
            )
            .children(self.notices.front().map(|message| self.notice(message, cx)))
            .children(
                self.bindings
                    .as_ref()
                    .and_then(|page| page.update(cx, |page, cx| page.modal(window, cx))),
            )
            .when(show_cursor_trail, |root| {
                root.child(
                    self.cursor_trail
                        .clone()
                        .cached(StyleRefinement::default().absolute().inset_0()),
                )
            })
            .when(!window.is_maximized() && !fullscreen_editor, |root| {
                root.child(
                    div()
                        .absolute()
                        .inset_0()
                        .rounded(px(10.))
                        .border_1()
                        .border_color(rgba(SUNKEN_EDGE)),
                )
            })
    }
}

// Header and trail frame requests can reuse the page when its own state is clean.
struct ShellPage {
    shell: WeakEntity<Shell>,
    _subscription: Subscription,
}

impl Render for ShellPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.shell
            .update(cx, |shell, cx| {
                if let Some(view) = shell.views.get(&shell.section) {
                    view(&shell.catalog, window, cx)
                } else if shell.section == Section::Settings {
                    shell.render_settings(window, cx).into_any_element()
                } else {
                    div()
                        .p_5()
                        .text_xl()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(shell.catalog.text(shell.section.title()))
                        .into_any_element()
                }
            })
            .unwrap_or_else(|_| Empty.into_any_element())
    }
}

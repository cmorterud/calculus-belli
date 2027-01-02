//! Screen readers for the menus in the browser. On desktop, AccessKit hands egui's accessibility
//! tree to the system; in the browser egui has no such bridge, so the game mirrors the open
//! menu (the Esc menu, settings, replays, the match summary) into the page as real buttons,
//! checkboxes, sliders and text, kept out of sight. A screen reader reads those, and keyboard
//! focus moves into them while a menu is open and back to the game when it closes; what the
//! player does to them goes back to egui as AccessKit action requests, so egui stays the one
//! place the menus are drawn and handled (WCAG 4.1.2).
//!
//! [`controls`] turns egui's tree into the list of controls to mirror, and runs everywhere so
//! that it is tested; `WebMirror` writes them into the page.

use egui::accesskit::{NodeId, Role, Toggled, TreeUpdate};
use egui::Rect;

/// What a mirrored control is, and its state.
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// A button; `pressed` for a button that stays down, as a settings tab.
    Button { pressed: Option<bool> },
    Check { checked: bool },
    Slider { value: f64, min: f64, max: f64, step: Option<f64>, text: Option<String> },
    TextInput { value: String },
    /// Words on the menu.
    Text,
}

/// One control of the open menu, as the page shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Control {
    /// egui's AccessKit node, which action requests name.
    pub id: u64,
    pub name: String,
    pub kind: Kind,
    pub disabled: bool,
}

/// The controls of the open menu, in the order egui laid them out: those laid out after
/// `after` (the menu's backdrop, which hides what is drawn under it, so even rows scrolled out
/// of sight are read), or without it, those inside `area` (the menu's window). A
/// label just before an unnamed slider or text field names it rather than standing alone, and
/// the number box egui draws beside a slider becomes the slider's spoken value.
pub fn controls(update: &TreeUpdate, area: Rect, after: Option<egui::Id>) -> Vec<Control> {
    let nodes: std::collections::BTreeMap<NodeId, &egui::accesskit::Node> = update.nodes.iter().map(|(id, node)| (*id, node)).collect();
    let mut order = Vec::new();
    if let Some(tree) = &update.tree {
        let mut stack = vec![tree.root];
        while let Some(id) = stack.pop() {
            order.push(id);
            if let Some(node) = nodes.get(&id) {
                stack.extend(node.children().iter().rev().copied());
            }
        }
    } else {
        order.extend(update.nodes.iter().map(|(id, _)| *id));
    }
    let mut out: Vec<Control> = Vec::new();
    // A label not yet placed: it names the next slider or field, or else stands as text.
    let mut label: Option<Control> = None;
    let mut within = Some(area);
    if let Some(after) = after {
        if let Some(at) = order.iter().position(|id| id.0 == after.value()) {
            order.drain(..=at);
            within = None;
        }
    }
    for id in order {
        let Some(node) = nodes.get(&id) else { continue };
        let Some(bounds) = node.bounds() else { continue };
        let center = egui::pos2(((bounds.x0 + bounds.x1) / 2.0) as f32, ((bounds.y0 + bounds.y1) / 2.0) as f32);
        if within.is_some_and(|area| !area.contains(center)) {
            continue;
        }
        // A line of text carries its words as its value, and everything else as its label.
        let name = if node.role() == Role::Label { node.value().or(node.label()) } else { node.label() }.unwrap_or("").trim().to_string();
        let disabled = node.is_disabled();
        let kind = match node.role() {
            Role::Button | Role::Link => Kind::Button { pressed: node.toggled().map(|toggled| toggled == Toggled::True) },
            Role::CheckBox | Role::RadioButton => Kind::Check { checked: node.toggled() == Some(Toggled::True) },
            Role::Slider => Kind::Slider {
                value: node.numeric_value().unwrap_or(0.0),
                min: node.min_numeric_value().unwrap_or(0.0),
                max: node.max_numeric_value().unwrap_or(100.0),
                step: node.numeric_value_step(),
                text: None,
            },
            Role::SpinButton => {
                // The number box beside a slider: the slider's value, as the menu writes it.
                if let Some(Control { kind: Kind::Slider { text, .. }, .. }) = out.last_mut() {
                    if text.is_none() {
                        *text = node.value().map(str::to_string);
                        continue;
                    }
                }
                Kind::Slider {
                    value: node.numeric_value().unwrap_or(0.0),
                    min: node.min_numeric_value().unwrap_or(f64::MIN),
                    max: node.max_numeric_value().unwrap_or(f64::MAX),
                    step: node.numeric_value_step(),
                    text: node.value().map(str::to_string),
                }
            }
            Role::TextInput | Role::SearchInput | Role::MultilineTextInput => Kind::TextInput { value: node.value().unwrap_or("").to_string() },
            Role::Label => {
                if !name.is_empty() {
                    out.extend(label.take());
                    label = Some(Control { id: id.0, name, kind: Kind::Text, disabled: false });
                }
                continue;
            }
            _ => continue,
        };
        // egui gives an unnamed control its tooltip's words for a name, so what the control
        // says it is labelled by comes first.
        let labelled = label.as_ref().is_some_and(|words| node.labelled_by().iter().any(|by| by.0 == words.id));
        let names_it = labelled || (name.is_empty() && matches!(kind, Kind::Slider { .. } | Kind::TextInput { .. } | Kind::Check { .. }));
        let name = match label.take() {
            Some(words) if names_it => words.name,
            other => {
                out.extend(other);
                name
            }
        };
        out.push(Control { id: id.0, name, kind, disabled });
    }
    out.extend(label);
    out
}

#[cfg(target_arch = "wasm32")]
pub use web::WebMirror;

#[cfg(target_arch = "wasm32")]
mod web {
    use std::cell::RefCell;
    use std::collections::BTreeMap;
    use std::rc::Rc;

    use egui::accesskit::{Action, ActionData, ActionRequest, NodeId};
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::JsCast;
    use web_sys::{Document, HtmlElement, HtmlInputElement, KeyboardEvent, KeyboardEventInit};

    use super::{Control, Kind};

    /// Keys the mirrored controls keep for themselves; every other key goes on to the game, so
    /// that Esc steps back and the Keys page hears the letter it waits for.
    fn kept(key: &str, text_field: bool) -> bool {
        if text_field {
            return key == "Tab";
        }
        matches!(key, "Tab" | "Enter" | " " | "ArrowUp" | "ArrowDown" | "ArrowLeft" | "ArrowRight" | "Home" | "End" | "PageUp" | "PageDown")
    }

    /// The open menu, in the page.
    pub struct WebMirror {
        document: Document,
        canvas: HtmlElement,
        root: HtmlElement,
        heading: HtmlElement,
        list: HtmlElement,
        /// Where the match's announcements are read from (`crate::announcer`).
        live: HtmlElement,
        /// Flips each time, so that the same words said twice are read twice.
        flip: bool,
        elements: BTreeMap<u64, (HtmlElement, &'static str)>,
        shown: Vec<Control>,
        open: bool,
        requests: Rc<RefCell<Vec<ActionRequest>>>,
        _listeners: Vec<Closure<dyn FnMut(web_sys::Event)>>,
    }

    impl WebMirror {
        /// Sets the mirror up beside the game's canvas, empty and hidden.
        pub fn new(canvas: HtmlElement) -> Option<Self> {
            let document = web_sys::window()?.document()?;
            let root: HtmlElement = document.create_element("div").ok()?.dyn_into().ok()?;
            root.set_id("menu-access");
            root.set_hidden(true);
            let _ = root.set_attribute("role", "dialog");
            let _ = root.set_attribute("aria-labelledby", "menu-access-title");
            // Out of sight, but read and reached by keyboard: the menu itself is drawn in the canvas.
            let _ = root.set_attribute("style", "position:fixed;left:0;top:0;width:1px;height:1px;overflow:hidden;clip-path:inset(50%);white-space:nowrap;");
            let heading: HtmlElement = document.create_element("h2").ok()?.dyn_into().ok()?;
            heading.set_id("menu-access-title");
            let list: HtmlElement = document.create_element("div").ok()?.dyn_into().ok()?;
            root.append_child(&heading).ok()?;
            root.append_child(&list).ok()?;
            document.body()?.append_child(&root).ok()?;
            let live: HtmlElement = document.create_element("div").ok()?.dyn_into().ok()?;
            live.set_id("announcements");
            let _ = live.set_attribute("role", "status");
            let _ = live.set_attribute("aria-live", "polite");
            let _ = live.set_attribute("style", "position:fixed;left:0;top:0;width:1px;height:1px;overflow:hidden;clip-path:inset(50%);white-space:nowrap;");
            document.body()?.append_child(&live).ok()?;
            let requests: Rc<RefCell<Vec<ActionRequest>>> = Rc::default();
            let mut listeners = Vec::new();
            let node_of = |event: &web_sys::Event| -> Option<(u64, HtmlElement)> {
                let target: web_sys::Element = event.target()?.dyn_into().ok()?;
                let element: HtmlElement = target.closest("[data-node]").ok()??.dyn_into().ok()?;
                Some((element.dataset().get("node")?.parse().ok()?, element))
            };
            let request = |requests: &Rc<RefCell<Vec<ActionRequest>>>, id: u64, action: Action, data: Option<ActionData>| {
                requests.borrow_mut().push(ActionRequest { action, target_tree: egui::accesskit::TreeId::ROOT, target_node: NodeId(id), data });
            };
            {
                let requests = requests.clone();
                let on_click = Closure::<dyn FnMut(web_sys::Event)>::new(move |event: web_sys::Event| {
                    if let Some((id, element)) = node_of(&event) {
                        if element.tag_name() == "BUTTON" || element.get_attribute("type").as_deref() == Some("checkbox") {
                            // egui decides: the box shows its state on the next frame.
                            event.prevent_default();
                            request(&requests, id, Action::Click, None);
                        }
                    }
                });
                root.add_event_listener_with_callback("click", on_click.as_ref().unchecked_ref()).ok()?;
                listeners.push(on_click);
            }
            {
                let requests = requests.clone();
                let on_input = Closure::<dyn FnMut(web_sys::Event)>::new(move |event: web_sys::Event| {
                    if let Some((id, element)) = node_of(&event) {
                        if let Ok(input) = element.dyn_into::<HtmlInputElement>() {
                            if input.type_() == "range" {
                                request(&requests, id, Action::SetValue, Some(ActionData::NumericValue(input.value_as_number())));
                            }
                        }
                    }
                });
                root.add_event_listener_with_callback("input", on_input.as_ref().unchecked_ref()).ok()?;
                listeners.push(on_input);
            }
            {
                let requests = requests.clone();
                let on_focus = Closure::<dyn FnMut(web_sys::Event)>::new(move |event: web_sys::Event| {
                    if let Some((id, _)) = node_of(&event) {
                        request(&requests, id, Action::Focus, None);
                    }
                });
                root.add_event_listener_with_callback("focusin", on_focus.as_ref().unchecked_ref()).ok()?;
                listeners.push(on_focus);
            }
            for kind in ["keydown", "keyup"] {
                let canvas = canvas.clone();
                let on_key = Closure::<dyn FnMut(web_sys::Event)>::new(move |event: web_sys::Event| {
                    let Ok(key) = event.clone().dyn_into::<KeyboardEvent>() else { return };
                    let text_field = event.target().and_then(|target| target.dyn_into::<HtmlInputElement>().ok()).is_some_and(|input| input.type_() == "text" || input.type_() == "search");
                    if kept(&key.key(), text_field) {
                        return;
                    }
                    // Passed on to the game, which hears it as if the canvas had it.
                    event.prevent_default();
                    let init = KeyboardEventInit::new();
                    init.set_key(&key.key());
                    init.set_code(&key.code());
                    init.set_shift_key(key.shift_key());
                    init.set_ctrl_key(key.ctrl_key());
                    init.set_alt_key(key.alt_key());
                    init.set_meta_key(key.meta_key());
                    init.set_repeat(key.repeat());
                    init.set_bubbles(true);
                    if let Ok(copy) = KeyboardEvent::new_with_keyboard_event_init_dict(&event.type_(), &init) {
                        let _ = canvas.dispatch_event(&copy);
                    }
                });
                root.add_event_listener_with_callback(kind, on_key.as_ref().unchecked_ref()).ok()?;
                listeners.push(on_key);
            }
            Some(Self { document, canvas, root, heading, list, live, flip: false, elements: BTreeMap::new(), shown: Vec::new(), open: false, requests, _listeners: listeners })
        }

        /// Has a screen reader read `words` out.
        pub fn say(&mut self, words: &str) {
            self.flip = !self.flip;
            let words = if self.flip { format!("{words}\u{a0}") } else { words.to_string() };
            self.live.set_text_content(Some(&words));
        }

        /// What the player did to the mirrored controls since last asked, for egui.
        pub fn take_requests(&mut self) -> Vec<ActionRequest> {
            std::mem::take(&mut self.requests.borrow_mut())
        }

        /// Shows `title`'s controls, or hides the mirror when no menu is open. Focus moves into
        /// the menu as it opens (`modal` menus only keep it there) and back to the game as it
        /// closes.
        pub fn sync(&mut self, menu: Option<(&str, bool)>, controls: &[Control]) {
            let Some((title, modal)) = menu else {
                if self.open {
                    self.open = false;
                    self.root.set_hidden(true);
                    self.list.set_inner_html("");
                    self.elements.clear();
                    self.shown.clear();
                    let _ = self.canvas.focus();
                }
                return;
            };
            if self.heading.text_content().as_deref() != Some(title) {
                self.heading.set_text_content(Some(title));
            }
            let _ = self.root.set_attribute("aria-modal", if modal { "true" } else { "false" });
            if self.shown != controls {
                self.write(controls);
                self.shown = controls.to_vec();
            }
            let opening = !self.open;
            if opening {
                self.open = true;
                self.root.set_hidden(false);
            }
            // Focus goes to the menu as it opens, and stays in it when a page changes under it
            // (the control that had it is gone).
            let inside = self.document.active_element().is_some_and(|active| self.root.contains(Some(&active)));
            if opening || (modal && !inside) {
                let first = self.list.query_selector("button, input").ok().flatten().and_then(|element| element.dyn_into::<HtmlElement>().ok());
                let _ = first.unwrap_or_else(|| self.heading.clone()).focus();
            }
        }

        /// Brings the page's controls in line with `controls`, keeping each control's element
        /// (and so keyboard focus) while it stays the same kind.
        fn write(&mut self, controls: &[Control]) {
            let mut kept = BTreeMap::new();
            let mut order = Vec::new();
            for control in controls {
                let tag = match control.kind {
                    Kind::Button { .. } => "button",
                    Kind::Check { .. } => "checkbox",
                    Kind::Slider { .. } => "range",
                    Kind::TextInput { .. } => "text",
                    Kind::Text => "p",
                };
                let element = match self.elements.remove(&control.id) {
                    Some((element, was)) if was == tag => element,
                    _ => match self.make(tag) {
                        Some(element) => element,
                        None => continue,
                    },
                };
                let _ = element.dataset().set("node", &control.id.to_string());
                self.fill(&element, control);
                order.push(element.clone());
                kept.insert(control.id, (element, tag));
            }
            // Gone controls leave; the rest are put in order, moving only those out of place, so
            // that the control with focus keeps it.
            for (element, _) in self.elements.values() {
                element.remove();
            }
            self.elements = kept;
            for (index, element) in order.iter().enumerate() {
                let there = self.list.children().item(index as u32);
                if there.as_ref() != Some(element.as_ref()) {
                    let _ = self.list.insert_before(element, there.as_ref().map(|there| there.as_ref()));
                }
            }
        }

        fn make(&self, tag: &str) -> Option<HtmlElement> {
            let element: HtmlElement = match tag {
                "button" | "p" => self.document.create_element(tag).ok()?.dyn_into().ok()?,
                kind => {
                    let input: HtmlInputElement = self.document.create_element("input").ok()?.dyn_into().ok()?;
                    input.set_type(kind);
                    input.into()
                }
            };
            if tag == "button" {
                let _ = element.set_attribute("type", "button");
            }
            Some(element)
        }

        fn fill(&self, element: &HtmlElement, control: &Control) {
            let set = |name: &str, value: Option<&str>| match value {
                Some(value) => {
                    if element.get_attribute(name).as_deref() != Some(value) {
                        let _ = element.set_attribute(name, value);
                    }
                }
                None => {
                    let _ = element.remove_attribute(name);
                }
            };
            match &control.kind {
                Kind::Button { pressed } => {
                    if element.text_content().as_deref() != Some(control.name.as_str()) {
                        element.set_text_content(Some(&control.name));
                    }
                    set("aria-pressed", pressed.map(|pressed| if pressed { "true" } else { "false" }));
                }
                Kind::Text => {
                    if element.text_content().as_deref() != Some(control.name.as_str()) {
                        element.set_text_content(Some(&control.name));
                    }
                }
                kind => {
                    set("aria-label", Some(control.name.as_str()).filter(|name| !name.is_empty()));
                    let Some(input) = element.dyn_ref::<HtmlInputElement>() else { return };
                    match kind {
                        Kind::Check { checked } => input.set_checked(*checked),
                        Kind::Slider { value, min, max, step, text } => {
                            set("min", Some(&min.to_string()));
                            set("max", Some(&max.to_string()));
                            set("step", Some(&step.map_or_else(|| "any".to_string(), |step| step.to_string())));
                            if (input.value_as_number() - value).abs() > f64::EPSILON {
                                input.set_value_as_number(*value);
                            }
                            set("aria-valuetext", text.as_deref());
                        }
                        Kind::TextInput { value } if input.value() != *value => input.set_value(value),
                        _ => {}
                    }
                }
            }
            set("aria-disabled", control.disabled.then_some("true"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game_menu::{GameMenu, MenuOptions, Page, Tab};
    use crate::settings::Settings;

    fn menu_controls(page: Page) -> Vec<Control> {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut menu = GameMenu::default();
        let mut settings = Settings::default();
        let options = MenuOptions { can_save_replay: true, can_save_match: true, has_saves: true, leaving: false, can_restart: true, confirm_leave: true, bloom_supported: true, has_sound: true, in_browser: true, has_vault: true, ..MenuOptions::default() };
        menu.open(false);
        menu.page = page;
        let mut update = None;
        // The window settles into place over a couple of frames.
        for _ in 0..3 {
            let mut output = ctx.run_pass(egui::RawInput::default(), |ctx| {
                menu.show(ctx, &mut settings, &options);
            });
            update = output.platform_output.accesskit_update.take();
            output.drop_without_applying_deltas();
        }
        let area = ctx.memory(|memory| memory.area_rect(GameMenu::window_id())).expect("the menu has a window");
        controls(&update.expect("egui writes its tree"), area, menu.backdrop())
    }

    #[test]
    fn the_main_menu_is_its_buttons() {
        let names: Vec<String> = menu_controls(Page::Main).into_iter().filter(|control| matches!(control.kind, Kind::Button { .. })).map(|control| control.name).collect();
        assert_eq!(names, ["Resume", "Save match", "Saved matches", "Settings", "Save replay", "Replays", "Play again", "Leave to the front page"]);
    }

    #[test]
    fn each_saved_match_has_buttons_that_name_it() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut menu = GameMenu::default();
        menu.open(false);
        menu.page = Page::Saves;
        let entry = |id: &str, map: &str, ticks| crate::saves::Entry { id: id.into(), saved_at: 0, map: map.into(), kind: "Against the Easy AI".into(), ticks, automatic: false, game_version: crate::VERSION.into(), replay: None };
        menu.set_saves(vec![entry("a", "Highland", 7_540), entry("b", "The Narrows", 900)]);
        let mut update = None;
        for _ in 0..3 {
            let mut output = ctx.run_pass(egui::RawInput::default(), |ctx| {
                menu.show(ctx, &mut Settings::default(), &MenuOptions { has_saves: true, ..MenuOptions::default() });
            });
            update = output.platform_output.accesskit_update.take();
            output.drop_without_applying_deltas();
        }
        let area = ctx.memory(|memory| memory.area_rect(GameMenu::window_id())).expect("the menu has a window");
        let names: Vec<String> = controls(&update.expect("egui writes its tree"), area, menu.backdrop()).into_iter().filter(|control| matches!(control.kind, Kind::Button { .. })).map(|control| control.name).collect();
        assert_eq!(names, ["Load Highland, 12:34 in", "Delete Highland, 12:34 in", "Load The Narrows, 1:30 in", "Delete The Narrows, 1:30 in", "Back"]);
    }

    #[test]
    fn sliders_take_their_label_and_number() {
        let controls = menu_controls(Page::Settings(Tab::Sound));
        let volume = controls.iter().find(|control| control.name == "Volume").expect("a Volume control");
        let Kind::Slider { value, min, max, text, .. } = &volume.kind else { panic!("Volume is a slider: {volume:?}") };
        assert_eq!((*value, *min, *max), (f64::from(Settings::default().volume), 0.0, 100.0));
        assert_eq!(text.as_deref(), Some(format!("{}%", Settings::default().volume).as_str()));
        assert!(!controls.iter().any(|control| control.kind == Kind::Text && control.name == "Volume"), "the label is not read twice");
        assert!(controls.iter().any(|control| control.name == "Mute" && control.kind == Kind::Check { checked: false }));
        assert!(controls.iter().any(|control| control.name == "Sound" && control.kind == Kind::Button { pressed: Some(true) }), "the open tab reads as pressed");
        assert!(controls.iter().all(|control| !control.name.is_empty() || matches!(control.kind, Kind::Text)), "every control has a name: {controls:#?}");
    }

    #[test]
    fn what_lies_under_the_menu_is_left_out() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut menu = GameMenu::default();
        let mut settings = Settings::default();
        menu.open(false);
        let mut update = None;
        let screen = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 700.0))), ..Default::default() };
        for _ in 0..3 {
            let mut output = ctx.run_ui(screen.clone(), |root| {
                // The interface under the menu, where the menu's window will be.
                egui::CentralPanel::default().show(root, |ui| {
                    ui.vertical_centered(|ui| {
                        for _ in 0..40 {
                            ui.label("Nothing selected");
                        }
                    });
                });
                menu.show(root, &mut settings, &MenuOptions::default());
            });
            update = output.platform_output.accesskit_update.take();
            output.drop_without_applying_deltas();
        }
        let area = ctx.memory(|memory| memory.area_rect(GameMenu::window_id())).expect("the menu has a window");
        let update = update.expect("egui writes its tree");
        assert!(controls(&update, area, None).iter().any(|control| control.name == "Nothing selected"), "the label lies under the menu");
        assert!(!controls(&update, area, menu.backdrop()).iter().any(|control| control.name == "Nothing selected"));
    }

    #[test]
    fn every_key_can_be_reached_and_says_what_it_does() {
        let controls = menu_controls(Page::Settings(Tab::Controls));
        let keys: Vec<&Control> = controls.iter().filter(|control| matches!(control.kind, Kind::Button { pressed: None | Some(false) }) && control.name.contains(": ")).collect();
        assert_eq!(keys.len(), crate::input::hotkeys::rebindable().len(), "rows scrolled out of sight are read too");
        assert!(keys.iter().any(|control| control.name.starts_with("Move") && control.name.ends_with(": M")), "{keys:?}");
    }

    #[test]
    fn every_page_names_every_control() {
        for page in [Page::Settings(Tab::Graphics), Page::Settings(Tab::Camera), Page::Settings(Tab::Controls), Page::Settings(Tab::Sharing), Page::Replays, Page::Saves, Page::ConfirmLeave] {
            let controls = menu_controls(page);
            assert!(controls.iter().any(|control| matches!(control.kind, Kind::Button { .. })), "{page:?} has buttons");
            for control in &controls {
                assert!(!control.name.is_empty(), "{page:?}: a control with no name: {control:?}");
            }
        }
    }
}

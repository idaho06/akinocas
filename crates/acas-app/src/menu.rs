//! The menu bar and its keyboard layer: egui's built-in menus over the registry's
//! [`Registry::menus`](acas_commands::Registry::menus), opened and driven by our keys — the
//! key map's `menu.open` (`F10` by default) and `Alt` alone toggle the bar, `Alt+letter` opens
//! a menu, egui's `↑`/`↓`/`Enter` and our mnemonics run an item, `Esc` closes one level. The
//! menu keys are handled in the keyboard step, before the key machine, except `menu.open`,
//! which is a command of the key machine and so can be rebound in the key map;
//! the mode follows the popup both ways (a click on a title enters Menu mode through
//! `Action::OpenMenu`, a click outside leaves it). Items are greyed when their command is not
//! available yet or cannot run in the mode the menu returns to; a submenu parent is greyed
//! when all its values are, and a demo value while a demo plays.

use acas_commands::{Action, CommandId, DemoStatus, Menu, MenuValue, Mode};
use acas_engine::Engine;
use acas_keys::{ChordClass, KeyMap};
use eframe::egui;
use egui::containers::menu::{MenuButton, MenuState, SubMenu, SubMenuButton};
use egui::text::{LayoutJob, TextFormat};

use crate::app::AkinoApp;
use crate::input::{is_modifier_key, letter_of};

/// The menu bar's transient state: the ids recorded while drawing, the menu
/// to open on the next draw, the pending focus requests, Alt alone and the text swallow.
pub(crate) struct MenuBar {
    /// Each top-level menu's ids, recorded while drawing; empty until the first draw.
    ids: Vec<MenuIds>,
    /// Open this top-level menu during the next draw (from the keyboard).
    open_request: Option<usize>,
    /// Focus this menu's first item once it is drawn.
    focus_first: Option<usize>,
    /// A focus request applied at the start of the next frame.
    pub(crate) focus_request: Option<egui::Id>,
    /// `AltLeft` is down and nothing else was pressed since — Alt alone toggles the bar.
    alt_alone: bool,
    /// Drop the next `Text` event: the text of a letter key the layer handled.
    swallow: bool,
    /// The mode before this frame's keyboard step, recorded in [`Self::menu_keyboard`] — to
    /// tell a Menu mode the key machine's `menu.open` command entered during the step from
    /// one the menu layer itself requested or that was already Menu (a click outside or Esc
    /// then closes it, and must not be reopened).
    mode_at_keys: Mode,
}

/// The ids one top-level menu records while it is drawn.
struct MenuIds {
    /// The popup id of the menu's button ([`egui::Popup::default_response_id`] of its
    /// response); [`egui::Id::NULL`] until the first draw.
    popup: egui::Id,
    /// The first item's widget id — focused when the menu is opened from the keyboard,
    /// where the first choice is highlighted.
    first_item: Option<egui::Id>,
    /// The menu's submenu buttons, `(item index, button id)`.
    submenu_buttons: Vec<(usize, egui::Id)>,
}

impl Default for MenuIds {
    fn default() -> Self {
        Self {
            popup: egui::Id::NULL,
            first_item: None,
            submenu_buttons: Vec::new(),
        }
    }
}

impl MenuBar {
    /// A menu bar with nothing recorded yet; the ids come from the first draw.
    pub(crate) fn new() -> Self {
        Self {
            ids: Vec::new(),
            open_request: None,
            focus_first: None,
            focus_request: None,
            alt_alone: false,
            swallow: false,
            mode_at_keys: Mode::Home,
        }
    }
}

impl<E: Engine + 'static> AkinoApp<E> {
    /// The index of the open top-level menu, if any — by its
    /// popup id, recorded while drawing the bar.
    pub fn open_menu(&self, ctx: &egui::Context) -> Option<usize> {
        self.menu
            .ids
            .iter()
            .position(|ids| ids.popup != egui::Id::NULL && egui::Popup::is_id_open(ctx, ids.popup))
    }

    /// The menu layer of the keyboard step, before the key machine: `Alt`
    /// alone in Home/Select opens the first menu, `Alt+letter` opens the menu whose mnemonic
    /// the letter is (in Author too), and in Menu mode `F10`/`Alt` alone close the menus,
    /// `Esc` closes one level, `←`/`→` switch menus and a plain letter is a mnemonic. The
    /// key map's `menu.open` (`F10` by default) is not handled here — it passes to the key
    /// machine, so the key map can rebind it. The events the layer does not
    /// take are returned for the key machine.
    pub(crate) fn menu_keyboard(
        &mut self,
        ctx: &egui::Context,
        events: Vec<egui::Event>,
        menus: &[Menu],
    ) -> Vec<egui::Event> {
        // The mode before this frame's keyboard step; the key machine may change it while
        // running a command (the `menu.open` command enters Menu mode), and `menu_after_draw`
        // tells that apart from a Menu mode the layer itself opened.
        self.menu.mode_at_keys = self.state.mode;
        let mut rest = Vec::with_capacity(events.len());
        for event in events {
            // Alt alone: a press of AltLeft arms it (with no other modifier held); its
            // release while armed toggles the bar.
            if let egui::Event::Key {
                key: egui::Key::AltLeft,
                pressed,
                modifiers,
                repeat: false,
                ..
            } = &event
                && self.alt_alone_key(ctx, *pressed, modifiers)
            {
                continue;
            }
            // Any other press of a real key ends Alt alone and the text swallow; a text ends
            // Alt alone.
            match &event {
                egui::Event::Key {
                    key, pressed: true, ..
                } if !is_modifier_key(*key) => {
                    self.menu.alt_alone = false;
                    self.menu.swallow = false;
                }
                egui::Event::Text(_) => {
                    self.menu.alt_alone = false;
                }
                _ => {}
            }
            // Text: swallowed after a letter key the layer handled; while a menu is open every
            // text is dropped — letters are mnemonics there, never input for a widget.
            if let egui::Event::Text(_) = &event {
                if std::mem::replace(&mut self.menu.swallow, false) || self.state.mode == Mode::Menu
                {
                    continue;
                }
                rest.push(event);
                continue;
            }
            // A press of a real key: the mode decides whether the menu layer takes it.
            if let egui::Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = &event
                && !is_modifier_key(*key)
            {
                if !self.mode_key(ctx, *key, modifiers, menus) {
                    rest.push(event);
                }
                continue;
            }
            rest.push(event);
        }
        rest
    }

    /// Alt alone: a press of `AltLeft` arms it when no other modifier is held,
    /// and its release while armed toggles the bar — closing the menus in Menu mode, opening
    /// the first menu in Home/Select. Whether the layer took the event (the mode allows Alt
    /// alone).
    fn alt_alone_key(
        &mut self,
        ctx: &egui::Context,
        pressed: bool,
        modifiers: &egui::Modifiers,
    ) -> bool {
        if !matches!(
            self.state.mode,
            Mode::Home | Mode::Select | Mode::Author | Mode::Menu | Mode::Demo
        ) {
            return false;
        }
        if pressed {
            self.menu.alt_alone = !(modifiers.ctrl || modifiers.shift);
        } else if std::mem::replace(&mut self.menu.alt_alone, false) {
            match self.state.mode {
                Mode::Menu => self.close_menus(ctx),
                Mode::Home | Mode::Select | Mode::Demo => self.open_menu_at(ctx, 0),
                _ => {}
            }
        }
        true
    }

    /// One press of a real (non-modifier) key, in the mode current at that point: whether the
    /// menu layer took it. In Menu mode its own keys ([`Self::menu_key`]); in Home/Select/
    /// Author/Demo `Alt+letter` opens a menu. The bar's open key is not here: it is the key
    /// map's `menu.open` command (`F10` by default), which passes to the key machine so
    /// the key map can move it; everything else also passes to the key
    /// machine.
    fn mode_key(
        &mut self,
        ctx: &egui::Context,
        key: egui::Key,
        modifiers: &egui::Modifiers,
        menus: &[Menu],
    ) -> bool {
        match self.state.mode {
            Mode::Menu => self.menu_key(ctx, key, modifiers, menus),
            Mode::Home | Mode::Select | Mode::Author | Mode::Demo => {
                if is_alt(modifiers)
                    && let Some(c) = letter_of(key)
                    && let Some(i) = menus.iter().position(|m| m.mnemonic == c)
                {
                    self.open_menu_at(ctx, i);
                    // The letter's text must not reach a widget.
                    self.menu.swallow = true;
                } else {
                    return false;
                }
                true
            }
            _ => false,
        }
    }

    /// One key press in Menu mode. Returns whether the layer took
    /// it; `↑`/`↓`/`Enter` and the keys of an open submenu pass on to egui untouched.
    fn menu_key(
        &mut self,
        ctx: &egui::Context,
        key: egui::Key,
        modifiers: &egui::Modifiers,
        menus: &[Menu],
    ) -> bool {
        let open = self.menu.open_request.or_else(|| self.open_menu(ctx));
        match key {
            egui::Key::F10 => {
                self.close_menus(ctx);
                true
            }
            egui::Key::Escape => {
                if let Some(i) = open
                    && self.open_submenu_item(ctx, i).is_some()
                {
                    // Esc goes back one level: egui would close the whole menu, so
                    // close only the submenu and put the focus back on its button.
                    let popup = self.menu.ids[i].popup;
                    let button =
                        MenuState::from_id(ctx, popup, |s| std::mem::take(&mut s.open_item));
                    if let Some(button) = button {
                        self.menu.focus_request = Some(button);
                        ctx.request_repaint();
                    }
                } else {
                    self.close_menus(ctx);
                }
                true
            }
            egui::Key::ArrowLeft | egui::Key::ArrowRight if is_plain(modifiers) => {
                let Some(i) = open else { return false };
                if self.open_submenu_item(ctx, i).is_some() {
                    return false;
                }
                // Right on the focused submenu button must still open the submenu (built in).
                if key == egui::Key::ArrowRight && self.on_submenu_button(ctx, i) {
                    return false;
                }
                let n = menus.len();
                let next = if key == egui::Key::ArrowRight {
                    (i + 1) % n
                } else {
                    (i + n - 1) % n
                };
                // The arrow is ours here: cancel the focus move egui derived from it.
                ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
                self.switch_menu(ctx, next);
                true
            }
            _ if is_alt(modifiers) => {
                // Alt+letter switches to that menu.
                if let Some(c) = letter_of(key)
                    && let Some(i) = menus.iter().position(|m| m.mnemonic == c)
                {
                    self.switch_menu(ctx, i);
                }
                true
            }
            _ if is_plain(modifiers) => match letter_of(key) {
                Some(c) => {
                    self.menu_mnemonic(ctx, c, menus, open);
                    // The letter's text must not reach a widget.
                    self.menu.swallow = true;
                    true
                }
                // ↑/↓/Enter and the other keys pass to egui untouched.
                None => false,
            },
            _ => false,
        }
    }

    /// Switches to the top-level menu `i` from the keyboard: closes every popup, opens `i` on
    /// the next draw and asks for the repaint that draws it.
    fn switch_menu(&mut self, ctx: &egui::Context, i: usize) {
        egui::Popup::close_all(ctx);
        self.menu.open_request = Some(i);
        ctx.request_repaint();
    }

    /// Whether a submenu value can be picked: a Session setting always; a command when it can
    /// run in the mode the menu returns to; a demo or a library
    /// topic only while no demo is active — the playback refuses a second start, and a demo's
    /// steps count on the entries it appends.
    fn value_enabled(&self, value: &MenuValue) -> bool {
        match value {
            MenuValue::Setting(_) => true,
            MenuValue::Command(id) => self.registry.is_enabled(id, self.state.return_mode),
            MenuValue::Demo(_) | MenuValue::Library(_) => {
                matches!(self.state.demo, DemoStatus::Inactive)
            }
        }
    }

    /// A plain letter in Menu mode: the mnemonic of the open menu — or of the open submenu's
    /// values, by their mnemonic letters. An item enabled in the mode the menu returns to
    /// ([`Registry::is_enabled`]: the item runs after `menu.close`, in the return mode)
    /// runs it (and closes the menus); a greyed one or an unknown letter does nothing.
    fn menu_mnemonic(&mut self, ctx: &egui::Context, c: char, menus: &[Menu], open: Option<usize>) {
        let Some(i) = open else { return };
        let menu = &menus[i];
        // An open submenu takes the letters: its values, by their mnemonic letters.
        if let Some(item) = self.open_submenu_item(ctx, i) {
            let mut used = Vec::new();
            let value = menu.items[item]
                .values
                .iter()
                .find(|(label, _)| value_letter(label, &mut used) == c)
                .map(|(_, value)| *value);
            if let Some(value) = value
                && self.value_enabled(&value)
            {
                self.run_picked(ctx, value.action());
            }
            return;
        }
        let Some((index, item)) = menu
            .items
            .iter()
            .enumerate()
            .find(|(_, item)| item.mnemonic == c)
        else {
            return;
        };
        if !item.values.is_empty() {
            // A submenu item's letter focuses its button; → or Enter opens the submenu. A
            // greyed parent — every value greyed — does nothing.
            if item
                .values
                .iter()
                .any(|(_, value)| self.value_enabled(value))
                && let Some((_, button)) = self
                    .menu
                    .ids
                    .get(i)
                    .and_then(|ids| ids.submenu_buttons.iter().find(|(ii, _)| *ii == index))
            {
                self.menu.focus_request = Some(*button);
                ctx.request_repaint();
            }
        } else if self
            .registry
            .is_enabled(item.command.as_str(), self.state.return_mode)
        {
            let command = item.command.clone();
            self.run_picked(ctx, Action::Run(command));
        }
        // A greyed item does nothing; the menu stays open.
    }

    /// Opens the top-level menu `index` from the keyboard: `Action::OpenMenu` (Menu mode
    /// remembers the current mode as the one to return to) and the popup on the next draw.
    fn open_menu_at(&mut self, ctx: &egui::Context, index: usize) {
        self.dispatch_menu_open(ctx);
        self.menu.open_request = Some(index);
    }

    /// Closes the menus from the keyboard: every popup, then `menu.close` — back to the mode
    /// the bar was opened from.
    fn close_menus(&mut self, ctx: &egui::Context) {
        egui::Popup::close_all(ctx);
        self.dispatch_menu_close(ctx);
    }

    /// Opens the menu bar — a click on a title or a keyboard open: `Action::OpenMenu`, which
    /// enters Menu mode remembering the current mode as the one to return to.
    /// Unlike the `menu.open` command, whose key comes from the key map (`F10` by default),
    /// it is not gated by mode, so the bar opens from Plot too.
    fn dispatch_menu_open(&mut self, ctx: &egui::Context) {
        self.dispatch(ctx, Action::OpenMenu);
    }

    /// Runs `menu.close`: leaves Menu mode, back to the mode the bar was opened from.
    fn dispatch_menu_close(&mut self, ctx: &egui::Context) {
        self.dispatch(ctx, Action::Run(CommandId::new("menu.close")));
    }

    /// Runs an item picked from a menu (mnemonic, mouse click or egui's Enter): close every
    /// popup, dispatch `menu.close` first, then the action — so a math command opens its form
    /// with the right return mode.
    fn run_picked(&mut self, ctx: &egui::Context, action: Action) {
        self.close_menus(ctx);
        self.dispatch(ctx, action);
    }

    /// The item whose submenu is open in the menu `i`, if any (egui's menu state).
    fn open_submenu_item(&self, ctx: &egui::Context, i: usize) -> Option<usize> {
        let ids = self.menu.ids.get(i)?;
        let open = MenuState::from_id(ctx, ids.popup, |s| s.open_item)?;
        ids.submenu_buttons
            .iter()
            .find(|(_, button)| SubMenu::id_from_widget_id(*button) == open)
            .map(|(item, _)| *item)
    }

    /// Whether the focus is on one of the open menu `i`'s submenu buttons.
    fn on_submenu_button(&self, ctx: &egui::Context, i: usize) -> bool {
        let focused = ctx.memory(|m| m.focused());
        self.menu.ids.get(i).is_some_and(|ids| {
            ids.submenu_buttons
                .iter()
                .any(|(_, button)| Some(*button) == focused)
        })
    }

    /// Draws the menu bar into the top panel's `ui`: one
    /// [`MenuButton`] per menu of [`Registry::menus`](acas_commands::Registry::menus), the
    /// titles and item labels with their mnemonic letter underlined, every plain item with
    /// its command's active key as its shortcut text (the menu commands' keys are those of
    /// Home), the items greyed when their command is not available yet or cannot run in the
    /// mode the menu returns to, the submenus with their values. Records each menu's
    /// [`MenuIds`], opens the requested menu and dispatches the picked item after the bar.
    pub(crate) fn menu_bar(&mut self, ui: &mut egui::Ui, menus: &[Menu]) {
        self.menu.ids.resize_with(menus.len(), MenuIds::default);
        let request = self.menu.open_request.take();
        let mut picked: Option<Action> = None;
        egui::MenuBar::new().ui(ui, |ui| {
            for (mi, menu) in menus.iter().enumerate() {
                let job = mnemonic_job(&menu.title, menu.mnemonic, ui);
                let mut first = None;
                let mut buttons = Vec::new();
                let (resp, _) = MenuButton::new(job).ui(ui, |ui| {
                    for (ii, item) in menu.items.iter().enumerate() {
                        if item.values.is_empty() {
                            let mut button =
                                egui::Button::new(mnemonic_job(&item.label, item.mnemonic, ui));
                            // The item's active key next to its label;
                            // the menu commands' keys are those of Home.
                            if let Some(text) = shortcut_text(&self.keymap, item.command.as_str()) {
                                button = button.shortcut_text(text);
                            }
                            let response = ui.add_enabled(
                                self.registry
                                    .is_enabled(item.command.as_str(), self.state.return_mode),
                                button,
                            );
                            first.get_or_insert(response.id);
                            if response.clicked() {
                                picked = Some(Action::Run(item.command.clone()));
                            }
                        } else {
                            // A submenu parent is enabled when any of its values is.
                            let enabled = item
                                .values
                                .iter()
                                .any(|(_, value)| self.value_enabled(value));
                            let inner = ui.add_enabled_ui(enabled, |ui| {
                                SubMenuButton::new(mnemonic_job(&item.label, item.mnemonic, ui)).ui(
                                    ui,
                                    |ui| {
                                        let mut used = Vec::new();
                                        for (label, value) in &item.values {
                                            let letter = value_letter(label, &mut used);
                                            let mut button =
                                                egui::Button::new(mnemonic_job(label, letter, ui));
                                            if let MenuValue::Command(id) = value
                                                && let Some(text) = shortcut_text(&self.keymap, id)
                                            {
                                                button = button.shortcut_text(text);
                                            }
                                            if ui
                                                .add_enabled(self.value_enabled(value), button)
                                                .clicked()
                                            {
                                                picked = Some(value.action());
                                            }
                                        }
                                    },
                                )
                            });
                            let (response, _) = inner.inner;
                            first.get_or_insert(response.id);
                            buttons.push((ii, response.id));
                        }
                    }
                });
                self.menu.ids[mi].popup = egui::Popup::default_response_id(&resp);
                if first.is_some() {
                    self.menu.ids[mi].first_item = first;
                }
                self.menu.ids[mi].submenu_buttons = buttons;
            }
        });
        if let Some(i) = request {
            // Open the menu now and focus its first item once it is drawn, highlighting the
            // first choice (its id is known only after the popup drew).
            egui::Popup::open_id(ui.ctx(), self.menu.ids[i].popup);
            self.menu.focus_first = Some(i);
            ui.ctx().request_repaint();
        } else if let Some(i) = self.menu.focus_first
            && self.open_menu(ui.ctx()) == Some(i)
            && let Some(first) = self.menu.ids[i].first_item
        {
            self.menu.focus_request = Some(first);
            self.menu.focus_first = None;
            ui.ctx().request_repaint();
        }
        if let Some(action) = picked {
            self.run_picked(ui.ctx(), action);
        }
    }

    /// The mode/popup sync after drawing: a popup open while the
    /// mode is not Menu (a click on a title) enters Menu mode through `Action::OpenMenu`,
    /// which is not gated by mode; Menu mode with no popup open and no open request pending
    /// (closed by a click outside or by egui) leaves it. A Menu mode the keyboard step just
    /// entered from Home/Select without the menu layer having requested a menu — the key
    /// machine ran the key map's `menu.open` command — opens the first menu on
    /// the next draw instead; a Menu mode that was already Menu before the keyboard step (a
    /// click outside, Esc) is not reopened.
    pub(crate) fn menu_after_draw(&mut self, ctx: &egui::Context) {
        let open = self.open_menu(ctx);
        if self.state.mode == Mode::Menu
            && matches!(
                self.menu.mode_at_keys,
                Mode::Home | Mode::Select | Mode::Demo
            )
            && open.is_none()
            && self.menu.open_request.is_none()
        {
            self.menu.open_request = Some(0);
        }
        match (self.state.mode, open) {
            (mode, Some(_)) if mode != Mode::Menu => self.dispatch_menu_open(ctx),
            (Mode::Menu, None) if self.menu.open_request.is_none() => self.dispatch_menu_close(ctx),
            _ => {}
        }
    }
}

/// A label whose mnemonic letter is underlined, as a [`LayoutJob`].
pub(crate) fn mnemonic_job(label: &str, key: char, ui: &egui::Ui) -> LayoutJob {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let color = ui.visuals().text_color();
    let plain = TextFormat::simple(font.clone(), color);
    let under = TextFormat {
        underline: egui::Stroke::new(1.0, color),
        ..TextFormat::simple(font, color)
    };
    let mut job = LayoutJob::default();
    let at = label
        .char_indices()
        .find(|(_, c)| c.to_ascii_lowercase() == key);
    match at {
        Some((i, c)) => {
            job.append(&label[..i], 0.0, plain.clone());
            job.append(&label[i..i + c.len_utf8()], 0.0, under);
            job.append(&label[i + c.len_utf8()..], 0.0, plain);
        }
        None => job.append(label, 0.0, plain),
    }
    job
}

/// The mnemonic letter of a submenu value's `label`: its first letter no earlier value of the
/// same submenu took (`used`), so two labels with the same first letter — Algebra and
/// Arithmetic — both stay reachable by keyboard; the label's first letter when all its
/// letters are taken, `_` for a label without letters.
fn value_letter(label: &str, used: &mut Vec<char>) -> char {
    let lower: Vec<char> = label.to_lowercase().chars().collect();
    let letter = lower
        .iter()
        .find(|c| c.is_ascii_alphabetic() && !used.contains(c))
        .or_else(|| lower.iter().find(|c| c.is_ascii_alphabetic()))
        .copied()
        .unwrap_or('_');
    used.push(letter);
    letter
}

/// The text of the command's active key sequence in Home mode, shown next to the command's
/// label in the menu bar and the palette (the menu commands' keys are those of Home) —
/// `None` when the command has no key.
pub(crate) fn shortcut_text(keymap: &KeyMap, id: &str) -> Option<String> {
    keymap.keys(Mode::Home, id).map(|seq| seq.to_string())
}

/// Whether the modifiers are plain: no modifier, or Shift only (hotkeys are
/// case-insensitive) — [`ChordClass::Plain`] of the key adapter's [`Mods`](acas_keys::Mods).
pub(crate) fn is_plain(m: &egui::Modifiers) -> bool {
    ChordClass::of(crate::input::mods(m)) == ChordClass::Plain
}

/// Whether the modifiers are Alt only, with or without Shift (AltGr is Ctrl+Alt and never a
/// menu chord) — [`ChordClass::Alt`].
fn is_alt(m: &egui::Modifiers) -> bool {
    ChordClass::of(crate::input::mods(m)) == ChordClass::Alt
}

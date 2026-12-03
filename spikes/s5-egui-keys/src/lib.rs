//! Spike S5: egui keyboard capabilities (throwaway).
//!
//! A tiny Derive-like screen to probe, on egui 0.38:
//! - K1/K2 menus by keyboard (F10, Alt alone, Alt+letter, arrows, mnemonics, Esc one level),
//! - K3/K4 global keys in Home mode vs the author line (`TextEdit`),
//! - K5 event order and layout (raw event log),
//! - K6 which-key popup after a prefix,
//! - K7 a keyboard-first form,
//! - K8 AltGr reported as Ctrl+Alt (Windows).
//!
//! The keyboard layer runs at the start of every frame, before any widget, and takes the events it
//! handles out of `InputState::events`, so widgets never see them.

use eframe::egui::{
    self, Color32, Event, FocusDirection, Id, Key, Modifiers, Popup, RichText,
    containers::menu::{MenuButton, MenuState, SubMenuButton},
    text::{CCursor, CCursorRange, LayoutJob, TextFormat},
    text_edit::TextEditState,
};

pub const AUTHOR_ID: &str = "author";
pub const FORM_EXPR_ID: &str = "form.expr";
pub const FORM_VAR_ID: &str = "form.var";

/// Delay before the which-key popup appears (interaction.md §6).
pub const WHICH_KEY_DELAY: f64 = 0.3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Home,
    Author,
    /// After `C`: waiting for the calculus key.
    Prefix,
    Form,
    Menu,
}

pub struct Item {
    pub label: &'static str,
    /// Mnemonic, lower case; must occur in `label` (case-insensitive).
    pub key: char,
    pub cmd: &'static str,
}

pub struct Menu {
    pub title: &'static str,
    pub key: char,
    pub items: &'static [Item],
    /// One optional submenu, shown after the items (to probe Left/Right/Esc inside submenus).
    pub sub: Option<(&'static str, char, &'static [Item])>,
}

const fn it(label: &'static str, key: char, cmd: &'static str) -> Item {
    Item { label, key, cmd }
}

pub const MENUS: &[Menu] = &[
    Menu {
        title: "File",
        key: 'f',
        items: &[
            it("New", 'n', "session.new"),
            it("Open…", 'o', "session.open"),
            it("Save", 's', "session.save"),
            it("Quit", 'q', "app.quit"),
        ],
        sub: None,
    },
    Menu {
        title: "Algebra",
        key: 'a',
        items: &[
            it("Simplify", 's', "algebra.simplify"),
            it("Expand", 'e', "algebra.expand"),
            it("Factor…", 'f', "algebra.factor"),
            it("soLve…", 'l', "algebra.solve"),
        ],
        sub: None,
    },
    Menu {
        title: "Calculus",
        key: 'c',
        items: &[
            it("Differentiate…", 'd', "calculus.diff"),
            it("Integrate…", 'i', "calculus.integrate"),
            it("Limit…", 'l', "calculus.limit"),
            it("Taylor…", 't', "calculus.taylor"),
        ],
        sub: None,
    },
    Menu {
        title: "Session",
        key: 's',
        items: &[it("Declare variable…", 'd', "session.declare")],
        sub: Some((
            "Input mode",
            'i',
            &[
                it("Character", 'c', "session.input_char"),
                it("Word", 'w', "session.input_word"),
            ],
        )),
    },
    Menu {
        title: "Help",
        key: 'h',
        items: &[
            it("Key reference", 'k', "help.keys"),
            it("About", 'a', "help.about"),
        ],
        sub: None,
    },
];

/// Factor amounts, Derive style: the capital letter is the key.
pub const AMOUNTS: &[(&str, char)] = &[
    ("Trivial", 't'),
    ("Squarefree", 's'),
    ("Rational", 'r'),
    ("raDical", 'd'),
    ("Complex", 'c'),
];

/// Calculus prefix continuations (`C` then …).
pub const CALCULUS_KEYS: &[(Key, &str, &str)] = &[
    (Key::D, "D", "calculus.diff"),
    (Key::I, "I", "calculus.integrate"),
    (Key::L, "L", "calculus.limit"),
    (Key::T, "T", "calculus.taylor"),
];

pub struct FormState {
    /// 0 = expression, 1 = amount (selection field), 2 = variable.
    pub field: usize,
    pub expr: String,
    pub amount: usize,
    pub var: String,
}

pub struct Probe {
    pub mode: Mode,
    pub entries: Vec<String>,
    pub highlight: usize,
    pub author: String,
    /// Every dispatched command id, in order (what the tests assert on).
    pub commands: Vec<String>,
    pub log: Vec<String>,
    pub form: Option<FormState>,
    /// The which-key popup was drawn in the last frame.
    pub which_key_visible: bool,
    pub status: String,

    frame: u64,
    prefix_since: f64,
    /// AltLeft is down and nothing else was pressed since (Alt alone toggles the menu bar).
    alt_alone: bool,
    /// AltRight (AltGr) is held.
    altgr_down: bool,
    /// Popup id and button id of each top-level menu, recorded while drawing.
    menu_popup_ids: Vec<Id>,
    menu_button_ids: Vec<Id>,
    /// First item of each top-level menu (to focus it when opened from the keyboard).
    menu_first_item: Vec<Option<Id>>,
    submenu_open: bool,
    submenu_button: Option<Id>,
    /// Open this top-level menu during the next draw.
    open_menu_request: Option<usize>,
    focus_request: Option<Id>,
    last_focus: Option<Id>,
    save_note: String,
    /// A handled key's `Text` event is still to come: drop it.
    pending_swallow: bool,
    /// A menu opened from the keyboard: focus its first item once drawn.
    menu_focus_first: Option<usize>,
}

impl Default for Probe {
    fn default() -> Self {
        Self {
            mode: Mode::Home,
            entries: vec![
                "f(x) := x^2*sin(x)".into(),
                "dif(f(x), x)".into(),
                "2*x*sin(x) + x^2*cos(x)".into(),
            ],
            highlight: 2,
            author: String::new(),
            commands: Vec::new(),
            log: Vec::new(),
            form: None,
            which_key_visible: false,
            status: String::new(),
            frame: 0,
            prefix_since: 0.0,
            alt_alone: false,
            altgr_down: false,
            menu_popup_ids: vec![Id::NULL; MENUS.len()],
            menu_button_ids: vec![Id::NULL; MENUS.len()],
            menu_first_item: vec![None; MENUS.len()],
            submenu_open: false,
            submenu_button: None,
            open_menu_request: None,
            focus_request: None,
            last_focus: None,
            save_note: String::new(),
            pending_swallow: false,
            menu_focus_first: None,
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Small helpers

fn is_modifier_key(key: Key) -> bool {
    matches!(
        key,
        Key::ShiftLeft
            | Key::ShiftRight
            | Key::ControlLeft
            | Key::ControlRight
            | Key::AltLeft
            | Key::AltRight
            | Key::SuperLeft
            | Key::SuperRight
    )
}

/// Exact modifier class of a chord. Unlike `InputState::consume_key` (which ignores extra Shift
/// and Alt), Alt+S must not count as S.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Chord {
    /// No modifier, or Shift only (Derive hotkeys are case-insensitive).
    Plain,
    Ctrl,
    Alt,
    /// Ctrl+Alt: AltGr on Windows; never a shortcut.
    CtrlAlt,
}

fn chord(m: Modifiers) -> Chord {
    let ctrl = m.ctrl || m.command || m.mac_cmd;
    match (ctrl, m.alt) {
        (false, false) => Chord::Plain,
        (true, false) => Chord::Ctrl,
        (false, true) => Chord::Alt,
        (true, true) => Chord::CtrlAlt,
    }
}

fn letter_of(key: Key) -> Option<char> {
    let name = key.name();
    let mut chars = name.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if c.is_ascii_alphabetic() => Some(c.to_ascii_lowercase()),
        _ => None,
    }
}

fn mods_str(m: Modifiers) -> String {
    let mut s = String::new();
    for (on, tag) in [
        (m.ctrl, "Ctrl+"),
        (m.alt, "Alt+"),
        (m.shift, "Shift+"),
        (m.mac_cmd, "Mac+"),
        (m.command && !m.ctrl, "Cmd+"),
    ] {
        if on {
            s.push_str(tag);
        }
    }
    s
}

fn describe(ev: &Event) -> Option<String> {
    Some(match ev {
        Event::Key {
            key,
            physical_key,
            pressed,
            repeat,
            modifiers,
        } => format!(
            "KEY  {}{:?} phys={:?} {}{}",
            mods_str(*modifiers),
            key,
            physical_key,
            if *pressed { "down" } else { "up" },
            if *repeat { " (repeat)" } else { "" },
        ),
        Event::Text(t) => format!("TEXT {t:?}"),
        Event::Ime(ime) => format!("IME  {ime:?}"),
        Event::Copy => "COPY".into(),
        Event::Cut => "CUT".into(),
        Event::Paste(t) => format!("PASTE {t:?}"),
        Event::WindowFocused(f) => format!("WINDOW focused={f}"),
        _ => return None,
    })
}

/// A label whose mnemonic letter is underlined.
fn mnemonic_job(label: &str, key: char, ui: &egui::Ui) -> LayoutJob {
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

/// Insert `text` at the cursor of the `TextEdit` with id `id` (or at the end).
fn insert_at_cursor(ctx: &egui::Context, id: Id, buf: &mut String, text: &str) {
    let mut state = TextEditState::load(ctx, id).unwrap_or_default();
    let at = state
        .cursor
        .char_range()
        .map_or(buf.chars().count(), |r| r.primary.index.0);
    let byte = buf.char_indices().nth(at).map_or(buf.len(), |(b, _)| b);
    buf.insert_str(byte, text);
    let end = CCursor::new(at + text.chars().count());
    state.cursor.set_char_range(Some(CCursorRange::one(end)));
    state.store(ctx, id);
}

fn take_events(ctx: &egui::Context) -> Vec<Event> {
    ctx.input_mut(|i| std::mem::take(&mut i.events))
}

fn put_events(ctx: &egui::Context, kept: Vec<Event>) {
    ctx.input_mut(|i| i.events = kept);
}

/// Cancel the focus move egui derived from Tab/arrows in this frame's begin pass.
fn cancel_focus_move(ctx: &egui::Context) {
    ctx.memory_mut(|m| m.move_focus(FocusDirection::None));
}

// ---------------------------------------------------------------------------------------------
// The probe

impl Probe {
    fn note(&mut self, line: impl Into<String>) {
        let line = format!("f{:<5} {}", self.frame, line.into());
        self.log.push(line);
        if self.log.len() > 2000 {
            self.log.drain(..500);
        }
    }

    pub fn dispatch(&mut self, ctx: &egui::Context, cmd: &str) {
        // A command chosen from a menu closes the menu, even if it opens a form or the author
        // line (that changes the mode below).
        if self.mode == Mode::Menu {
            Popup::close_all(ctx);
        }
        self.commands.push(cmd.to_owned());
        self.status = format!("ran {cmd}");
        self.note(format!("  -> cmd {cmd}"));
        match cmd {
            "author.start" => {
                self.mode = Mode::Author;
                self.focus_request = Some(Id::unique(AUTHOR_ID));
            }
            "algebra.factor" => {
                self.mode = Mode::Form;
                self.form = Some(FormState {
                    field: 0,
                    expr: format!("#{}", self.highlight + 1),
                    amount: 2,
                    var: "x".into(),
                });
                self.focus_request = Some(Id::unique(FORM_EXPR_ID));
            }
            "nav.prev" => self.highlight = self.highlight.saturating_sub(1),
            "nav.next" => self.highlight = (self.highlight + 1).min(self.entries.len() - 1),
            "nav.first" => self.highlight = 0,
            "nav.last" => self.highlight = self.entries.len() - 1,
            "entry.delete" if self.entries.len() > 1 => {
                self.entries.remove(self.highlight);
                self.highlight = self.highlight.min(self.entries.len() - 1);
            }
            _ => {}
        }
        if self.mode == Mode::Menu {
            self.mode = Mode::Home;
        }
    }

    fn close_menus(&mut self, ctx: &egui::Context) {
        Popup::close_all(ctx);
        if self.mode == Mode::Menu {
            self.mode = Mode::Home;
        }
    }

    fn open_menu(&mut self, ctx: &egui::Context, index: usize) {
        Popup::close_all(ctx);
        self.mode = Mode::Menu;
        self.open_menu_request = Some(index);
        self.note(format!("  -> menu {}", MENUS[index].title));
    }

    /// Index of the open top-level menu, if any.
    pub fn open_menu_index(&self, ctx: &egui::Context) -> Option<usize> {
        self.menu_popup_ids
            .iter()
            .position(|id| *id != Id::NULL && Popup::is_id_open(ctx, *id))
    }

    fn highlighted(&self) -> String {
        self.entries[self.highlight].clone()
    }

    // --- per-frame keyboard layer ------------------------------------------------------------

    fn log_events(&mut self, ctx: &egui::Context) {
        let lines: Vec<String> = ctx.input(|i| i.events.iter().filter_map(describe).collect());
        for l in lines {
            self.note(l);
        }
    }

    /// Track Alt alone (press and release of AltLeft with nothing in between) and AltGr.
    /// Returns true if Alt alone was released this frame.
    fn track_alt(&mut self, events: &[Event]) -> bool {
        let mut released_alone = false;
        for ev in events {
            match ev {
                Event::Key {
                    key: Key::AltLeft,
                    pressed,
                    repeat: false,
                    modifiers,
                    ..
                } => {
                    if *pressed {
                        self.alt_alone = !(modifiers.ctrl || modifiers.shift);
                    } else if self.alt_alone {
                        released_alone = true;
                        self.alt_alone = false;
                    }
                }
                Event::Key {
                    key: Key::AltRight,
                    pressed,
                    ..
                } => self.altgr_down = *pressed,
                Event::Key { pressed: true, .. } | Event::Text(_) => self.alt_alone = false,
                _ => {}
            }
        }
        released_alone
    }

    /// Feed every event of this frame, in order, to the handler of the *current* mode (a key may
    /// change the mode for the events after it). Returns nothing; unhandled events go back to egui.
    fn keyboard_layer(&mut self, ctx: &egui::Context) {
        let events = take_events(ctx);
        let alt_alone = self.track_alt(&events);
        if matches!(self.mode, Mode::Home | Mode::Prefix | Mode::Form) {
            cancel_focus_move(ctx);
        }
        let mut kept = Vec::new();
        for ev in events {
            if self.swallow(&ev) {
                continue;
            }
            let handled = match self.mode {
                Mode::Home => self.home_event(ctx, &ev),
                Mode::Prefix => self.prefix_event(ctx, &ev),
                Mode::Author => self.author_event(ctx, &ev),
                Mode::Form => self.form_event(ctx, &ev),
                Mode::Menu => self.menu_event(ctx, &ev),
            };
            if !handled {
                kept.push(ev);
            }
        }
        if alt_alone {
            match self.mode {
                Mode::Home => self.open_menu(ctx, 0),
                Mode::Menu => self.close_menus(ctx),
                _ => {}
            }
        }
        put_events(ctx, kept);
    }

    /// A key handled by the layer also produces a `Text` event (same frame or later). Drop the
    /// first `Text` after it, unless another key comes first.
    fn swallow(&mut self, ev: &Event) -> bool {
        match ev {
            Event::Text(t) if self.pending_swallow => {
                self.pending_swallow = false;
                self.note(format!("  · swallowed {t:?} (text of a handled key)"));
                true
            }
            Event::Key {
                key, pressed: true, ..
            } if !is_modifier_key(*key) => {
                self.pending_swallow = false;
                false
            }
            _ => false,
        }
    }

    /// Mark a key press as handled: its text must not reach a widget.
    fn handled_key(&mut self) -> bool {
        self.pending_swallow = true;
        true
    }

    fn home_event(&mut self, ctx: &egui::Context, ev: &Event) -> bool {
        match ev {
            Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } if !is_modifier_key(*key) => {
                let key = *key;
                let acted = match chord(*modifiers) {
                    Chord::Plain => self.home_plain(ctx, key),
                    Chord::Ctrl => {
                        let cmd = match key {
                            Key::S => "session.save",
                            Key::P => "palette.open",
                            Key::Z => "edit.undo",
                            Key::Y => "edit.redo",
                            _ => return true,
                        };
                        self.dispatch(ctx, cmd);
                        true
                    }
                    Chord::Alt => {
                        let menu =
                            letter_of(key).and_then(|c| MENUS.iter().position(|m| m.key == c));
                        match menu {
                            Some(i) if !self.altgr_down => {
                                self.open_menu(ctx, i);
                                true
                            }
                            Some(_) => {
                                self.note("  · Alt+letter ignored: AltGr held");
                                false
                            }
                            None => false,
                        }
                    }
                    Chord::CtrlAlt => {
                        self.note(format!("  · Ctrl+Alt+{key:?} ignored (AltGr on Windows?)"));
                        false
                    }
                };
                // Only a key that did something swallows its text: an unbound Shift+' must
                // still deliver its `?`.
                if acted {
                    self.handled_key();
                }
                true
            }
            // Releases and modifier keys: nothing in Home.
            Event::Key { .. } => true,
            // Keys matched by the character they produce (layout-dependent punctuation).
            Event::Text(t) if t == "?" => {
                self.dispatch(ctx, "help.keys");
                true
            }
            Event::Text(t) => {
                self.note(format!("  · text {t:?} dropped in Home"));
                true
            }
            _ => false,
        }
    }

    /// Returns true if the key was bound.
    fn home_plain(&mut self, ctx: &egui::Context, key: Key) -> bool {
        let cmd = match key {
            Key::A => "author.start",
            Key::S => "algebra.simplify",
            Key::E => "algebra.expand",
            Key::F => "algebra.factor",
            Key::C => {
                self.mode = Mode::Prefix;
                self.prefix_since = ctx.input(|i| i.time);
                self.note("  -> prefix C");
                return true;
            }
            Key::ArrowUp => "nav.prev",
            Key::ArrowDown => "nav.next",
            Key::Home => "nav.first",
            Key::End => "nav.last",
            Key::Delete => "entry.delete",
            Key::F10 => {
                self.open_menu(ctx, 0);
                return true;
            }
            _ => return false,
        };
        self.dispatch(ctx, cmd);
        true
    }

    fn prefix_event(&mut self, ctx: &egui::Context, ev: &Event) -> bool {
        match ev {
            Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } if !is_modifier_key(*key) => {
                let hit = CALCULUS_KEYS.iter().find(|(k, _, _)| k == key);
                self.mode = Mode::Home;
                match (key, chord(*modifiers), hit) {
                    (Key::Escape, _, _) => self.note("  -> prefix cancelled"),
                    (_, Chord::Plain, Some((_, _, cmd))) => self.dispatch(ctx, cmd),
                    _ => self.note(format!("  · C {key:?} unbound")),
                }
                self.handled_key()
            }
            Event::Key { .. } | Event::Text(_) => true,
            _ => false,
        }
    }

    fn author_event(&mut self, ctx: &egui::Context, ev: &Event) -> bool {
        let id = Id::unique(AUTHOR_ID);
        let Event::Key {
            key,
            pressed: true,
            modifiers,
            ..
        } = ev
        else {
            // Tab releases too, so the TextEdit never sees Tab at all.
            return matches!(ev, Event::Key { key: Key::Tab, .. });
        };
        match (key, chord(*modifiers)) {
            (Key::Enter, Chord::Ctrl) => self.accept_author(ctx, "author.accept_simplify"),
            (Key::Enter, Chord::Plain) => self.accept_author(ctx, "author.accept"),
            (Key::Escape, _) => {
                self.dispatch(ctx, "author.cancel");
                self.leave_author(ctx);
            }
            (Key::Tab, _) => {
                cancel_focus_move(ctx);
                self.note("  · Tab kept in the author line");
            }
            (Key::F3, _) => {
                let s = self.highlighted();
                insert_at_cursor(ctx, id, &mut self.author, &s);
                self.note("  -> F3 inserted the highlighted entry");
            }
            (Key::F4, _) => {
                let s = format!("({})", self.highlighted());
                insert_at_cursor(ctx, id, &mut self.author, &s);
                self.note("  -> F4 inserted the highlighted entry in parentheses");
            }
            _ => return false,
        }
        true
    }

    fn accept_author(&mut self, ctx: &egui::Context, cmd: &str) {
        let text = std::mem::take(&mut self.author);
        if !text.trim().is_empty() {
            self.entries.push(text);
            self.highlight = self.entries.len() - 1;
        }
        self.dispatch(ctx, cmd);
        self.leave_author(ctx);
    }

    fn leave_author(&mut self, ctx: &egui::Context) {
        self.mode = Mode::Home;
        ctx.memory_mut(|m| m.surrender_focus(Id::unique(AUTHOR_ID)));
    }

    fn form_event(&mut self, ctx: &egui::Context, ev: &Event) -> bool {
        let h = self.highlighted();
        let Some(form) = self.form.as_mut() else {
            return false;
        };
        let field = form.field;
        match ev {
            Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => match (key, chord(*modifiers)) {
                (Key::Tab, _) => {
                    form.field = if modifiers.shift {
                        (field + 2) % 3
                    } else {
                        (field + 1) % 3
                    };
                    self.focus_form_field(ctx);
                }
                (Key::Enter, Chord::Ctrl) => self.run_form(ctx, true),
                (Key::Enter, Chord::Plain) => self.run_form(ctx, false),
                (Key::Escape, _) => {
                    self.form = None;
                    self.mode = Mode::Home;
                    self.dispatch(ctx, "form.cancel");
                }
                (Key::F3 | Key::F4, _) if field != 1 => {
                    let s = if *key == Key::F4 { format!("({h})") } else { h };
                    let (id, buf) = match field {
                        0 => (Id::unique(FORM_EXPR_ID), &mut form.expr),
                        _ => (Id::unique(FORM_VAR_ID), &mut form.var),
                    };
                    insert_at_cursor(ctx, id, buf, &s);
                }
                (Key::ArrowLeft, _) if field == 1 => {
                    form.amount = (form.amount + AMOUNTS.len() - 1) % AMOUNTS.len();
                }
                (Key::ArrowRight, _) if field == 1 => {
                    form.amount = (form.amount + 1) % AMOUNTS.len();
                }
                // The selection field takes letters through their Text event below.
                _ if field == 1 => return true,
                _ => return false,
            },
            Event::Key { key: Key::Tab, .. } => {}
            Event::Key { .. } => return field == 1,
            Event::Text(t) if field == 1 => {
                let c = t.chars().next().map(|c| c.to_ascii_lowercase());
                if let Some(i) = AMOUNTS.iter().position(|(_, k)| Some(*k) == c) {
                    form.amount = i;
                    form.field = 2;
                    self.note(format!(
                        "  -> amount {} (by letter), next field",
                        AMOUNTS[i].0
                    ));
                    self.focus_form_field(ctx);
                }
            }
            _ => return false,
        }
        true
    }

    fn focus_form_field(&mut self, ctx: &egui::Context) {
        let Some(form) = &self.form else { return };
        match form.field {
            0 => self.focus_request = Some(Id::unique(FORM_EXPR_ID)),
            2 => self.focus_request = Some(Id::unique(FORM_VAR_ID)),
            _ => ctx.memory_mut(|m| {
                m.surrender_focus(Id::unique(FORM_EXPR_ID));
                m.surrender_focus(Id::unique(FORM_VAR_ID));
            }),
        }
    }

    fn run_form(&mut self, ctx: &egui::Context, simplify: bool) {
        let Some(form) = self.form.take() else { return };
        self.mode = Mode::Home;
        let cmd = format!(
            "algebra.factor({}, {}, {}){}",
            form.expr,
            AMOUNTS[form.amount].0,
            form.var,
            if simplify { "+simplify" } else { "" }
        );
        self.dispatch(ctx, &cmd);
    }

    fn menu_event(&mut self, ctx: &egui::Context, ev: &Event) -> bool {
        let open = self.open_menu_request.or_else(|| self.open_menu_index(ctx));
        let Event::Key {
            key,
            pressed: true,
            modifiers,
            ..
        } = ev
        else {
            // Letters are mnemonics here, so their text goes nowhere.
            return matches!(ev, Event::Text(_));
        };
        if is_modifier_key(*key) {
            return false;
        }
        match (key, chord(*modifiers), open) {
            (Key::F10, _, _) => self.close_menus(ctx),
            (Key::Escape, _, Some(i)) if self.submenu_open => {
                // Derive: Esc goes back one level. egui closes the whole menu, so close only the
                // submenu and put the focus back on its button.
                MenuState::from_id(ctx, self.menu_popup_ids[i], |s| s.open_item = None);
                if let Some(b) = self.submenu_button {
                    self.focus_request = Some(b);
                }
                self.note("  -> Esc: closed the submenu only");
            }
            (Key::ArrowLeft | Key::ArrowRight, Chord::Plain, Some(i)) if !self.submenu_open => {
                // Right on the focused submenu button must still open the submenu (built in).
                let on_sub = self.submenu_button.is_some()
                    && ctx.memory(|m| m.focused()) == self.submenu_button;
                if *key == Key::ArrowRight && on_sub {
                    return false;
                }
                let n = MENUS.len();
                let next = if *key == Key::ArrowRight {
                    (i + 1) % n
                } else {
                    (i + n - 1) % n
                };
                cancel_focus_move(ctx);
                self.open_menu(ctx, next);
            }
            (_, Chord::Alt, _) => {
                if let Some(i) = letter_of(*key).and_then(|c| MENUS.iter().position(|m| m.key == c))
                {
                    self.open_menu(ctx, i);
                }
            }
            (_, Chord::Plain, Some(i)) if letter_of(*key).is_some() => {
                let c = letter_of(*key);
                let menu = &MENUS[i];
                let items: &[Item] = match (self.submenu_open, menu.sub) {
                    (true, Some((_, _, sub))) => sub,
                    _ => menu.items,
                };
                if let Some(item) = items.iter().find(|it| Some(it.key) == c) {
                    self.note(format!("  -> mnemonic {:?}", c.unwrap_or('?')));
                    self.dispatch(ctx, item.cmd);
                } else if let Some((_, k, _)) = menu.sub
                    && Some(k) == c
                    && let Some(b) = self.submenu_button
                {
                    self.focus_request = Some(b);
                    self.note("  -> mnemonic focuses the submenu button (-> or Enter opens it)");
                } else {
                    self.note(format!("  · no item for {:?}", c.unwrap_or('?')));
                }
            }
            _ => return false,
        }
        self.handled_key()
    }

    // --- drawing -----------------------------------------------------------------------------

    pub fn show(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.frame += 1;
        self.log_events(&ctx);
        self.keyboard_layer(&ctx);

        if let Some(id) = self.focus_request.take() {
            ctx.memory_mut(|m| m.request_focus(id));
        }

        egui::Panel::top("menu").show(ui, |ui| self.menu_bar(ui));
        egui::Panel::bottom("status").show(ui, |ui| self.status_bar(ui));
        egui::Panel::bottom("author").show(ui, |ui| self.author_line(ui));
        egui::Panel::right("log")
            .default_size(560.0)
            .show(ui, |ui| self.log_panel(ui));
        egui::CentralPanel::default().show(ui, |ui| self.algebra_window(ui));

        self.form_window(&ctx);
        self.which_key(&ctx);
        self.after_draw(&ctx);
    }

    fn after_draw(&mut self, ctx: &egui::Context) {
        let open = self.open_menu_index(ctx);
        match (self.mode, open) {
            // A menu opened with the mouse: letters become mnemonics.
            (Mode::Home, Some(_)) => self.mode = Mode::Menu,
            (Mode::Menu, None) if self.open_menu_request.is_none() => self.mode = Mode::Home,
            _ => {}
        }
        let author = Id::unique(AUTHOR_ID);
        let focused = ctx.memory(|m| m.focused());
        // A focus request made in the frame a widget (or a Modal) first appears may not stick:
        // keep asking until the field of the current mode holds the focus.
        let want = match (self.mode, &self.form) {
            (Mode::Author, _) => Some(author),
            (Mode::Form, Some(f)) if f.field == 0 => Some(Id::unique(FORM_EXPR_ID)),
            (Mode::Form, Some(f)) if f.field == 2 => Some(Id::unique(FORM_VAR_ID)),
            _ => None,
        };
        if let Some(w) = want
            && focused != Some(w)
        {
            self.focus_request = Some(w);
            ctx.request_repaint();
        }
        // Clicking the author line with the mouse enters Author mode.
        if self.mode == Mode::Home && focused == Some(author) {
            self.mode = Mode::Author;
            self.note("  -> Author mode by mouse");
        }
        if focused != self.last_focus {
            let name = match focused {
                None => "none".to_owned(),
                Some(id) if id == author => "author".to_owned(),
                Some(id) if id == Id::unique(FORM_EXPR_ID) => "form.expr".to_owned(),
                Some(id) if id == Id::unique(FORM_VAR_ID) => "form.var".to_owned(),
                Some(id) => id.short_debug_format().to_string(),
            };
            self.note(format!("  focus -> {name}"));
            self.last_focus = focused;
        }
    }

    fn menu_bar(&mut self, ui: &mut egui::Ui) {
        let mut clicked: Option<&'static str> = None;
        let request = self.open_menu_request.take();
        egui::MenuBar::new().ui(ui, |ui| {
            for (mi, menu) in MENUS.iter().enumerate() {
                let job = mnemonic_job(menu.title, menu.key, ui);
                let mut first = None;
                let mut sub_open = false;
                let mut sub_button = None;
                let (resp, _) = MenuButton::new(job).ui(ui, |ui| {
                    for item in menu.items {
                        let r = ui.button(mnemonic_job(item.label, item.key, ui));
                        first.get_or_insert(r.id);
                        if r.clicked() {
                            clicked = Some(item.cmd);
                        }
                    }
                    if let Some((label, key, items)) = menu.sub {
                        let (r, inner) =
                            SubMenuButton::new(mnemonic_job(label, key, ui)).ui(ui, |ui| {
                                for item in items {
                                    if ui.button(mnemonic_job(item.label, item.key, ui)).clicked() {
                                        clicked = Some(item.cmd);
                                    }
                                }
                            });
                        sub_button = Some(r.id);
                        sub_open = inner.is_some();
                    }
                });
                self.menu_popup_ids[mi] = Popup::default_response_id(&resp);
                self.menu_button_ids[mi] = resp.id;
                if first.is_some() {
                    self.menu_first_item[mi] = first;
                }
                if sub_button.is_some() {
                    self.submenu_button = sub_button;
                    self.submenu_open = sub_open;
                } else if self.open_menu_index(ui.ctx()) == Some(mi) {
                    self.submenu_open = false;
                }
            }
        });
        if let Some(i) = request {
            let ctx = ui.ctx();
            Popup::open_id(ctx, self.menu_popup_ids[i]);
            // Focus the first item once the menu is drawn (its id is known only then), as
            // Derive highlights the first choice.
            self.menu_focus_first = Some(i);
            ctx.request_repaint();
        } else if let Some(i) = self.menu_focus_first
            && self.open_menu_index(ui.ctx()) == Some(i)
            && let Some(first) = self.menu_first_item[i]
        {
            self.focus_request = Some(first);
            self.menu_focus_first = None;
            ui.ctx().request_repaint();
        }
        if let Some(cmd) = clicked {
            let ctx = ui.ctx().clone();
            self.dispatch(&ctx, cmd);
            self.close_menus(&ctx);
        }
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let mode = format!("{:?}", self.mode).to_uppercase();
            ui.label(RichText::new(mode).strong().color(Color32::LIGHT_BLUE));
            ui.separator();
            ui.label(&self.status);
            ui.separator();
            ui.label(
                "A author · S/E simplify/expand · F factor form · C prefix · Up/Down entries · \
                 F10 / Alt / Alt+letter menus · ? help · egui 0.38",
            );
        });
    }

    fn author_line(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label("Author:");
            let edit = egui::TextEdit::singleline(&mut self.author)
                .id(Id::unique(AUTHOR_ID))
                .desired_width(f32::INFINITY)
                .hint_text("A to type · Enter accept · Ctrl+Enter accept+simplify · Esc cancel · F3/F4 insert");
            ui.add(edit);
        });
    }

    fn algebra_window(&mut self, ui: &mut egui::Ui) {
        for (i, e) in self.entries.iter().enumerate() {
            let text = RichText::new(format!("#{:<3} {e}", i + 1)).monospace();
            if i == self.highlight {
                ui.label(text.background_color(ui.visuals().selection.bg_fill));
            } else {
                ui.label(text);
            }
        }
    }

    fn log_panel(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading("Event log");
            if ui.button("Copy").clicked() {
                ui.ctx().copy_text(self.log.join("\n"));
            }
            if ui.button("Save").clicked() {
                self.save_note = self.save_log();
            }
            if ui.button("Clear").clicked() {
                self.log.clear();
            }
            ui.label(&self.save_note);
        });
        egui::ScrollArea::vertical()
            .stick_to_bottom(true)
            .auto_shrink(false)
            .show(ui, |ui| {
                for line in &self.log {
                    ui.label(RichText::new(line).monospace().size(11.0));
                }
            });
    }

    fn save_log(&self) -> String {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("events-{}.log", std::env::consts::OS));
        match std::fs::write(&path, self.log.join("\n") + "\n") {
            Ok(()) => format!("saved {}", path.display()),
            Err(e) => format!("save failed: {e}"),
        }
    }

    fn form_window(&mut self, ctx: &egui::Context) {
        let Some(form) = self.form.as_mut() else {
            return;
        };
        egui::Modal::new(Id::unique("factor-form")).show(ctx, |ui| {
            ui.heading("Factor");
            egui::Grid::new("form-grid").num_columns(2).show(ui, |ui| {
                ui.label("Expression:");
                ui.add(egui::TextEdit::singleline(&mut form.expr).id(Id::unique(FORM_EXPR_ID)));
                ui.end_row();

                ui.label(if form.field == 1 { "> Amount:" } else { "Amount:" });
                ui.horizontal(|ui| {
                    for (i, (name, key)) in AMOUNTS.iter().enumerate() {
                        let job = mnemonic_job(name, *key, ui);
                        if ui.selectable_label(i == form.amount, job).clicked() {
                            form.amount = i;
                        }
                    }
                });
                ui.end_row();

                ui.label("Variable:");
                ui.add(egui::TextEdit::singleline(&mut form.var).id(Id::unique(FORM_VAR_ID)));
                ui.end_row();
            });
            ui.label("Tab/Shift+Tab fields · letter picks the amount · Enter run · Ctrl+Enter run+simplify · Esc cancel");
        });
    }

    fn which_key(&mut self, ctx: &egui::Context) {
        self.which_key_visible = false;
        if self.mode != Mode::Prefix {
            return;
        }
        let waited = ctx.input(|i| i.time) - self.prefix_since;
        if waited < WHICH_KEY_DELAY {
            ctx.request_repaint_after_secs((WHICH_KEY_DELAY - waited) as f32);
            return;
        }
        self.which_key_visible = true;
        egui::Area::new(Id::unique("which-key"))
            .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-580.0, -60.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.label(RichText::new("C …").strong());
                    for (_, k, cmd) in CALCULUS_KEYS {
                        ui.label(RichText::new(format!("{k}  {cmd}")).monospace());
                    }
                    ui.label(RichText::new("Esc  cancel").monospace());
                });
            });
    }
}

impl eframe::App for Probe {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}

//! `update()`: the app logic.

use acas_i18n::Lang;
use std::collections::BTreeMap;

use acas_expr::parser::{Input, parse_input};
use acas_expr::print::mathml::MathTheme;
use acas_expr::relation::is_condition;
use acas_expr::{
    Expr, Head, NumberStyle, ParseError, ParseErrorKind, Path, diagnose, index_subscripts,
    print_canonical, print_latex_in, print_mathml_in, print_starmath_in,
};
use acas_session::{
    ArgValue, Body, EntryId, Provenance, Session, comment_edit_line, comment_line, comment_typed,
};

use crate::action::Action;
use crate::args::default_args;
use crate::build;
use crate::clipboard;
use crate::declare_form;
use crate::demo;
use crate::display::display_style;
use crate::effect::Effect;
use crate::export;
use crate::files;
use crate::form;
use crate::help::{self, HelpKind, HelpScroll};
use crate::library::call_warnings_in;
use crate::link;
use crate::localize;
use crate::mcp;
use crate::menu::Setting;
use crate::palette;
use crate::plot;
use crate::precision_form;
use crate::prefs_form;
use crate::radix_form;
use crate::registry::Registry;
use crate::run;
use crate::select;
use crate::spec::{Applicability, CommandId, CommandKind, CommandSpec, Mode};
use crate::state::{AppState, ZOOM_MAX, ZOOM_MIN};

/// The default engine time limit in milliseconds: the default of the
/// `time_limit_seconds` preference, which every request takes through
/// [`crate::prefs::Preferences::time_limit_ms`].
pub const DEFAULT_TIME_LIMIT_MS: u64 = 30_000;

/// The status message while an engine job runs: a second engine command is
/// refused with it, and Esc cancels the job. An MCP run request refused while a job runs is
/// answered with it on its reply channel instead (see [`crate::run::start_mcp`]).
pub(crate) const BUSY_MESSAGE: &str = "computing… (Esc cancels)";

/// While an engine job runs, refuses what would start a second one: sets the busy
/// message and returns `true`; otherwise changes nothing and returns `false`. Also refuses
/// a `plot.add` that needs the engine.
pub(crate) fn refuse_if_busy(state: &mut AppState) -> bool {
    if state.busy() {
        state.error(state.tr("msg-busy", BUSY_MESSAGE));
        true
    } else {
        false
    }
}

/// Sets the message `<name>: not available yet` — the refusal for an unavailable command.
pub(crate) fn not_available(state: &mut AppState, name: &str) {
    state.error(state.trf(
        "msg-not-available",
        &[("name", name)],
        &format!("{name}: not available yet"),
    ));
}

/// Applies `action` to `state` and returns the effects for the runtime.
///
/// Dispatch:
/// - `EngineDone(job, response)` and `EngineUnavailable(job, reason)` go to
///   `run::engine_done` and `run::engine_unavailable`;
/// - `Run(id)` clears the message, then `run_id` applies the command: an unknown id or a
///   failed applicability (`applicability_refusal`) only sets a message, a math command
///   opens its form — busy and applicability are checked at
///   submit — and an App command goes to its helper below (the author line, navigation,
///   delete, the entry moves, undo/redo, re-evaluate, the form keys, the menu bar, the menu
///   items' commands: the Session settings, zoom, the theme, Quit, About, the copies);
/// - `SetSetting(setting)` clears the message, then `set_setting` sets the session's
///   setting;
/// - `DemoStart(id)` clears the message, then starts the demo with that id — a pick in the
///   Help ▸ Demos submenu;
/// - `LibraryLoad(id)` clears the message, then loads that library topic — a pick in the
///   Library menu (see [`crate::library::load`]);
/// - `FormEdit(field, text)` edits the open form's field `field` (see `form::edit_field`);
///   when the edit picks a choice option on the last field, the form is submitted at once;
/// - `PaletteEdit(text)` edits the open palette's query (see `palette::edit_query`);
/// - `OpenMenu` — a click on the menu bar — enters Menu mode exactly as the `menu.open`
///   command does (remembering the current mode as `return_mode`, the selection kept), but
///   without a mode check: a mouse action, like the plot pane's, so the bar opens from Plot
///   too;
/// - `FollowLink(target)` — a click on a comment's link — follows the link as `entry.activate`
///   does for the focused link, handled like `Action::Highlight` (see `link::click`);
/// - the plot pane's mouse actions (`PlotResized`, `PlotPan`, `PlotZoomAt`, `PlotSetCross`) go to
///   the plot helpers.
///
/// After the action, a parametric plot answer waiting in `plot::PlotState::queued` for an open
/// form to close opens its range form once no form is open and the mode is Home, Plot or Demo
/// (see `plot::open_queued`).
///
/// Every rule lives on the helper that implements it; see their docs.
pub fn update(state: &mut AppState, registry: &Registry, action: Action) -> Vec<Effect> {
    let effects = match action {
        Action::EngineDone(job, response) => {
            // The demo controller reads only whether the answer was a result; the ordinary
            // handling above already appended it or set the error message.
            let success = matches!(&response, Ok(output) if run::has_answer(output));
            let mut effects = run::engine_done(state, registry, job, response);
            effects.extend(demo::engine_done(state, registry, job, success));
            effects
        }
        Action::EngineUnavailable(job, reason) => {
            let mut effects = run::engine_unavailable(state, registry, job, &reason);
            effects.extend(demo::engine_done(state, registry, job, false));
            effects
        }
        Action::Highlight(n) => {
            highlight_entry(state, n);
            Vec::new()
        }
        Action::FollowLink(target) => {
            link::click(state, target);
            Vec::new()
        }
        Action::DemoStart(id) => {
            state.message = None;
            demo::start_by_id(state, registry, &id)
        }
        Action::LibraryLoad(id) => {
            state.message = None;
            crate::library::pick(state, &id);
            Vec::new()
        }
        Action::Run(id) => {
            state.message = None;
            run_id(state, registry, &id)
        }
        Action::SetSetting(setting) => {
            state.message = None;
            set_setting(state, setting);
            Vec::new()
        }
        // The app's own status messages: the message only.
        Action::Notice(kind, text) => {
            state.set_message(kind, text);
            Vec::new()
        }
        // The author line's text field, as `PaletteEdit` is for the palette.
        Action::AuthorEdit(text) => {
            if state.mode == Mode::Author {
                state.author = text;
            }
            Vec::new()
        }
        Action::FormEdit(field, text) => {
            let submit_now = form::edit_field(state, field, text);
            // A Declare form's name field re-reads the current declaration or renames the cells.
            declare_form::edit_name(state, field);
            declare_form::sync_variable_fields(state);
            form::settle_focus(state);
            // An option letter picked on the form's last field accepts the form at once,
            // exactly as `form.submit` (Enter) would.
            if submit_now {
                submit(state, registry, false)
            } else {
                Vec::new()
            }
        }
        Action::FormFocus(index) => {
            form::focus_field(state, index);
            Vec::new()
        }
        Action::FormStep(index, step) => {
            form::step_choice(state, index, step);
            declare_form::sync_variable_fields(state);
            form::settle_focus(state);
            Vec::new()
        }
        Action::PaletteEdit(text) => {
            palette::edit_query(state, text);
            Vec::new()
        }
        Action::OpenMenu => {
            // A click on the menu bar: exactly what the `menu.open` command
            // does — enter Menu mode, remembering the current mode as `return_mode`, the
            // selection kept — but without a mode check, as a mouse action like the plot
            // pane's, so the bar opens from Plot too.
            enter_mode(state, Mode::Menu);
            Vec::new()
        }
        // The plot pane's mouse: none of them
        // clears the message or touches the undo history.
        Action::PlotResized { width, height } => {
            plot::resized(state, width, height);
            Vec::new()
        }
        Action::PlotPan { dx, dy } => {
            plot::pan(state, dx, dy);
            Vec::new()
        }
        Action::PlotZoomAt { x, y, factor } => {
            plot::zoom_at(state, x, y, factor);
            Vec::new()
        }
        Action::PlotSetCross { x, y } => plot::set_cross(state, x, y),
        // The file runtime's answers.
        Action::FileChosen(purpose, path) => files::chosen(state, purpose, path),
        Action::FileWritten(purpose, path) => files::written(state, purpose, path),
        Action::FileRead(path, text) => files::read(state, path, &text),
        Action::FileFailed(purpose, path, message) => files::failed(state, purpose, path, &message),
        Action::CloseRequested => files::close_requested(state),
        Action::Mcp(request) => mcp::apply(state, registry, request),
    };
    plot::open_queued(state);
    effects
}

/// `Run(id)`: looks the command up and applies it (see [`update`]); the message is cleared
/// already. An unknown id sets `unknown command <id>`. An unavailable command
/// is refused with
/// [`not_available`] and nothing else happens — before any other check. A command whose
/// registered modes do not include the current one is refused next with
/// `<Name>: not in <MODE> mode`; in Select, a command registered for Home but
/// not Select first leaves Select. While a job runs,
/// only what runs at once without a form and would start a second engine job is refused next —
/// `entry.reevaluate`; the engine commands
/// are refused at submit instead, so a form opens even while a job runs. A math command
/// (anything but an App command) opens its form through [`form::open`] and returns no
/// effects — no busy or applicability check happens here, both happen at [`submit`]. An App
/// command goes through the applicability check ([`applicability_refusal`]) and then the match
/// below (the author line and its F3/F4 insert, navigation, Select, the comment's links, delete,
/// the entry moves, undo/redo, re-evaluate, the form keys, the menu bar, the palette, and the
/// menu items' commands — the Session settings and their cycling, the Session forms (Precision…,
/// Radix…), Declare variable, zoom, the theme, Quit, About, the copies, Insert entry from Home —
/// and the plot commands), or is refused with [`not_available`].
fn run_id(state: &mut AppState, registry: &Registry, id: &CommandId) -> Vec<Effect> {
    let Some(spec) = registry.get(id.as_str()) else {
        state.error(unknown_command(state, id.as_str()));
        return Vec::new();
    };
    if !spec.available {
        not_available(state, spec.title());
        return Vec::new();
    }
    // Mode gating: a command runs only in the modes it is registered for —
    // otherwise it is refused with `<Name>: not in <MODE> mode` and nothing else happens
    // (before any other check). In Select, a command registered for Home but not Select first
    // leaves Select ([`select::leave_if_select`]: any command → back to Home); a command
    // registered for Select itself keeps the selection.
    if !spec.runs_in(state.mode) {
        let mode = state.mode.name_in(state.lang());
        state.error(state.trf(
            "msg-not-in-mode",
            &[("name", spec.title()), ("mode", &mode)],
            &format!("{}: not in {mode} mode", spec.name),
        ));
        return Vec::new();
    }
    if state.mode == Mode::Select && !spec.modes.contains(&Mode::Select) {
        select::leave_if_select(state);
    }
    // While a job runs, only what would start a second engine job at once (without a form) is
    // refused before anything else happens: only `entry.reevaluate`,
    // which replays a command entry at once, and a `plot.add` that needs the engine, whose check
    // is in [`plot::add`]. The engine commands
    // themselves are refused at [`submit`] instead — their forms open even while a job runs —
    // and the author line's trailing `=` is refused in [`append_typed`]; navigation, Select
    // moves, building commands, delete and undo keep working.
    if id.as_str() == "entry.reevaluate" && refuse_if_busy(state) {
        return Vec::new();
    }
    if spec.kind != CommandKind::App {
        form::open(state, spec);
        return Vec::new();
    }
    if let Some(refusal) = applicability_refusal(state, spec) {
        state.error(refusal);
        return Vec::new();
    }
    // The plot commands and `view.plot_pane`; `plot.add` returns the
    // effects of its Simplify job and of the mode change into Plot mode.
    if let Some(effects) = plot::run(state, id.as_str()) {
        return effects;
    }
    match id.as_str() {
        "author.start" => return start_author(state),
        "author.accept" => return accept_author(state, registry),
        "author.accept_simplify" => return accept_simplify(state, registry),
        "author.cancel" => cancel_author(state),
        "author.insert_entry" => return insert_entry(state, false),
        "author.insert_entry_paren" => return insert_entry(state, true),
        "nav.prev" => navigate(state, Nav::Prev),
        "nav.next" => navigate(state, Nav::Next),
        "nav.first" => navigate(state, Nav::First),
        "nav.last" => navigate(state, Nav::Last),
        "select.start" => return select::start(state),
        "entry.activate" => return link::activate(state, spec.title()),
        "link.next" => link::step(state, &spec.name, true),
        "link.prev" => link::step(state, &spec.name, false),
        "select.prev" => select::prev(state),
        "select.next" => select::next(state),
        "select.parent" => select::parent(state),
        "select.child" => select::child(state),
        "select.first" => select::first(state),
        "select.last" => select::last(state),
        "select.whole" => select::whole(state),
        "select.exit" => return select::exit(state),
        "job.cancel" => return run::cancel(state),
        "form.next" => form::move_focus(state, true),
        "form.prev" => form::move_focus(state, false),
        "form.submit" => return submit(state, registry, false),
        "form.submit_simplify" => return submit(state, registry, true),
        "form.cancel" => plot::cancel_form(state),
        "entry.delete" => delete_highlighted(state),
        "entry.edit" => return edit_comment(state),
        "entry.move_up" => move_highlighted(state, true),
        "entry.move_down" => move_highlighted(state, false),
        "entry.reevaluate" => return reevaluate(state, registry),
        "entry.copy_text" => return copy_entry(state, print_canonical, Some(comment_typed)),
        "entry.copy_latex" => {
            let style = copy_style(state);
            return copy_entry(
                state,
                |expr| print_latex_in(expr, &style),
                Some(export::stored_comment_latex),
            );
        }
        "entry.copy_mathml" => {
            let style = copy_style(state);
            return copy_entry(
                state,
                |expr| print_mathml_in(expr, None, &MathTheme::default(), &style),
                None,
            );
        }
        "entry.copy_starmath" => {
            let style = copy_style(state);
            return copy_entry(state, |expr| print_starmath_in(expr, &style), None);
        }
        "session.copy_text" => return clipboard::copy_session(state),
        "plot.copy_image" => return clipboard::copy_plot(state),
        "edit.undo" => {
            undo_redo(state, true);
        }
        "edit.redo" => {
            undo_redo(state, false);
        }
        // The menu bar.
        "menu.open" => enter_mode(state, Mode::Menu),
        "menu.close" => leave_mode(state),
        // The palette's commands.
        "palette.open" => palette::open(state),
        "palette.close" => palette::close(state),
        "palette.next" => palette::move_selection(state, registry, true),
        "palette.prev" => palette::move_selection(state, registry, false),
        "palette.run" => return palette::run(state, registry),
        // The menu items' App commands.
        "export.latex" => return export::run(state),
        "export.plot" => return export::run_plot(state),
        "export.view" => return export::run_view(state),
        "app.preferences" => prefs_form::open(state),
        "app.reset_preferences" => prefs_form::open_reset(state),
        "app.quit"
        | "session.new"
        | "session.open"
        | "session.open_recent"
        | "session.save"
        | "session.save_as" => return files::run(state, id.as_str()),
        "help.about" => about(state),
        // The demo playback commands.
        "demo.enter" => return demo::enter(state, registry),
        "demo.next" => return demo::activate(state, registry, demo::DemoControl::Next),
        "demo.all" => return demo::activate(state, registry, demo::DemoControl::All),
        "demo.escape" => return demo::activate(state, registry, demo::DemoControl::Stop),
        "demo.focus_next" => demo::move_focus(state, true),
        "demo.focus_prev" => demo::move_focus(state, false),
        // The help pane.
        "help.context" => help::open(state, HelpKind::Context(state.mode)),
        "help.keys" => help::open(state, HelpKind::Keys),
        "help.syntax" => help::open(state, HelpKind::Syntax),
        "help.functions" => help::open(state, HelpKind::Functions),
        "help.library" => help::open(state, HelpKind::Library),
        "help.close" => help::close(state),
        "help.line_up" => return vec![Effect::ScrollHelp(HelpScroll::LineUp)],
        "help.line_down" => return vec![Effect::ScrollHelp(HelpScroll::LineDown)],
        "help.page_up" => return vec![Effect::ScrollHelp(HelpScroll::PageUp)],
        "help.page_down" => return vec![Effect::ScrollHelp(HelpScroll::PageDown)],
        "view.zoom_in" => zoom(state, 1),
        "view.zoom_out" => zoom(state, -1),
        "view.theme" => return cycle_theme(state),
        "session.input_mode" | "session.multiplication" | "session.domain" | "session.angles" => {
            cycle_setting(state, id.as_str())
        }
        "session.precision" => precision_form::open(state),
        "session.radix" => radix_form::open(state),
        // Declare ▸ ….
        "declare.variable" | "declare.function" | "declare.vector" | "declare.matrix" => {
            declare_form::open(state, id.as_str())
        }
        _ => not_available(state, spec.title()),
    }
    Vec::new()
}

/// The entry `id`'s expression, if the entry exists and has one (a comment has none).
pub(crate) fn entry_expr_ref(state: &AppState, id: EntryId) -> Option<&Expr> {
    state.session.get(id).and_then(|entry| entry.expr())
}

/// The entry `id`'s expression, if it has one — a clone of [`entry_expr_ref`].
fn entry_expr(state: &AppState, id: EntryId) -> Option<Expr> {
    entry_expr_ref(state, id).cloned()
}

/// The highlighted entry's expression, if it has one.
pub(crate) fn highlighted_expr_ref(state: &AppState) -> Option<&Expr> {
    state.highlight.and_then(|id| entry_expr_ref(state, id))
}

/// The highlighted comment, as its entry's id and stored text, when the highlighted entry
/// exists and is a comment.
pub(crate) fn highlighted_comment_ref(state: &AppState) -> Option<(EntryId, &str)> {
    let id = state.highlight?;
    let entry = state.session.get(id)?;
    match &entry.body {
        Body::Comment(stored) => Some((id, stored)),
        Body::Expr(_) => None,
    }
}

/// Applies the math command `spec` to `target` — the resolved expression field of a submitted
/// form ([`form::resolve_target`]), or the expression a run without a form passes — with the
/// source entry `source` (the entry the command ran on; `None` for a typed expression in a
/// form's expression field, or a trailing `=` on the author line) and the
/// selection `selection` recorded in the results' provenance, with the arguments
/// `args` (a submitted form's values, or the command's defaults for the runs without a form):
/// decodes them — an engine command (`run::command_op`) starts a job recording them, a building
/// command (`build::build_expr`) appends the built node at once recording them, with `source` as
/// its input (an empty input list for a typed expression). When the recorded arguments ask for
/// "run and simplify" — `then` holds [`run::SIMPLIFY_ID`] — the
/// run is chained instead: a building command's built node is not appended but simplified by one
/// job (`run::run_built_then`), an engine command's results are each simplified in turn
/// (`run::run_op` with `then`); a re-evaluate replays the recorded `then` for free. A command run
/// from Select mode leaves it: mode Home, selection `None`, the new entry highlighted as usual.
/// `parse_warning` is the warning of the author line whose accept runs the command, carried on
/// the job's target so the answer does not lose it; `None` for runs no author accept started.
/// A built node that binds a variable given apart from the body is also checked for a name
/// subscripted with that variable: its index warnings merge into `parse_warning` (see
/// [`merge_built_warnings`]), which a chained run carries to its answer and a plain append
/// shows on the status line.
/// Returns `None` when `spec` is neither, so the caller can say `<Name>: not available yet`.
pub(crate) fn apply_command(
    state: &mut AppState,
    spec: &CommandSpec,
    target: Expr,
    source: Option<EntryId>,
    selection: Option<Path>,
    args: BTreeMap<String, ArgValue>,
    parse_warning: Option<String>,
) -> Option<Vec<Effect>> {
    let mut op_target = Some(target);
    let then = run::wants_simplify(&args);
    let op = run::command_op(spec.id.as_str(), &mut op_target, &args);
    let built = if op.is_some() {
        None
    } else {
        build::build_expr(spec.id.as_str(), &mut op_target, &args)
    };
    // A built node can bind a variable given apart from the body (a form's variable field),
    // so it can hold a name subscripted with that variable which no typed text shows.
    // Only a node that binds an index is checked: any other command around an entry would
    // repeat the warnings of what that entry already holds.
    let parse_warning = match built.as_ref() {
        Some(built) if binds_index(built) => {
            merge_built_warnings(state, built, parse_warning, state.lang())
        }
        _ => parse_warning,
    };
    let job_target = run::JobTarget {
        source,
        selection,
        args,
        refs: Vec::new(),
        settings: state.session.settings().clone(),
        scope: run::Scope::of(&state.session, source),
        parse_warning,
    };
    let effects = if let Some(op) = op {
        Some(run::run_op(state, spec, op, job_target, then))
    } else if let Some(built) = built {
        if then {
            // Checked before the job starts: the engine reads its request as text.
            match build::as_reloaded(&built) {
                Ok(built) => Some(run::run_built_then(state, spec, built, job_target)),
                Err(error) => {
                    run::refused(state, spec.title(), &job_target, &error);
                    Some(Vec::new())
                }
            }
        } else {
            match run::append_result(state, &spec.id, &job_target, built) {
                Ok(_) => {
                    if let Some(warning) = job_target.parse_warning.clone() {
                        state.warn(warning);
                    }
                }
                Err(error) => run::refused(state, spec.title(), &job_target, &error),
            }
            Some(Vec::new())
        }
    } else {
        None
    };
    if effects.is_some() {
        select::leave_if_select(state);
    }
    effects
}

// ---------------------------------------------------------------- the form's submit

/// `form.submit` (Enter) and `form.submit_simplify` — `Enter`
/// runs the open form's command with the form's values, Ctrl+Enter runs it and then simplifies
/// the result (`then_simplify`); a no-op without an open form. An App command's form has no
/// expression field and goes straight to its handler in [`plot`] (see [`submit_app`]).
/// Otherwise the fields are resolved first —
/// the argument fields through [`form::collect_args`] and the expression field (field 0) through
/// [`form::resolve_target`]: blank or `#n` of the highlighted entry keeps the
/// highlighted entry (and its selected part in Select mode), `#k` targets the whole entry at
/// position `k`, and anything else is a typed expression recorded as the argument `target`. A
/// bad field keeps the form open with the error on it and says `<Name>: check the form`. Then a
/// run that needs the engine is refused while a job runs — an engine command
/// ([`run::is_engine_command`]), and Ctrl+Enter on any command but Simplify, which needs the
/// engine even for a building command — the busy message is set and the form stays open. The
/// applicability is checked on the resolved target: a refusal
/// sets its message, closes the form and returns to the mode the form was opened from, since
/// there is nothing to run the command on. Otherwise the form closes, the app returns to that
/// mode, and the command runs on the resolved target through [`apply_command`] with the form's
/// arguments; a Ctrl+Enter on a command other than Simplify itself — for Simplify, Ctrl+Enter
/// is exactly plain Simplify and records nothing extra — additionally records the argument
/// `then` = `algebra.simplify` in the arguments, so the results read
/// `Simplify(Name(#n))` and a re-evaluate replays it. Substitute on a selected part instead
/// runs on the whole highlighted entry, recorded unprimed (`selection` `None`) with the part
/// as the `Expr` argument `part`; its `value` field applies to the highlighted entry's part
/// only, so a different target — another `#k` entry or a typed expression — keeps the form
/// open with the error `a part's value applies to the highlighted entry` on the Expression
/// field. A command with no implementation yet is refused with [`not_available`].
fn submit(state: &mut AppState, registry: &Registry, then_simplify: bool) -> Vec<Effect> {
    let Some(mut form) = state.form.take() else {
        return Vec::new();
    };
    let Some(spec) = registry.get(form.command.as_str()) else {
        state.error(unknown_command(state, form.command.as_str()));
        form::close(state);
        return Vec::new();
    };
    // An App command's form has no expression field: it goes to the command's
    // handler in [`plot`] — the options form and the range form — instead of
    // [`form::resolve_target`].
    if spec.kind == CommandKind::App {
        return submit_app(state, spec, form);
    }
    let ctx = state.session.parse_context();
    let mut args = BTreeMap::new();
    let fields_valid = form::collect_args(state.lang(), &mut form, &ctx, &mut args);
    let resolved = form::resolve_target(state, &mut form, &ctx, &mut args);
    let target = match (fields_valid, resolved) {
        (true, Some(target)) => target,
        _ => return form::refuse_submit(state, spec, form),
    };
    // Substitute on a selected part refuses a target other than the highlighted entry's part.
    if spec.id.as_str() == build::SUBSTITUTE_ID
        && form::has_field(&form, "value")
        && target.whole_on_part().is_none()
    {
        form.fields[0].error = Some(state.tr(
            "msg-part-highlighted",
            "a part's value applies to the highlighted entry",
        ));
        return form::refuse_submit(state, spec, form);
    }
    // Ctrl+Enter: unless the command is Simplify itself, the submit records
    // `then` = Simplify's id in the arguments, and the run needs the engine (the chained
    // Simplify job), so it is refused while a job runs even for a building command.
    let then_simplify = then_simplify && spec.id.as_str() != run::SIMPLIFY_ID;
    if (run::is_engine_command(spec.id.as_str()) || then_simplify) && refuse_if_busy(state) {
        return keep_form_open(state, form);
    }
    if let Some(refusal) = target_refusal(state, spec, &target) {
        state.error(refusal);
        form::close(state);
        return Vec::new();
    }
    if then_simplify {
        args.insert(
            "then".to_string(),
            ArgValue::Text(run::SIMPLIFY_ID.to_string()),
        );
    }
    form::close(state);
    let Some(expr) = target.expr().cloned() else {
        return Vec::new();
    };
    // Substitute on a selected part runs on the WHOLE highlighted entry, recorded unprimed —
    // `selection` `None`, so the status reads `Sub(#1)` — with the part itself (`expr`) as the
    // `Expr` argument `part`; the `value` field is
    // already in `args`.
    let (expr, selection) = if spec.id.as_str() == build::SUBSTITUTE_ID
        && let Some(whole) = target.whole_on_part()
    {
        args.insert("part".to_string(), ArgValue::Expr(expr));
        (whole.clone(), None)
    } else {
        (expr, target.selection().cloned())
    };
    match apply_command(state, spec, expr, target.source(), selection, args, None) {
        Some(effects) => effects,
        None => {
            not_available(state, spec.title());
            Vec::new()
        }
    }
}

/// Puts `form` back as the open form and returns no effects: a submit that keeps the form open
/// (an invalid field, an engine command refused while a job runs).
fn keep_form_open(state: &mut AppState, form: form::FormState) -> Vec<Effect> {
    state.form = Some(form);
    Vec::new()
}

/// `form.submit` of an App command's form: a plot form goes to its handler in
/// [`plot`], a Session form (Precision…, Radix…) to its module, which either finishes — closing
/// the form back to the mode it was opened from (`return_mode`) — or puts it back open with the
/// errors on the fields. A command with no such handler is refused with [`not_available`].
fn submit_app(state: &mut AppState, spec: &CommandSpec, form: form::FormState) -> Vec<Effect> {
    match spec.id.as_str() {
        "app.preferences" => prefs_form::submit(state, spec, form),
        "app.reset_preferences" => prefs_form::submit_reset(state, &form),
        "session.precision" => precision_form::submit(state, spec, form),
        "session.radix" => radix_form::submit(state, spec, form),
        "declare.variable" | "declare.function" | "declare.vector" | "declare.matrix" => {
            declare_form::submit(state, spec, form)
        }
        id @ ("session.new" | "session.open" | "session.open_recent" | "app.quit") => {
            files::submit(state, id, form)
        }
        "plot.options" => plot::submit_options(state, spec, form),
        "plot.add" => plot::submit_range(state, spec, form),
        _ => {
            not_available(state, spec.title());
            form::close(state);
            Vec::new()
        }
    }
}

// ---------------------------------------------------------------- applicability

/// The refusal message when `spec` does not apply to the highlighted entry, or `None` when it
/// does — the messages of [`refusal_message`], checked on the expression the command sees: the
/// selected part in Select mode, else the whole entry (see [`select::target_expr`]).
fn applicability_refusal(state: &AppState, spec: &CommandSpec) -> Option<String> {
    let entry = state.highlight.and_then(|id| state.session.get(id));
    let expr = entry
        .and_then(|entry| entry.expr())
        .map(|expr| select::target_expr(expr, state.selection.as_ref()));
    refusal_message(state.lang(), spec, entry.is_some(), expr)
}

/// The refusal message when `spec` does not apply to a submitted form's resolved `target`,
/// or `None` when it does — the messages of [`refusal_message`], checked on the resolved
/// target: its entry and the expression the command would run on — the selected part in
/// Select mode, else the whole entry, or the typed expression.
fn target_refusal(
    state: &AppState,
    spec: &CommandSpec,
    target: &form::FormTarget,
) -> Option<String> {
    let has_entry = target
        .source()
        .is_some_and(|id| state.session.get(id).is_some());
    refusal_message(state.lang(), spec, has_entry, target.expr())
}

/// The refusal message in `lang` when the command `spec` does not apply to a run with the source entry `has_entry` (the entry exists) and the expression `expr` the
/// command would run on, or `None` when it does (`Always` commands apply to anything):
/// `<Name>: no entry highlighted` when there is neither an entry nor an expression, `<Name>: the
/// entry is not a comment` when a comment is needed but the entry holds an expression,
/// `<Name>: the entry is a comment` when there is an entry but no expression, `<Name>: a
/// declaration has no value` when the expression's root is a `Head::Declare` and the command
/// needs more than a formula, and
/// `<Name>: not a relation` when a condition is needed but `expr` is not one (see
/// [`acas_expr::relation::is_condition`]).
pub(crate) fn refusal_message(
    lang: Lang,
    spec: &CommandSpec,
    has_entry: bool,
    expr: Option<&Expr>,
) -> Option<String> {
    let applies_to = spec.applies_to;
    if applies_to == Applicability::Always {
        return None;
    }
    let name = spec.title();
    let refusal = |id: &str, reason: &str| {
        Some(acas_i18n::format_or(
            lang,
            id,
            &[("name", name)],
            &format!("{name}: {reason}"),
        ))
    };
    if !has_entry && expr.is_none() {
        return refusal("msg-no-entry-highlighted", "no entry highlighted");
    }
    if applies_to == Applicability::NeedsEntry && has_entry {
        return None;
    }
    if applies_to == Applicability::NeedsComment {
        // A comment entry has no expression; an expression entry (or a typed expression) is
        // not a comment.
        return if has_entry && expr.is_none() {
            None
        } else {
            refusal("msg-not-a-comment", "the entry is not a comment")
        };
    }
    let Some(expr) = expr else {
        return refusal("msg-is-a-comment", "the entry is a comment");
    };
    if applies_to != Applicability::NeedsFormula && matches!(expr, Expr::Node(Head::Declare, _)) {
        return refusal("msg-declaration-no-value", "a declaration has no value");
    }
    if applies_to == Applicability::NeedsRelation && !is_condition(expr) {
        return refusal("msg-not-a-relation", "not a relation");
    }
    None
}

/// The message for a command id the registry does not know.
pub(crate) fn unknown_command(state: &AppState, id: &str) -> String {
    state.trf(
        "msg-unknown-command",
        &[("id", id)],
        &format!("unknown command {id}"),
    )
}

// ---------------------------------------------------------------- the author line

/// `author.start`: enters Author mode, stopping a playing demo first (see
/// [`enter_base_mode`]); returns the stop's effects. From Select (the command is registered
/// for Select too) the selection is kept, so F3/F4 paste the selected part into the author
/// line. The line appends, so any comment being edited is forgotten.
fn start_author(state: &mut AppState) -> Vec<Effect> {
    state.editing = None;
    enter_base_mode(state, Mode::Author)
}

/// `entry.edit` (F2): loads the highlighted comment into the author line as `"` plus its
/// typed form (links as the current `#n`, see [`comment_edit_line`]), records the entry as
/// the one being edited, and enters Author mode; accepting the line replaces the comment in
/// place (see [`accept_edit`]). The applicability check above already refused it with
/// `Edit comment: no entry highlighted` or `Edit comment: the entry is not a comment`, so the
/// highlighted entry exists and is a comment.
fn edit_comment(state: &mut AppState) -> Vec<Effect> {
    let Some((id, stored)) = highlighted_comment_ref(state) else {
        return Vec::new();
    };
    let line = comment_edit_line(stored, &state.session);
    state.author = line;
    state.editing = Some(id);
    enter_base_mode(state, Mode::Author)
}

/// A line that accepts nothing — a blank line or an empty comment — just returns to Home: the
/// selection is cleared as every return to Home does, and the line's text stays on the line.
fn accept_nothing(state: &mut AppState) {
    state.selection = None;
    state.mode = Mode::Home;
}

/// The author line to accept: its text when it is not blank. A blank line accepts nothing (see
/// [`accept_nothing`]).
fn author_line(state: &mut AppState) -> Option<String> {
    if state.author.trim().is_empty() {
        accept_nothing(state);
        None
    } else {
        Some(state.author.clone())
    }
}

/// Leaves Author mode: clears the author line, the comment being edited and the selection,
/// and returns to Home (after an accepted line; `author.cancel` goes back to Select instead
/// when a selection is kept).
fn leave_author(state: &mut AppState) {
    clear_line(state);
    state.selection = None;
    state.mode = Mode::Home;
}

/// Empties the author line and forgets the comment it was editing, which the line alone
/// identifies.
fn clear_line(state: &mut AppState) {
    state.author.clear();
    state.editing = None;
}

/// Accepts `text` as a comment when it is one (see [`comment_line`]): a non-empty comment is
/// appended and highlighted and the author line is left; an empty comment accepts nothing (see
/// [`accept_nothing`]); a link to a missing entry changes nothing, so the line and the Author
/// mode stay. Returns whether `text` was a comment — when it was not, the caller takes the
/// expression path. A comment starts no job, so a job running does not refuse it.
fn accept_comment(state: &mut AppState, text: &str) -> bool {
    match comment_line(text, &state.session) {
        None => false,
        Some(Ok(stored)) if stored.is_empty() => {
            accept_nothing(state);
            true
        }
        Some(Ok(stored)) => {
            let id = state.session.append_comment(stored);
            state.highlight = Some(id);
            leave_author(state);
            true
        }
        Some(Err(_)) => true,
    }
}

/// What [`append_typed`] did with a line that parsed.
enum Typed {
    /// An ordinary expression: appended as a typed entry (input kept, provenance Authored) and
    /// highlighted.
    Appended,
    /// A trailing `=`: a Simplify guess job was started; the job's effects.
    Guess(Vec<Effect>),
    /// A trailing `=` refused while a job runs: the line and the Author mode
    /// are kept.
    Busy,
}

impl Typed {
    /// The outcome's effects.
    fn into_effects(self) -> Vec<Effect> {
        match self {
            Typed::Appended | Typed::Busy => Vec::new(),
            Typed::Guess(effects) => effects,
        }
    }
}

/// What a line that parsed gives before any busy check.
enum Parsed {
    /// An ordinary expression: appended as a typed entry (input kept, provenance Authored) and
    /// highlighted; the new entry's id.
    Appended(EntryId),
    /// A trailing `=`: the expression before the `=` and the whole line.
    Guess(Expr, String),
}

/// Appends `expr` as an authored entry with `input` as its input text — one undo step — and
/// highlights it; returns the entry's id (see [`AppState::append_reloaded`]).
pub(crate) fn append_authored(
    state: &mut AppState,
    expr: Expr,
    input: Option<String>,
) -> Result<EntryId, ParseErrorKind> {
    let id = state.append_reloaded(expr, input, Provenance::Authored)?;
    state.highlight = Some(id);
    Ok(id)
}

/// Parses `text` with the session's parse context and accepts it as a typed entry, without any
/// busy check: an expression is appended (input kept, provenance Authored) and highlighted; a
/// trailing `=` gives its expression and the whole line for the guess job. The error is
/// `text`'s parse error when it does not parse.
fn parse_typed(state: &mut AppState, text: &str) -> Result<Parsed, ParseError> {
    match parse_input(text, &state.session.parse_context()) {
        Ok(Input::Expr(expr)) => append_authored(state, expr, Some(text.to_string()))
            .map(Parsed::Appended)
            .map_err(|kind| ParseError {
                kind,
                span: 0..text.len(),
                hint: None,
            }),
        Ok(Input::Guess(expr)) => Ok(Parsed::Guess(expr, text.to_string())),
        Err(error) => Err(error),
    }
}

/// Starts a trailing `=`'s guess job — [`run::start_guess`] with the `algebra.simplify`
/// spec — and returns its effects; no spec, no effects. `parse_warning` is carried on the
/// job's target so the answer does not lose it.
fn guess_effects(
    state: &mut AppState,
    registry: &Registry,
    expr: Expr,
    input: String,
    parse_warning: Option<String>,
) -> Vec<Effect> {
    match registry.get(run::SIMPLIFY_ID) {
        Some(spec) => run::start_guess(state, spec, expr, input, parse_warning),
        None => Vec::new(),
    }
}

/// Parses and accepts `text` as a typed entry (see [`parse_typed`]); a trailing `=`'s guess job
/// is refused while a job already runs, with the busy message and
/// [`Typed::Busy`], so the caller keeps the line and the Author mode. `parse_warning` is
/// carried on a started guess job's target.
fn append_typed(
    state: &mut AppState,
    registry: &Registry,
    text: &str,
    parse_warning: Option<String>,
) -> Result<Typed, ParseError> {
    Ok(match parse_typed(state, text)? {
        Parsed::Appended(_) => Typed::Appended,
        Parsed::Guess(expr, input) => {
            if refuse_if_busy(state) {
                Typed::Busy
            } else {
                Typed::Guess(guess_effects(state, registry, expr, input, parse_warning))
            }
        }
    })
}

/// Accepting the author line while it edits a comment (`state.editing` is `Some(id)`):
/// replaces the comment's stored text in place through [`Session::edit_comment`], keeping the
/// highlight on the entry, and leaves the author line. Any other line is refused with an
/// `Edit comment: …` message and the line, the mode and `editing` stay — a blank line included,
/// so nothing typed is lost; a link to a missing entry changes nothing (the app underlines
/// it). When the entry is gone or stopped being a comment, the error says so and the author
/// line is left. No engine job starts and a running job does not refuse the accept.
fn accept_edit(state: &mut AppState, id: EntryId) {
    match comment_line(&state.author, &state.session) {
        Some(Ok(stored)) if !stored.is_empty() => {
            match state.session.edit_comment(id, stored) {
                Ok(()) => state.highlight = Some(id),
                Err(error) => {
                    let error = localize::edit_error(state.lang(), &error);
                    state.error(state.trf(
                        "msg-edit-comment-failed",
                        &[("error", &error)],
                        &format!("Edit comment: {error}"),
                    ));
                }
            }
            leave_author(state);
        }
        Some(Ok(_)) => state.error(state.tr(
            "msg-edit-comment-empty",
            "Edit comment: the comment is empty",
        )),
        // A link to a missing entry: the app underlines it; the line, the mode and `editing`
        // stay.
        Some(Err(_)) => {}
        None => state.error(state.tr(
            "msg-edit-comment-no-quote",
            "Edit comment: a comment starts with \"",
        )),
    }
}

/// The author line to accept as an expression: its text when it is neither an edit of a
/// comment ([`accept_edit`]) nor a comment ([`accept_comment`]) nor blank ([`author_line`]) —
/// those are handled here, leaving `None`, and start no job.
fn expression_line(state: &mut AppState) -> Option<String> {
    if let Some(id) = state.editing {
        accept_edit(state, id);
        return None;
    }
    let text = author_line(state)?;
    if accept_comment(state, &text) {
        return None;
    }
    Some(text)
}

/// The warnings for the input `text` in the session's current parse context: what
/// [`diagnose`] has, then those of [`call_warnings`], joined by `; `; `None` when there are
/// none.
/// Computed before anything is appended, which changes the parse context — the author line's
/// accept and the MCP requests' handlers both diagnose their texts this way.
pub(crate) fn parse_warning(state: &AppState, text: &str, lang: Lang) -> Option<String> {
    join_messages(parse_messages(state, text, None, lang))
}

/// The messages of [`parse_warning`], one by one, with `bound` counting as the variable of an enclosing `diff`/`int`/`lim`
/// call for the product warning — an MCP calculus tool's variable, given apart from the body.
pub(crate) fn parse_messages(
    state: &AppState,
    text: &str,
    bound: Option<&str>,
    lang: Lang,
) -> Vec<String> {
    let ctx = state.session.parse_context();
    let calls = call_warnings_in(lang, &ctx, text, bound);
    diagnose(text, &ctx)
        .iter()
        .map(|diagnostic| localize::diagnostic(lang, &diagnostic.kind))
        .chain(calls.hint)
        .chain(calls.product)
        .collect()
}

/// Whether `built` itself binds an index: a sum, product, limit or `vector` call.
fn binds_index(built: &Expr) -> bool {
    matches!(
        built,
        Expr::Node(Head::Sum | Head::Product | Head::Limit, _)
    ) || matches!(built, Expr::Node(Head::Fn(name), _) if name.as_str() == "vector")
}

/// `warning` with the index warnings of `built` appended, each message once. A tree built
/// outside the parser — a form's built node, an MCP tool's built operation — can bind a
/// variable given apart from the body, so the typed texts alone show no binder: the messages
/// are [`index_subscripts`]'s in the session's current parse context.
pub(crate) fn merge_built_warnings(
    state: &AppState,
    built: &Expr,
    warning: Option<String>,
    lang: Lang,
) -> Option<String> {
    let ctx = state.session.parse_context();
    let kinds = index_subscripts(built, ctx.user_names);
    join_messages(
        warning
            .into_iter()
            .chain(kinds.iter().map(|kind| localize::diagnostic(lang, kind))),
    )
}

/// The messages joined by `; `, leaving out one that is already in the text; `None` when there
/// is none.
pub(crate) fn join_messages(messages: impl IntoIterator<Item = String>) -> Option<String> {
    let mut all = String::new();
    for message in messages {
        if !all.contains(&message) {
            if !all.is_empty() {
                all.push_str("; ");
            }
            all.push_str(&message);
        }
    }
    (!all.is_empty()).then_some(all)
}

/// Shows the hint about the unknown calls of `text` as a status-line warning — the one warning
/// a line that does not parse still shows (see [`accept_author`], [`accept_simplify`]).
fn warn_call_hint(state: &mut AppState, text: &str) {
    let hints = call_warnings_in(state.lang(), &state.session.parse_context(), text, None).hint;
    if let Some(hint) = join_messages(hints) {
        state.warn(hint);
    }
}

/// `author.accept`: accepts the line (see [`author_line`]) — while the line edits a comment,
/// by [`accept_edit`]; otherwise a comment is taken by [`accept_comment`], and any other line
/// goes through [`append_typed`]: a parsed line is appended or guessed, then cleared and Home;
/// a line that does not parse stays, in Author mode (the author line shows the error), with
/// the call hint on the status line as a warning; a trailing `=` refused while a job runs
/// keeps the line and the Author mode. The line's parse warning is diagnosed before the
/// append: shown on the status line when no job starts, carried on the guess job's target
/// when one does.
fn accept_author(state: &mut AppState, registry: &Registry) -> Vec<Effect> {
    let Some(text) = expression_line(state) else {
        return Vec::new();
    };
    let warning = parse_warning(state, &text, state.lang());
    match append_typed(state, registry, &text, warning.clone()) {
        Ok(Typed::Busy) => Vec::new(),
        Ok(Typed::Appended) => {
            leave_author(state);
            if let Some(warning) = warning {
                state.warn(warning);
            }
            Vec::new()
        }
        Ok(Typed::Guess(effects)) => {
            leave_author(state);
            effects
        }
        Err(_) => {
            warn_call_hint(state, &text);
            Vec::new()
        }
    }
}

/// `author.accept_simplify`: accepts the line as [`accept_author`] does — an edit by
/// [`accept_edit`], a comment by [`accept_comment`], with nothing to simplify — then simplifies
/// the appended entry as `S` would; a trailing `=`'s guess job is started as it is. While a job
/// runs the whole accept is refused first — before the typed entry is appended — keeping the
/// line and the Author mode; with nothing running, a trailing `=` cannot be refused, so its
/// guess job starts at once (see [`parse_typed`]). The line's parse warning is diagnosed
/// before the append and carried on the started job's target; a line that does not parse
/// shows the call hint on the status line as a warning, as [`accept_author`] does.
fn accept_simplify(state: &mut AppState, registry: &Registry) -> Vec<Effect> {
    let Some(text) = expression_line(state) else {
        return Vec::new();
    };
    if refuse_if_busy(state) {
        return Vec::new();
    }
    let warning = parse_warning(state, &text, state.lang());
    match parse_typed(state, &text) {
        Err(_) => {
            warn_call_hint(state, &text);
            Vec::new()
        }
        Ok(Parsed::Appended(id)) => {
            leave_author(state);
            simplify_entry(state, registry, id, warning)
        }
        Ok(Parsed::Guess(expr, input)) => {
            leave_author(state);
            guess_effects(state, registry, expr, input, warning)
        }
    }
}

/// `author.cancel`: clears the line and the comment being edited, and returns to Home (see
/// [`leave_author`]) — or, when Author was entered from Select with a part selected, back to
/// Select with the selection kept.
fn cancel_author(state: &mut AppState) {
    if state.selection.is_some() {
        clear_line(state);
        state.mode = Mode::Select;
    } else {
        leave_author(state);
    }
}

/// `author.insert_entry` and `author.insert_entry_paren`: the highlighted entry's
/// expression — or its selected part when the selection is a non-root path inside it (Select
/// mode, or a form opened from Select; see [`select::target_expr`]) — as canonical text, as
/// one [`Effect::InsertText`] at the caret of the author line or the focused form field (the
/// app's text widget owns the caret). F4 wraps the text in parentheses.
/// In Author and Form the mode does not change. From Home, Select or Demo — the Edit menu's
/// `Insert entry into author line` — the command also starts the author line: Author mode, a
/// playing demo stopped first (see [`enter_base_mode`]), the selection
/// kept, so a further F3/F4 re-pastes the same part; the text is computed from the
/// selection BEFORE that. The applicability check above already refused it with
/// `Insert entry: no entry highlighted` when nothing is highlighted. Returns the stop's
/// effects followed by the [`Effect::InsertText`].
fn insert_entry(state: &mut AppState, paren: bool) -> Vec<Effect> {
    let Some(expr) = highlighted_expr_ref(state) else {
        return Vec::new();
    };
    let text = print_canonical(select::target_expr(expr, state.selection.as_ref()));
    let text = if paren { format!("({text})") } else { text };
    let mut effects = if state.mode != Mode::Author && state.mode != Mode::Form {
        // The Edit menu's item from Home, Select or Demo: start the author line with the
        // entry's text, keeping the selection.
        enter_base_mode(state, Mode::Author)
    } else {
        Vec::new()
    };
    effects.push(Effect::InsertText(text));
    effects
}

/// Simplifies the entry `id` as `S` would: the `algebra.simplify` command applied to its
/// expression with its default arguments (see [`apply_command`]); no entry or no spec, no
/// effects. `parse_warning` is the warning of the author line whose accept appended the entry,
/// carried on the job's target so the answer does not lose it.
fn simplify_entry(
    state: &mut AppState,
    registry: &Registry,
    id: EntryId,
    parse_warning: Option<String>,
) -> Vec<Effect> {
    let Some(expr) = entry_expr(state, id) else {
        return Vec::new();
    };
    let Some(spec) = registry.get(run::SIMPLIFY_ID) else {
        return Vec::new();
    };
    let args = default_args(spec, &expr);
    apply_command(state, spec, expr, Some(id), None, args, parse_warning).unwrap_or_default()
}

// ---------------------------------------------------------------- navigation

/// A navigation command (`nav.*`).
enum Nav {
    /// `nav.prev`: one entry up.
    Prev,
    /// `nav.next`: one entry down.
    Next,
    /// `nav.first`: the first entry.
    First,
    /// `nav.last`: the last entry.
    Last,
}

impl Nav {
    /// The 1-based position this command moves to, from the current position `current` (the
    /// last entry when nothing is highlighted), clamped to `1..=len`.
    fn target(self, current: usize, len: usize) -> usize {
        match self {
            Nav::Prev => current.saturating_sub(1).max(1),
            Nav::Next => (current + 1).min(len),
            Nav::First => 1,
            Nav::Last => len,
        }
    }
}

/// A navigation command: moves the highlight by 1-based position, clamped to `1..=len`; with no
/// highlight the current position is the last entry; with no entries nothing is highlighted.
/// Moving the highlight to another entry drops the link focus ([`AppState::link`]).
fn navigate(state: &mut AppState, nav: Nav) {
    let len = state.session.entries().len();
    if len == 0 {
        state.highlight = None;
        state.link = None;
        return;
    }
    let current = state.highlighted_position().unwrap_or(len);
    let target = nav.target(current, len);
    let id = state.session.by_position(target).map(|entry| entry.id);
    if id != state.highlight {
        state.link = None;
    }
    state.highlight = id;
}

/// `Action::Highlight(n)` — a click on the entry at 1-based position `n` of the entry list
/// Only in Home, Select and Plot, and only when position `n` has an
/// entry — the entry is highlighted as the arrows would, the app goes back to Home first from
/// Select (the selection cleared, as [`select::leave_if_select`]) or Plot, and the status
/// message is cleared as a navigation key does. In any other mode, or for a position with no
/// entry, nothing changes. Highlighting another entry drops the link focus, as navigation
/// does.
fn highlight_entry(state: &mut AppState, n: usize) {
    if !matches!(state.mode, Mode::Home | Mode::Select | Mode::Plot) {
        return;
    }
    if let Some(id) = state.session.by_position(n).map(|entry| entry.id) {
        highlight_id(state, id);
    }
}

/// Highlights the entry `id` — which must exist — as a click on it does: the app goes back to
/// Home (from Select the selection is cleared, see [`select::leave_if_select`]), the status
/// message is cleared, and the link focus is dropped when the highlight moves to another entry.
pub(crate) fn highlight_id(state: &mut AppState, id: EntryId) {
    select::leave_if_select(state);
    if state.highlight != Some(id) {
        state.link = None;
    }
    state.highlight = Some(id);
    state.mode = Mode::Home;
    state.message = None;
}

// ---------------------------------------------------------------- the mode helpers

/// Enters the overlay `mode` (the menu bar, the palette), remembering the current mode as the
/// one to return to unless already in it; the selection is kept.
/// When another overlay is open (the menu bar can be clicked in Help, Palette or Form mode),
/// its `return_mode` is pushed on `saved_return_modes` first, so closing this overlay restores
/// it.
pub(crate) fn enter_mode(state: &mut AppState, mode: Mode) {
    if state.mode != mode {
        state.saved_return_modes.push(state.return_mode);
        state.return_mode = state.mode;
    }
    state.mode = mode;
}

/// Leaves the current overlay mode, back to the mode it was opened from (`return_mode`),
/// restoring the enclosing overlay's own `return_mode` from `saved_return_modes` when one was
/// open; with an empty stack the `return_mode` is kept.
pub(crate) fn leave_mode(state: &mut AppState) {
    state.mode = state.return_mode;
    if let Some(outer) = state.saved_return_modes.pop() {
        state.return_mode = outer;
    }
}

/// Enters the base `mode` (Author, Select, Plot). In Demo mode a playing demo is stopped
/// first through [`demo::stop`], and its effects — a running step job's cancel — are returned;
/// in any other mode the mode is set alone.
pub(crate) fn enter_base_mode(state: &mut AppState, mode: Mode) -> Vec<Effect> {
    let effects = if state.mode == Mode::Demo {
        demo::stop(state)
    } else {
        Vec::new()
    };
    state.mode = mode;
    effects
}

/// Closes every overlay at once — the open form, the palette and the help pane — and forgets
/// the modes they would return to: `saved_return_modes` is cleared and `return_mode` becomes
/// Home. The mode itself is the caller's to set.
pub(crate) fn leave_overlays(state: &mut AppState) {
    state.form = None;
    state.palette = None;
    state.help = None;
    state.saved_return_modes.clear();
    state.return_mode = Mode::Home;
}

// ---------------------------------------------------------------- the menu items' App commands

/// `Action::SetSetting(setting)` — a value picked in a Session submenu: sets that setting in
/// the session's settings
/// through [`acas_session::Session::set_settings`], which is one undo step — unless the value
/// is already the current one ([`Setting::current`]), in which case nothing changes and no
/// undo step is recorded.
fn set_setting(state: &mut AppState, setting: Setting) {
    if setting.current(state.session.settings()) == setting {
        return;
    }
    let mut settings = state.session.settings().clone();
    setting.apply(&mut settings);
    state.commit_settings(settings);
}

/// The `session.input_mode` / `session.multiplication` / `session.domain` / `session.angles`
/// commands (Session menu, keys or palette): cycle their setting to its other value through
/// [`set_setting`] — one undo step.
fn cycle_setting(state: &mut AppState, id: &str) {
    let Some(current) = Setting::of_command(id, state.session.settings()) else {
        return;
    };
    set_setting(state, current.other());
}

/// `view.zoom_in` / `view.zoom_out` (View menu): steps the math size's zoom by `delta`,
/// clamped to
/// [`ZOOM_MIN`]..=[`ZOOM_MAX`]; not an undo step. The app maps a step to the math size.
fn zoom(state: &mut AppState, delta: i32) {
    state.zoom = (state.zoom + delta).clamp(ZOOM_MIN, ZOOM_MAX);
}

/// `view.theme`: cycles the theme
/// preference System → Light → Dark → System, says `Theme: <Name>` on the status line and
/// returns [`Effect::SavePreferences`] for the app to save and apply the preferences. Not an
/// undo step: the session, its revision and the mode do not change.
fn cycle_theme(state: &mut AppState) -> Vec<Effect> {
    state.prefs.theme = state.prefs.theme.next();
    let theme = state.prefs.theme.name();
    let shown = state.tr(&form::choice_id(theme), theme);
    state.info(state.trf(
        "msg-theme",
        &[("theme", &shown)],
        &format!("Theme: {theme}"),
    ));
    vec![Effect::SavePreferences(state.prefs.clone())]
}

/// `help.about`:
/// names the app, its version and its licence on the status line.
fn about(state: &mut AppState) {
    state.info(format!(
        "AkinoCAS {} · GPL-3.0-or-later",
        env!("CARGO_PKG_VERSION")
    ));
}

/// The [`NumberStyle`] `entry.copy_latex`, `entry.copy_mathml` and `entry.copy_starmath`
/// write numbers in: the session's output base and digits, with the window's own default
/// digits when the session does not say.
fn copy_style(state: &AppState) -> NumberStyle {
    display_style(state.session.settings(), state.prefs.default_digits())
}

/// `entry.copy_text` / `entry.copy_latex` / `entry.copy_mathml` / `entry.copy_starmath`
/// (Edit menu): the highlighted entry as one [`Effect::CopyText`] for the app to put on the
/// clipboard; the mode and the selection are kept. An expression entry prints the selected
/// part in Select mode, else the whole entry (see [`select::target_expr`]), with `print`; a
/// comment with `comment`. The applicability check above already refused the command with
/// `Copy as text: no entry highlighted` / `Copy as LaTeX: no entry highlighted` when nothing
/// is highlighted.
fn copy_entry(
    state: &AppState,
    print: impl Fn(&Expr) -> String,
    comment: Option<fn(&str, &Session) -> String>,
) -> Vec<Effect> {
    let Some(id) = state.highlight else {
        return Vec::new();
    };
    let Some(entry) = state.session.get(id) else {
        return Vec::new();
    };
    let text = match &entry.body {
        Body::Expr(expr) => print(select::target_expr(expr, state.selection.as_ref())),
        Body::Comment(stored) => match comment {
            Some(print_comment) => print_comment(stored, &state.session),
            // Copy as MathML and Copy as LibreOffice formula refuse a comment by their
            // applicability, so this never runs.
            None => return Vec::new(),
        },
    };
    vec![Effect::CopyText(text)]
}

// ---------------------------------------------------------------- delete, move, undo, redo

/// `entry.delete`: deletes the highlighted entry; the highlight moves to the entry now at its
/// position, else the new last entry, else nothing. In Select mode the app leaves Select, as
/// after undo, so the selection's path never points into another entry.
fn delete_highlighted(state: &mut AppState) {
    let Some(id) = state.highlight else {
        return;
    };
    let Some(position) = state.session.position_of(id) else {
        return;
    };
    if state.session.delete(id).is_err() {
        return;
    }
    let target = position.min(state.session.entries().len());
    state.highlight = state.session.by_position(target).map(|entry| entry.id);
    select::leave_if_select(state);
}

/// `entry.move_up` / `entry.move_down` (`up` picks which): moves the highlighted entry one
/// place up or down; the highlight stays on the entry. At an end the move is refused and
/// nothing changes.
fn move_highlighted(state: &mut AppState, up: bool) {
    let Some(id) = state.highlight else {
        return;
    };
    let Some(position) = state.session.position_of(id) else {
        return;
    };
    let target = if up { position - 1 } else { position + 1 };
    if target == 0 || target > state.session.entries().len() {
        let message = if up {
            state.tr(
                "msg-move-up-first",
                "Move entry up: already the first entry",
            )
        } else {
            state.tr(
                "msg-move-down-last",
                "Move entry down: already the last entry",
            )
        };
        state.error(message);
        return;
    }
    // The entry exists and `target` is in `1..=len`; an error leaves the order unchanged.
    let _ = state.session.move_to(id, target);
}

/// `edit.undo`/`edit.redo` (`undo` picks which): undoes or redoes the last change, saying so
/// when there is none (`Nothing to undo` / `Nothing to redo`); a highlight whose entry no
/// longer exists moves to the last entry; in Select mode the app leaves Select (mode Home,
/// selection `None`). Returns whether the session changed.
pub(crate) fn undo_redo(state: &mut AppState, undo: bool) -> bool {
    let changed = if undo {
        state.session.undo()
    } else {
        state.session.redo()
    };
    if !changed {
        let message = if undo {
            state.tr("msg-nothing-to-undo", "Nothing to undo")
        } else {
            state.tr("msg-nothing-to-redo", "Nothing to redo")
        };
        state.info(message);
    }
    repair_highlight(state);
    select::leave_if_select(state);
    changed
}

/// Moves a highlight whose entry does not exist to the last entry (`None` when there are no
/// entries).
fn repair_highlight(state: &mut AppState) {
    if state
        .highlight
        .is_some_and(|id| state.session.get(id).is_none())
    {
        state.highlight = state.session.entries().last().map(|entry| entry.id);
    }
}

// ---------------------------------------------------------------- re-evaluate

/// The message `entry.reevaluate` sets when a command's input entry is gone.
const REEVALUATE_GONE: &str = "Reevaluate: the input entry is gone";

/// `entry.reevaluate`: appends a new entry and never changes one. A typed entry
/// is accepted again from its input with the session's current parse context (see
/// [`reevaluate_authored`]); a command's entry runs the same command again, replaying its
/// recorded arguments, on its source entry's current expression, on the same selected part when
/// the provenance records one (see [`reevaluate_command`]).
fn reevaluate(state: &mut AppState, registry: &Registry) -> Vec<Effect> {
    let Some(id) = state.highlight else {
        return Vec::new();
    };
    let Some(entry) = state.session.get(id) else {
        return Vec::new();
    };
    match &entry.provenance {
        Provenance::Authored => match entry.input.clone() {
            Some(input) => reevaluate_authored(state, registry, &input),
            None => Vec::new(),
        },
        Provenance::Command {
            command,
            inputs,
            selection,
            args,
            ..
        } => {
            let command = command.clone();
            let source = inputs.first().copied();
            let selection = selection.clone();
            let args = args.clone();
            reevaluate_command(state, registry, &command, source, selection, args)
        }
    }
}

/// `entry.reevaluate` of a typed entry: accepts its `input` again as a typed entry (see
/// [`append_typed`]) with the session's current parse context (new definitions apply) —
/// appended with the same input and highlighted; a trailing `=` starts a guess job as
/// `author.accept` does. A parse error sets `Reevaluate: <error>`.
fn reevaluate_authored(state: &mut AppState, registry: &Registry, input: &str) -> Vec<Effect> {
    match append_typed(state, registry, input, None) {
        Ok(typed) => typed.into_effects(),
        Err(error) => {
            let error = localize::parse_error(state.lang(), &error);
            state.error(state.trf(
                "msg-reevaluate-failed",
                &[("error", &error)],
                &format!("Reevaluate: {error}"),
            ));
            Vec::new()
        }
    }
}

/// `entry.reevaluate` of a command's entry: runs the command `command` again without a form,
/// replaying the arguments recorded in its provenance exactly as the form
/// recorded them — an engine command starts a job, a building command appends at once. With a
/// source entry (`source`), the command runs on the source's current expression, on the same
/// selected part when the provenance records one (`selection`), and the result is recorded with
/// the same selection (a Rewrite puts it back at `path`); when the part is not in the
/// source expression, sets `<Name>(#n'): the part is gone` and appends nothing. When the source
/// entry is gone or has no expression, sets [`REEVALUATE_GONE`]. With no source entry, the
/// command ran on a typed expression in a form's expression field: when the recorded `args`
/// hold it as `target`, the command runs on that expression
/// again with no source, so the new entry reads `Name(typed)` as well; otherwise the input is
/// gone ([`REEVALUATE_GONE`]). A command that is not a registered command (an MCP tool's name
/// recorded as the provenance `command`) is refused with
/// `Reevaluate: <command> cannot be re-run`, the highlight unchanged.
fn reevaluate_command(
    state: &mut AppState,
    registry: &Registry,
    command: &str,
    source: Option<EntryId>,
    selection: Option<Path>,
    args: BTreeMap<String, ArgValue>,
) -> Vec<Effect> {
    let Some(spec) = registry.get(command) else {
        state.error(state.trf(
            "msg-reevaluate-cannot",
            &[("command", command)],
            &format!("Reevaluate: {command} cannot be re-run"),
        ));
        return Vec::new();
    };
    let Some(source) = source else {
        return match args.get("target") {
            Some(ArgValue::Expr(expr)) => {
                let expr = expr.clone();
                apply_command(state, spec, expr, None, None, args, None).unwrap_or_default()
            }
            _ => {
                state.error(state.tr("msg-reevaluate-gone", REEVALUATE_GONE));
                Vec::new()
            }
        };
    };
    let Some(expr) = entry_expr(state, source) else {
        state.error(state.tr("msg-reevaluate-gone", REEVALUATE_GONE));
        return Vec::new();
    };
    if let Some(path) = &selection
        && expr.get(path).is_none()
    {
        let name = registry.display_name(command);
        let gone = state.tr("msg-part-gone", "the part is gone");
        state.error(run::error_message(
            state,
            name,
            Some(source),
            selection.as_ref(),
            gone.as_str(),
        ));
        return Vec::new();
    }
    let (target, selection) = select::command_target(&expr, selection.as_ref());
    state.highlight = Some(source);
    apply_command(state, spec, target, Some(source), selection, args, None).unwrap_or_default()
}

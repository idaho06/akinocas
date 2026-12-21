//! What the UI (or the effect runtime) tells `update()`.

use std::path::PathBuf;

use acas_engine::EngineResponse;
use acas_session::EntryId;

use crate::files::FilePurpose;

use crate::effect::JobId;
use crate::menu::Setting;
use crate::spec::CommandId;

/// One input to [`crate::update()`].
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// Run a command: an App command runs at once; a math command opens its form, which
    /// `form.submit` then runs with the form's values.
    Run(CommandId),
    /// A click on the entry at position `n` (1-based) of the entry list: it is highlighted, as
    /// the arrows would; from Select or Plot the app goes back to Home first. Ignored in the
    /// other modes and for a position with no entry.
    Highlight(usize),
    /// A click on a link of a comment: follows the link to its entry — the entry is
    /// highlighted if it exists, and the status line says the entry was deleted otherwise.
    /// A mouse action, handled like [`Action::Highlight`]: no applicability check and no mode
    /// gating beyond that click's.
    FollowLink(EntryId),
    /// A demo picked in the Help ▸ Demos submenu: starts the demo with this id in the current
    /// session. Refused while an engine job runs or a demo is already playing; an unknown id
    /// sets an error.
    DemoStart(String),
    /// A topic picked in the Library menu: appends the definitions of the topic with this id
    /// to the session, as one undo step. An unknown id or a name that means something else in
    /// the session sets an error and adds nothing.
    LibraryLoad(String),
    /// Set one of the session's settings to a value picked in a Session submenu: one undo
    /// step, unless the value is already the current one.
    SetSetting(Setting),
    /// Edit the text of the field `usize` of the open form: a choice field picks
    /// the option whose letter the text is, any other field takes the text; the field's error
    /// is cleared. A no-op without an open form.
    FormEdit(usize, String),
    /// A click on the open form's field `index`: it becomes the
    /// focused field.
    FormFocus(usize),
    /// `←`/`→` in the open form's choice field `index`: the option
    /// `step` (−1 or +1) places on, wrapping around, keeping the focus.
    FormStep(usize, i32),
    /// Edit the command palette's query: the open palette's text field was edited to `String` —
    /// its query becomes the text and the first row is chosen again. A no-op without an open
    /// palette.
    PaletteEdit(String),
    /// A click on the menu bar: opens the menu bar from Home, Select or Plot, as
    /// `menu.open` does. A mouse action, like the plot pane's, so it is not gated by mode;
    /// `menu.open` (`F10`) is a command and runs only in Home and Select.
    OpenMenu,
    /// An engine job finished.
    EngineDone(JobId, EngineResponse),
    /// An engine job could not run because there is no engine (the worker could not start);
    /// the text says why.
    EngineUnavailable(JobId, String),
    /// The plot pane was drawn at this size in pixels: the
    /// cross moves one pixel of it.
    PlotResized {
        /// The pane's width in pixels.
        width: u32,
        /// The pane's height in pixels.
        height: u32,
    },
    /// A drag in the plot pane: the view moves by `(dx, dy)` in data units.
    PlotPan {
        /// The horizontal shift.
        dx: f64,
        /// The vertical shift.
        dy: f64,
    },
    /// A wheel step in the plot pane: both ranges scale by `factor` around the point `(x, y)`
    /// (in data units), which stays where it is.
    PlotZoomAt {
        /// The fixed point's x.
        x: f64,
        /// The fixed point's y.
        y: f64,
        /// The scale of the ranges: below 1 zooms in.
        factor: f64,
    },
    /// A click in the plot pane: the cross goes to `(x, y)` and the app enters Plot mode.
    PlotSetCross {
        /// The cross's x.
        x: f64,
        /// The cross's y.
        y: f64,
    },
    /// The file dialog's answer to [`crate::Effect::ChooseFile`]: the chosen path, or `None`
    /// when it was cancelled.
    FileChosen(FilePurpose, Option<PathBuf>),
    /// [`crate::Effect::WriteFile`] succeeded.
    FileWritten(FilePurpose, PathBuf),
    /// [`crate::Effect::ReadFile`] succeeded: the path and the file's text.
    FileRead(PathBuf, String),
    /// Writing or reading `path` failed: the purpose, the path and the error's message.
    FileFailed(FilePurpose, PathBuf, String),
    /// The window's close button was pressed: handled as `app.quit`.
    CloseRequested,
    /// A status-line message from the app's runtime: a
    /// failed write of the recent list or the preferences, a font issue, `Copied the plot`.
    /// Sets the message; changes nothing else.
    Notice(crate::MessageKind, String),
    /// The author line's text field was edited to `String`, as
    /// [`Action::PaletteEdit`] is for the palette: in Author mode the author text becomes it;
    /// a no-op in any other mode.
    AuthorEdit(String),
    /// A request from the MCP server (`akinocas --mcp` with a window): applied by
    /// `crate::mcp::apply`, which answers on the request's reply channel.
    Mcp(crate::mcp::McpRequest),
}

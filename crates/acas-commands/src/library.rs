//! The library catalog: ready-made definitions by topic, decoded from versioned TOML sources
//! embedded at compile time and validated, so that every topic the app offers is well formed.
//!
//! One source decodes to one topic, and the source file is named after the topic's id; ids are
//! unique across the catalog and titles are unique within an area. A source carries
//! `format = 1`, a non-empty id, area, title and description, and at least one entry. An entry
//! is either a comment — a non-empty line that takes no other key — or a definition or
//! declaration whose text is canonical: it parses with [`parse_canonical`] and prints back
//! exactly as written. A definition's target is a name (a constant) or a call whose arguments
//! are all names (a function); a declaration's first child is the declared name. Examples and
//! expected results stay as text: they use the topic's names and are shown as written.
//! `example` and `expected` come together, as do `degree_example` and `degree_expected`;
//! `approximate = true` needs an `example`, and a function definition needs one, where
//! constants and declarations need none.
//!
//! The name rules keep a topic self-contained and its names recognizable, checked on the value
//! (the right side) of each definition: every variable bound anywhere inside it is a parameter
//! or ends in `_`, every free variable is a parameter, an arbitrary constant (`@1`) or a name
//! the same topic defines or declares, and every call names a function definition of the same topic. A defined name has
//! at least three letters or contains `_`, and contains at most one `_`; declarations are
//! exempt. No name is defined or declared twice in a topic, and two topics that share a name
//! carry the same expression for it.
//!
//! Conventions for topic authors:
//! - Put a value in for a variable with `iterate(u, x, a, 1)`, not `lim(u, x, a)`: a limit can
//!   give a piecewise result and cannot be approximated inside a sum.
//! - Add up a list with `v . vector(1, k_, 1, dimension(v))`; `sum(element(v, k_), ...)` does
//!   not evaluate.
//! - An angle that a formula makes itself carries its unit, such as `180*deg/n` or
//!   `omega*t*rad`, so that both angle units work.
//! - Write constants as `5.670*10^-8`, not `5.670e-8`, which is shown with all its zeros.
//! - A definition cannot call itself.

use acas_i18n::Lang;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use acas_expr::lexer::is_arbitrary_constant;
use acas_expr::parser::ParseContext;
use acas_expr::{
    Expr, Head, Name, free_variables, parse_canonical, print_canonical, product_calls,
    unknown_calls,
};
use acas_session::{Body, EntryId, Session};
use serde::Deserialize;

use crate::localize;
use crate::state::AppState;
use crate::{files, select};

/// The embedded topic sources, one per topic, in catalog order; each file is named after its
/// topic's id.
const SOURCES: &[&str] = &[
    include_str!("../library/lines.toml"),
    include_str!("../library/triangles.toml"),
    include_str!("../library/conics.toml"),
    include_str!("../library/solids.toml"),
    include_str!("../library/curves.toml"),
    include_str!("../library/tangents.toml"),
    include_str!("../library/integrals.toml"),
    include_str!("../library/numerical.toml"),
    include_str!("../library/transforms.toml"),
    include_str!("../library/ode_first.toml"),
    include_str!("../library/ode_second.toml"),
    include_str!("../library/ode_numeric.toml"),
    include_str!("../library/vectors.toml"),
    include_str!("../library/vector_calculus.toml"),
    include_str!("../library/descriptive.toml"),
    include_str!("../library/regression.toml"),
    include_str!("../library/discrete.toml"),
    include_str!("../library/continuous.toml"),
    include_str!("../library/constants.toml"),
    include_str!("../library/mechanics.toml"),
    include_str!("../library/waves.toml"),
    include_str!("../library/optics.toml"),
    include_str!("../library/electricity.toml"),
    include_str!("../library/thermal.toml"),
    include_str!("../library/modern.toml"),
    include_str!("../library/units.toml"),
    include_str!("../library/finance.toml"),
    include_str!("../library/sequences.toml"),
    include_str!("../library/polynomials.toml"),
    include_str!("../library/special.toml"),
    include_str!("../library/complex.toml"),
];

/// The only source format the decoder accepts.
const FORMAT: i64 = 1;

/// The decoded, validated library catalog.
#[derive(Clone, Debug, PartialEq)]
pub struct Library {
    topics: Vec<Topic>,
}

/// One topic of the catalog: a named group of ready-made definitions in one area.
#[derive(Clone, Debug, PartialEq)]
pub struct Topic {
    /// The stable id, also the source file's name.
    pub id: String,
    /// The area the topic belongs to; titles are unique within an area.
    pub area: String,
    /// The title the catalog shows.
    pub title: String,
    /// The one-line description of the topic.
    pub description: String,
    /// The items, in source order.
    pub items: Vec<Item>,
}

/// One item of a topic: a comment line, or a definition or declaration with its documentation
/// and optional example data.
#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    /// A comment, shown as written.
    Comment(String),
    /// A definition or declaration, with the text that runs and shows it.
    Entry {
        /// The parsed canonical expression: a definition or a declaration.
        expr: Expr,
        /// The explanation shown with the entry.
        doc: String,
        /// The example input, as written.
        example: Option<String>,
        /// Whether the example runs under Approximate rather than Simplify.
        approximate: bool,
        /// The expected result of the example, as written.
        expected: Option<String>,
        /// The example run in degree mode, as written.
        degree_example: Option<String>,
        /// The expected result of the degree example, as written.
        degree_expected: Option<String>,
        /// The input plotted as a curve, as written.
        plot: Option<String>,
    },
}

impl Library {
    /// The embedded catalog, decoded and validated once.
    pub fn embedded() -> Result<&'static Self, String> {
        static CACHED: OnceLock<Result<Library, String>> = OnceLock::new();
        CACHED
            .get_or_init(|| Self::decode(SOURCES))
            .as_ref()
            .map_err(Clone::clone)
    }

    /// The catalog decoded from `sources`, one topic per source, in source order.
    pub fn decode(sources: &[&str]) -> Result<Self, String> {
        let mut topics: Vec<Topic> = Vec::with_capacity(sources.len());
        for (index, source) in sources.iter().enumerate() {
            let topic = decode_topic(source, index + 1, &topics)?;
            topics.push(topic);
        }
        Ok(Self { topics })
    }

    /// The topics, in source order.
    pub fn topics(&self) -> &[Topic] {
        &self.topics
    }

    /// The distinct areas, in order of first appearance.
    pub fn areas(&self) -> Vec<&str> {
        let mut areas: Vec<&str> = Vec::new();
        for topic in &self.topics {
            if !areas.contains(&topic.area.as_str()) {
                areas.push(&topic.area);
            }
        }
        areas
    }

    /// The topic with `id`, when the catalog holds one.
    pub fn topic(&self, id: &str) -> Option<&Topic> {
        self.topics.iter().find(|topic| topic.id == id)
    }
}

impl Topic {
    /// The topic in `lang`: its title, description, comments and each definition's sentence.
    /// The area, which names the topic's menu, and what runs stay.
    #[must_use]
    pub fn localized(&self, lang: Lang) -> Topic {
        let mut topic = self.clone();
        if lang == Lang::En {
            return topic;
        }
        let translate = |english: &mut String| {
            *english = acas_i18n::text_or(lang, &acas_i18n::prose_id("library", english), english);
        };
        topic.title = title_in(lang, self);
        translate(&mut topic.description);
        for item in &mut topic.items {
            match item {
                Item::Comment(text) => translate(text),
                Item::Entry { doc, .. } => translate(doc),
            }
        }
        topic
    }
}

impl Item {
    /// The name a definition or declaration introduces; `None` for a comment.
    pub(crate) fn name(&self) -> Option<&str> {
        match self {
            Item::Entry { expr, .. } => classification(expr).map(|entry| entry.name.as_str()),
            Item::Comment(_) => None,
        }
    }

    /// "heron(a, b, c)" for a function, "G_N" for a constant, the declared name for a
    /// declaration; None for a comment.
    pub fn signature(&self) -> Option<String> {
        match self {
            Item::Entry {
                expr: Expr::Node(_, children),
                ..
            } => children.first().map(print_canonical),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------- loading

/// What loading a topic did, definition by definition; comments are not listed.
#[derive(Clone, Debug, PartialEq)]
pub struct Loaded<'t> {
    /// The definitions and declarations appended, each with its new entry.
    pub added: Vec<(EntryId, &'t Item)>,
    /// Those the session already holds as the topic writes them.
    pub present: Vec<&'t Item>,
}

/// Appends `topic` to the session as ONE undo step: a header comment with its title, then its
/// comments and definitions in order, and highlights the header. A definition the session
/// already holds is skipped, and when it holds them all nothing is added. A name that the
/// session defines or declares differently adds nothing and is the error, citing the entry.
/// Loading is allowed while an engine job runs, as typing is.
pub fn load<'t>(state: &mut AppState, topic: &'t Topic) -> Result<Loaded<'t>, String> {
    load_in(state, topic, Lang::En)
}

/// [`load`] with its error in `lang`.
fn load_in<'t>(state: &mut AppState, topic: &'t Topic, lang: Lang) -> Result<Loaded<'t>, String> {
    let mut bodies = vec![Body::Comment(format!("## {}", topic.title))];
    let mut fresh = Vec::new();
    let mut present = Vec::new();
    for item in &topic.items {
        match item {
            Item::Comment(text) => bodies.push(Body::Comment(text.clone())),
            Item::Entry { expr, .. } => {
                if holds(&state.session, expr)
                    .map_err(|clash| clash.message(lang, &title_in(lang, topic)))?
                {
                    present.push(item);
                } else {
                    fresh.push((bodies.len(), item));
                    bodies.push(Body::Expr(expr.clone()));
                }
            }
        }
    }
    if fresh.is_empty() {
        return Ok(Loaded {
            added: Vec::new(),
            present,
        });
    }
    select::leave_if_select(state);
    // The entries build on the open session, which an answer to the question about an
    // unreadable file would replace.
    files::drop_question(state);
    let ids = state.session.append_all(bodies);
    state.highlight = ids.first().copied();
    let added = fresh
        .into_iter()
        .map(|(index, item)| (ids[index], item))
        .collect();
    Ok(Loaded { added, present })
}

/// Whether the session already holds the definition or declaration `expr` — `false` when its
/// name is free. A name that means something else is the error.
fn holds(session: &Session, expr: &Expr) -> Result<bool, Clash> {
    let Some(entry) = classification(expr) else {
        return Ok(false);
    };
    let name = entry.name.as_str();
    let entries = session.entries();
    let (declared, position) = if let Some(definition) = session.definitions().get(name) {
        if matches!(
            expr,
            Expr::Node(Head::Define, sides)
                if sides[0] == definition.target && sides[1] == definition.value
        ) {
            return Ok(true);
        }
        (false, session.position_of(definition.id))
    } else {
        match session.declaration_expr(name) {
            None => return Ok(false),
            Some(declared) if declared == expr => return Ok(true),
            Some(declared) => {
                let index = entries.iter().rposition(|e| e.expr() == Some(declared));
                (true, index.map(|index| index + 1))
            }
        }
    };
    Err(Clash {
        name: name.to_owned(),
        declared,
        position,
    })
}

/// A name the session already uses for something else.
struct Clash {
    name: String,
    /// Whether the session declares the name, and does not define it.
    declared: bool,
    /// The position of the entry that does, when the session holds one.
    position: Option<usize>,
}

impl Clash {
    /// `Geometry: heron is already defined in #4; delete that entry first`.
    fn message(&self, lang: Lang, title: &str) -> String {
        let (verb, id) = if self.declared {
            ("declared", "msg-already-declared")
        } else {
            ("defined", "msg-already-defined")
        };
        let at = self.position.map_or_else(String::new, |n| {
            let entry = format!("#{n}");
            acas_i18n::format_or(
                lang,
                "msg-in-entry",
                &[("entry", &entry)],
                &format!(" in {entry}"),
            )
        });
        let name = &self.name;
        acas_i18n::format_or(
            lang,
            id,
            &[("title", title), ("name", name), ("at", &at)],
            &format!("{title}: {name} is already {verb}{at}; delete that entry first"),
        )
    }
}

/// The area's name in `lang`: the one its menu shows.
pub(crate) fn area_in(lang: Lang, area: &str) -> String {
    let id = format!("menu-area-{}", area.to_lowercase().replace(' ', "-"));
    acas_i18n::text_or(lang, &id, area)
}

/// The topic's title in `lang`: the one its menu row shows.
fn title_in(lang: Lang, topic: &Topic) -> String {
    acas_i18n::text_or(lang, &format!("menu-library-{}", topic.id), &topic.title)
}

/// A pick in the Library menu: [`load`]s the embedded topic `id` and says what happened.
pub(crate) fn pick(state: &mut AppState, id: &str) {
    let library = match Library::embedded() {
        Ok(library) => library,
        Err(error) => return state.error(error),
    };
    let Some(topic) = library.topic(id) else {
        return state.error(state.trf(
            "msg-unknown-topic",
            &[("id", id)],
            &format!("unknown library topic {id}"),
        ));
    };
    let lang = state.lang();
    let topic = topic.localized(lang);
    match load_in(state, &topic, lang) {
        Ok(loaded) => state.info(summary(lang, &topic.title, &loaded)),
        Err(error) => state.error(error),
    }
}

/// The status message of a load: `Mechanics: 15 definitions added, 1 already in the session`.
fn summary(lang: Lang, title: &str, loaded: &Loaded) -> String {
    let added = loaded.added.len();
    let args = [("title", title)];
    if added == 0 {
        return acas_i18n::format_or(
            lang,
            "msg-library-present",
            &args,
            &format!("{title}: already in the session"),
        );
    }
    let plural = if added == 1 { "" } else { "s" };
    let mut text = acas_i18n::format_count_or(
        lang,
        "msg-library-added",
        added,
        &args,
        &format!("{title}: {added} definition{plural} added"),
    );
    let present = loaded.present.len();
    if present > 0 {
        text += &acas_i18n::format_count_or(
            lang,
            "msg-library-also-present",
            present,
            &[],
            &format!(", {present} already in the session"),
        );
    }
    text
}

// ---------------------------------------------------------------- decoding

/// One topic source as authored: a single `[library]` table.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Source {
    library: TopicTable,
}

/// The `[library]` table: the metadata and the entries, as authored. The fields a topic cannot
/// lack are required, so a missing one fails the TOML decode itself; `entries` defaults to
/// empty so the validation reports a topic without entries.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TopicTable {
    format: i64,
    id: String,
    area: String,
    title: String,
    description: String,
    #[serde(default)]
    entries: Vec<ItemTable>,
}

/// One `[[library.entries]]` table, as authored. Every field is optional so the validation
/// reports what is missing or out of place; unknown keys fail the TOML decode itself.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ItemTable {
    comment: Option<String>,
    entry: Option<String>,
    doc: Option<String>,
    example: Option<String>,
    approximate: Option<bool>,
    expected: Option<String>,
    degree_example: Option<String>,
    degree_expected: Option<String>,
    plot: Option<String>,
}

/// One source decoded and validated into a topic. `position` is the source's 1-based place in
/// the catalog — an empty id is cited by position, having no name — and `existing` holds the
/// topics decoded before it, whose ids and titles the new topic must not repeat and whose
/// shared names it must agree with.
fn decode_topic(source: &str, position: usize, existing: &[Topic]) -> Result<Topic, String> {
    let TopicTable {
        format,
        id,
        area,
        title,
        description,
        entries,
    } = toml::from_str::<Source>(source)
        .map_err(|error| format!("invalid library source: {error}"))?
        .library;
    if format != FORMAT {
        return Err(format!("topic \"{id}\": unsupported format {format}"));
    }
    if id.is_empty() {
        return Err(format!("topic #{position}: empty id"));
    }
    if existing.iter().any(|topic| topic.id == id) {
        return Err(format!("duplicate topic id \"{id}\""));
    }
    if area.is_empty() {
        return Err(format!("topic \"{id}\": empty area"));
    }
    if title.is_empty() {
        return Err(format!("topic \"{id}\": empty title"));
    }
    if existing
        .iter()
        .any(|topic| topic.area == area && topic.title == title)
    {
        return Err(format!(
            "topic \"{id}\": the title \"{title}\" is already used in area \"{area}\""
        ));
    }
    if description.is_empty() {
        return Err(format!("topic \"{id}\": empty description"));
    }
    if entries.is_empty() {
        return Err(format!("topic \"{id}\": no entries"));
    }
    let items = entries
        .into_iter()
        .enumerate()
        .map(|(index, raw)| decode_item(&id, index + 1, raw))
        .collect::<Result<Vec<_>, _>>()?;
    check_names(&id, &items)?;
    check_shared(&id, &items, existing)?;
    Ok(Topic {
        id,
        area,
        title,
        description,
        items,
    })
}

/// One item table decoded and validated; `topic_id` and the 1-based `number` cite the item in
/// every error message. An item takes exactly one of `comment` and `entry`.
fn decode_item(topic_id: &str, number: usize, mut raw: ItemTable) -> Result<Item, String> {
    let prefix = format!("topic \"{topic_id}\" item {number}");
    match (raw.comment.take(), raw.entry.take()) {
        (Some(comment), None) => decode_comment(&prefix, comment, &raw),
        (None, Some(text)) => decode_entry(&prefix, &text, raw),
        _ => Err(format!(
            "{prefix}: an item takes exactly one of comment and entry"
        )),
    }
}

/// One comment validated: non-empty, and `rest` holds no other key.
fn decode_comment(prefix: &str, comment: String, rest: &ItemTable) -> Result<Item, String> {
    if comment.is_empty() {
        return Err(format!("{prefix}: empty comment"));
    }
    let extra = [
        ("doc", rest.doc.is_some()),
        ("example", rest.example.is_some()),
        ("approximate", rest.approximate.is_some()),
        ("expected", rest.expected.is_some()),
        ("degree_example", rest.degree_example.is_some()),
        ("degree_expected", rest.degree_expected.is_some()),
        ("plot", rest.plot.is_some()),
    ];
    match extra.iter().find(|(_, set)| *set) {
        Some((field, _)) => Err(format!("{prefix}: a comment takes no {field}")),
        None => Ok(Item::Comment(comment)),
    }
}

/// One entry validated; every error cites the entry's text. The text is canonical and a
/// definition or a declaration, the results come in pairs, and an approximation or a function
/// definition needs an example.
fn decode_entry(prefix: &str, text: &str, raw: ItemTable) -> Result<Item, String> {
    let fail = |what: String| format!("{prefix}: entry \"{text}\" {what}");
    let Some(doc) = raw.doc.filter(|doc| !doc.is_empty()) else {
        return Err(fail("has no doc".to_string()));
    };
    let expr = parse_canonical(text).map_err(|error| fail(format!("does not parse: {error}")))?;
    let printed = print_canonical(&expr);
    if printed != text {
        return Err(fail(format!(
            "is not canonical text; it prints as \"{printed}\""
        )));
    }
    let Some(classified) = classification(&expr) else {
        return Err(fail("is not a definition or a declaration".to_string()));
    };
    for (example_key, example, expected_key, expected) in [
        ("example", &raw.example, "expected", &raw.expected),
        (
            "degree_example",
            &raw.degree_example,
            "degree_expected",
            &raw.degree_expected,
        ),
    ] {
        match (example, expected) {
            (Some(_), None) => {
                return Err(fail(format!("has {example_key} without {expected_key}")));
            }
            (None, Some(_)) => {
                return Err(fail(format!("has {expected_key} without {example_key}")));
            }
            (_, Some(expected)) => {
                parse_canonical(expected).map_err(|error| {
                    fail(format!("has {expected_key} that does not parse: {error}"))
                })?;
            }
            (None, None) => {}
        }
    }
    let approximate = raw.approximate.unwrap_or(false);
    if raw.example.is_none() && (approximate || classified.function) {
        let why = if approximate {
            "is approximate"
        } else {
            "is a function"
        };
        return Err(fail(format!("{why} and needs an example")));
    }
    Ok(Item::Entry {
        expr,
        doc,
        example: raw.example,
        approximate,
        expected: raw.expected,
        degree_example: raw.degree_example,
        degree_expected: raw.degree_expected,
        plot: raw.plot,
    })
}

// ---------------------------------------------------------------- the name rules

/// What an entry expression defines, borrowed from it: the name, the parameters (none for a
/// constant or a declaration), the value (none for a declaration) and whether the target is a
/// call. `None` for any other shape, which the decoder refuses.
fn classification(expr: &Expr) -> Option<Classification<'_>> {
    match expr {
        Expr::Node(Head::Define, children) => {
            let [target, value] = children.as_slice() else {
                return None;
            };
            match target {
                Expr::Sym(name) => Some(Classification {
                    name,
                    params: Vec::new(),
                    value: Some(value),
                    function: false,
                }),
                Expr::Node(Head::Call(name), args) => {
                    let params = args
                        .iter()
                        .map(|arg| match arg {
                            Expr::Sym(param) => Some(param),
                            _ => None,
                        })
                        .collect::<Option<Vec<_>>>()?;
                    Some(Classification {
                        name,
                        params,
                        value: Some(value),
                        function: true,
                    })
                }
                _ => None,
            }
        }
        _ => expr.declaration().map(|(name, _, _)| Classification {
            name,
            params: Vec::new(),
            value: None,
            function: false,
        }),
    }
}

/// What an entry expression defines, borrowed from it.
struct Classification<'a> {
    /// The defined or declared name.
    name: &'a Name,
    /// The parameters of a function definition; empty for a constant or a declaration.
    params: Vec<&'a Name>,
    /// The right side of a definition; `None` for a declaration, which has no value to check.
    value: Option<&'a Expr>,
    /// Whether the target is a call, so the definition is a function's.
    function: bool,
}

/// The name rules over one topic's items, in item order: no name is defined or declared twice,
/// a defined name leaves the letters to the student (declarations are exempt), and on each
/// definition's value every bound variable is a parameter or ends in `_`, every free variable
/// is a parameter or a name of the topic, and every call names a function of the topic — a
/// function does not call itself. The topic's names are collected first, so a value may use a
/// name defined later in the topic.
fn check_names(id: &str, items: &[Item]) -> Result<(), String> {
    let entries: Vec<Classification> = items
        .iter()
        .filter_map(|item| match item {
            Item::Entry { expr, .. } => classification(expr),
            Item::Comment(_) => None,
        })
        .collect();
    let names: BTreeSet<&str> = entries.iter().map(|entry| entry.name.as_str()).collect();
    let functions: BTreeSet<&str> = entries
        .iter()
        .filter(|entry| entry.function)
        .map(|entry| entry.name.as_str())
        .collect();
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    for entry in &entries {
        let name = entry.name.as_str();
        if !seen.insert(name) {
            return Err(format!(
                "topic \"{id}\": the name \"{name}\" is defined or declared more than once"
            ));
        }
        let Some(value) = entry.value else {
            // A declaration has no value; its name is exempt from the shape rule.
            continue;
        };
        if name.matches('_').count() > 1 {
            return Err(format!(
                "topic \"{id}\": the defined name \"{name}\" contains more than one _"
            ));
        }
        let letters = name.chars().filter(|c| c.is_alphabetic()).count();
        if letters < 3 && !name.contains('_') {
            return Err(format!(
                "topic \"{id}\": the defined name \"{name}\" has fewer than three letters and no _"
            ));
        }
        let (bound, calls) = bound_and_calls(value);
        for variable in bound {
            let variable = variable.as_str();
            if !entry.params.iter().any(|param| param.as_str() == variable)
                && !variable.ends_with('_')
            {
                return Err(format!(
                    "topic \"{id}\": in the definition of \"{name}\", the bound variable \"{variable}\" is not a parameter and does not end in _"
                ));
            }
        }
        for variable in free_variables(value) {
            let variable = variable.as_str();
            if !entry.params.iter().any(|param| param.as_str() == variable)
                && !names.contains(variable)
                && !is_arbitrary_constant(variable)
            {
                return Err(format!(
                    "topic \"{id}\": in the definition of \"{name}\", the free variable \"{variable}\" is not a parameter or a name of the topic"
                ));
            }
        }
        for call in calls {
            let call = call.as_str();
            if entry.function && call == name {
                return Err(format!(
                    "topic \"{id}\": the definition of \"{name}\" calls itself"
                ));
            }
            if !functions.contains(call) {
                return Err(format!(
                    "topic \"{id}\": in the definition of \"{name}\", the call \"{call}\" names no function of the topic"
                ));
            }
        }
    }
    Ok(())
}

/// The variables every node of `value` binds, and the name of every call in it. Free variables
/// are not collected here: [`free_variables`] respects the binders, and call names are heads,
/// not symbols, so the walk finds them itself.
fn bound_and_calls(value: &Expr) -> (Vec<&Name>, Vec<&Name>) {
    let mut bound = Vec::new();
    let mut calls = Vec::new();
    let mut stack = vec![value];
    while let Some(node) = stack.pop() {
        bound.extend(node.bound_variables());
        if let Expr::Node(head, children) = node {
            if let Head::Call(name) = head {
                calls.push(name);
            }
            stack.extend(children.iter());
        }
    }
    (bound, calls)
}

/// The names a topic's entries define or declare, each with its whole expression.
fn named_entries(items: &[Item]) -> BTreeMap<&Name, &Expr> {
    items
        .iter()
        .filter_map(|item| match item {
            Item::Entry { expr, .. } => classification(expr).map(|entry| (entry.name, expr)),
            Item::Comment(_) => None,
        })
        .collect()
}

/// The shared-name rule against the topics decoded before: a name two topics share carries the
/// same expression in both, so a student meets one meaning per name.
fn check_shared(id: &str, items: &[Item], existing: &[Topic]) -> Result<(), String> {
    let mine = named_entries(items);
    for topic in existing {
        for (name, expr) in named_entries(&topic.items) {
            if let Some(own) = mine.get(name)
                && *own != expr
            {
                return Err(format!(
                    "topic \"{id}\": the name \"{}\" is defined differently in topic \"{}\"",
                    name.as_str(),
                    topic.id
                ));
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- the call hint

/// The map from each function name the catalog defines to the topics that define it, in
/// catalog order; computed once from the embedded catalog.
fn function_topics() -> &'static BTreeMap<String, Vec<&'static Topic>> {
    static CACHED: OnceLock<BTreeMap<String, Vec<&'static Topic>>> = OnceLock::new();
    CACHED.get_or_init(|| {
        let mut map: BTreeMap<String, Vec<&'static Topic>> = BTreeMap::new();
        if let Ok(library) = Library::embedded() {
            for topic in library.topics() {
                for item in &topic.items {
                    let Item::Entry { expr, .. } = item else {
                        continue;
                    };
                    let Some(entry) = classification(expr) else {
                        continue;
                    };
                    if entry.function {
                        map.entry(entry.name.as_str().to_string())
                            .or_default()
                            .push(topic);
                    }
                }
            }
        }
        map
    })
}

/// Names that are no library function themselves but stand for the library functions a
/// student likely means, each name with the several functions it stands for, every one
/// defined by a topic of the catalog. A call of an alias gets the hint of those functions
/// instead of a product or definition warning.
const ALIASES: &[(&str, &[&str])] = &[("fit", &["fit_line", "fit_poly"])];

/// The functions `name` stands for, when it is one of the [`ALIASES`].
fn alias(name: &str) -> Option<&'static [&'static str]> {
    ALIASES
        .iter()
        .find(|(alias, _)| *alias == name)
        .map(|&(_, functions)| functions)
}

/// The menu paths of `topics` in `lang`, each `Library ▸ area ▸ title`, joined by `or` as the
/// hint sentences read them.
fn topic_paths(lang: Lang, topics: &[&Topic]) -> String {
    let library = acas_i18n::text_or(lang, "menu-title-library", "Library");
    let paths = topics.iter().map(|topic| {
        let area = area_in(lang, &topic.area);
        format!("{library} ▸ {area} ▸ {}", title_in(lang, topic))
    });
    or_list(lang, paths)
}

/// The items joined by `or`.
fn or_list(lang: Lang, items: impl Iterator<Item = String>) -> String {
    items
        .reduce(|first, second| {
            acas_i18n::format_or(
                lang,
                "msg-or",
                &[("first", &first), ("second", &second)],
                &format!("{first} or {second}"),
            )
        })
        .unwrap_or_default()
}

/// The hint for the calls of `text` whose names a library topic defines as a function, or
/// that stand for such functions as an alias ([`ALIASES`]), and the context does not know:
/// one sentence per name, in the order the calls appear, joined by `; `. A sentence names
/// every topic that defines the function, in catalog order, as its path in the Library menu;
/// an alias's sentence names the functions it stands for and the topics that define them,
/// naming a shared topic once. `None` when no call names a library function or an alias.
fn hint(lang: Lang, ctx: &ParseContext, text: &str) -> Option<String> {
    let calls = unknown_calls(text, ctx);
    if calls.is_empty() {
        return None;
    }
    let topics = function_topics();
    let mut sentences: Vec<String> = Vec::new();
    for call in &calls {
        if let Some(functions) = alias(&call.name) {
            let mut alias_topics: Vec<&Topic> = Vec::new();
            for &function in functions {
                let Some(defined_in) = topics.get(function) else {
                    continue;
                };
                for &topic in defined_in {
                    if !alias_topics.contains(&topic) {
                        alias_topics.push(topic);
                    }
                }
            }
            let names = or_list(
                lang,
                functions.iter().map(|function| format!("`{function}`")),
            );
            let paths = topic_paths(lang, &alias_topics);
            sentences.push(acas_i18n::format_or(
                lang,
                "msg-warn-library-alias",
                &[("names", &names), ("paths", &paths)],
                &format!("did you mean the function {names}? Load them from {paths}"),
            ));
            continue;
        }
        let Some(topics) = topics.get(&call.name) else {
            continue;
        };
        let paths = topic_paths(lang, topics);
        let name = &call.name;
        sentences.push(acas_i18n::format_or(
            lang,
            "msg-warn-library-one",
            &[("name", name), ("paths", &paths)],
            &format!("did you mean the function `{name}`? Load it from {paths}"),
        ));
    }
    (!sentences.is_empty()).then(|| sentences.join("; "))
}

/// The warnings about the calls of names that are no function in a text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CallWarnings {
    /// The calls read as a product, for a line that parses.
    pub product: Vec<String>,
    /// What shows whether or not the line parses: the topics that define a called name or
    /// the functions it aliases, then the definition offered for a call of several arguments.
    pub hint: Vec<String>,
}

/// The warnings about the unknown calls of `text`, one sentence per distinct name in order of
/// appearance. `bound` is a variable given apart from the text (an MCP calculus tool's) that
/// counts as the variable of an enclosing `diff`/`int`/`lim` call (see [`product_calls`]). A
/// name a library topic defines as a function, or that aliases such functions, is only told
/// where to load from.
pub fn call_warnings(ctx: &ParseContext, text: &str, bound: Option<&str>) -> CallWarnings {
    call_warnings_in(Lang::En, ctx, text, bound)
}

/// [`call_warnings`] with its sentences in `lang`.
pub fn call_warnings_in(
    lang: Lang,
    ctx: &ParseContext,
    text: &str,
    bound: Option<&str>,
) -> CallWarnings {
    let topics = function_topics();
    let (definitions, products): (Vec<_>, Vec<_>) = product_calls(text, ctx, bound)
        .into_iter()
        .filter(|call| !topics.contains_key(&call.name) && alias(&call.name).is_none())
        .partition(|call| call.several);
    CallWarnings {
        product: products
            .iter()
            .map(|call| localize::product(lang, call))
            .collect(),
        hint: hint(lang, ctx, text)
            .into_iter()
            .chain(definitions.iter().map(|call| localize::product(lang, call)))
            .collect(),
    }
}

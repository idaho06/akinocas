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

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use acas_expr::{Expr, Head, Name, free_variables, parse_canonical, print_canonical};
use serde::Deserialize;

/// The embedded topic sources, one per topic, in catalog order; each file is named after its
/// topic's id.
const SOURCES: &[&str] = &[
    include_str!("../library/lines.toml"),
    include_str!("../library/triangles.toml"),
    include_str!("../library/conics.toml"),
    include_str!("../library/solids.toml"),
    include_str!("../library/curves.toml"),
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
    /// The embedded catalog, decoded once and validated; each call returns an owned clone.
    pub fn embedded() -> Result<Self, String> {
        match embedded_cached() {
            Ok(library) => Ok(library.clone()),
            Err(error) => Err(error.clone()),
        }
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

impl Item {
    /// "heron(a, b, c)" for a function, "G_N" for a constant, the declared name for a
    /// declaration; None for a comment.
    pub fn signature(&self) -> Option<String> {
        let Item::Entry { expr, .. } = self else {
            return None;
        };
        let entry = classification(expr)?;
        if entry.function {
            let params = entry
                .params
                .iter()
                .map(|param| param.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            Some(format!("{}({params})", entry.name.as_str()))
        } else {
            Some(entry.name.as_str().to_string())
        }
    }
}

/// The embedded catalog, decoded once; the sources are compile-time constants, so the result
/// is stable for the life of the process.
fn embedded_cached() -> Result<&'static Library, String> {
    static CACHED: OnceLock<Result<Library, String>> = OnceLock::new();
    match CACHED.get_or_init(|| Library::decode(SOURCES)) {
        Ok(library) => Ok(library),
        Err(error) => Err(error.clone()),
    }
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
    #[serde(default)]
    comment: Option<String>,
    #[serde(default)]
    entry: Option<String>,
    #[serde(default)]
    doc: Option<String>,
    #[serde(default)]
    example: Option<String>,
    #[serde(default)]
    approximate: Option<bool>,
    #[serde(default)]
    expected: Option<String>,
    #[serde(default)]
    degree_example: Option<String>,
    #[serde(default)]
    degree_expected: Option<String>,
    #[serde(default)]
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

/// The optional data an entry carries besides its text, as authored.
struct EntryFields {
    doc: Option<String>,
    example: Option<String>,
    approximate: Option<bool>,
    expected: Option<String>,
    degree_example: Option<String>,
    degree_expected: Option<String>,
    plot: Option<String>,
}

/// One entry table decoded and validated into an item; `topic_id` and the 1-based `number`
/// cite the item in every error message. An item takes exactly one of `comment` and `entry`:
/// a comment is non-empty and takes no other key, an entry is decoded by [`decode_entry`].
fn decode_item(topic_id: &str, number: usize, raw: ItemTable) -> Result<Item, String> {
    let prefix = format!("topic \"{topic_id}\" item {number}");
    let ItemTable {
        comment,
        entry,
        doc,
        example,
        approximate,
        expected,
        degree_example,
        degree_expected,
        plot,
    } = raw;
    let fields = EntryFields {
        doc,
        example,
        approximate,
        expected,
        degree_example,
        degree_expected,
        plot,
    };
    match (comment, entry) {
        (Some(_), Some(_)) => Err(format!(
            "{prefix}: an item takes exactly one of comment and entry; both are set"
        )),
        (None, None) => Err(format!(
            "{prefix}: an item takes exactly one of comment and entry; neither is set"
        )),
        (Some(comment), None) => decode_comment(&prefix, comment, &fields),
        (None, Some(text)) => decode_entry(&prefix, &text, fields),
    }
}

/// One comment decoded and validated: non-empty, and carrying no other key — a comment holds
/// no data of its own, so any further field is out of place.
fn decode_comment(prefix: &str, comment: String, fields: &EntryFields) -> Result<Item, String> {
    if comment.is_empty() {
        return Err(format!("{prefix}: empty comment"));
    }
    let extra = [
        ("doc", fields.doc.is_some()),
        ("example", fields.example.is_some()),
        ("approximate", fields.approximate.is_some()),
        ("expected", fields.expected.is_some()),
        ("degree_example", fields.degree_example.is_some()),
        ("degree_expected", fields.degree_expected.is_some()),
        ("plot", fields.plot.is_some()),
    ];
    if let Some((field, _)) = extra.iter().find(|(_, set)| *set) {
        return Err(format!("{prefix}: a comment takes no {field}"));
    }
    Ok(Item::Comment(comment))
}

/// One entry decoded and validated; `prefix` cites the item and every error cites the entry's
/// text or the name it defines. The text must be canonical — parsing and printing it back
/// gives it unchanged — and a definition or a declaration. The results come in pairs, an
/// approximation needs an example to run, and a function definition needs an example where a
/// constant or a declaration needs none.
fn decode_entry(prefix: &str, text: &str, fields: EntryFields) -> Result<Item, String> {
    let EntryFields {
        doc,
        example,
        approximate,
        expected,
        degree_example,
        degree_expected,
        plot,
    } = fields;
    let doc = match doc {
        Some(doc) if !doc.is_empty() => doc,
        Some(_) => return Err(format!("{prefix}: entry \"{text}\" has an empty doc")),
        None => return Err(format!("{prefix}: entry \"{text}\" has no doc")),
    };
    let expr = parse_canonical(text)
        .map_err(|error| format!("{prefix}: entry \"{text}\" does not parse: {error}"))?;
    let printed = print_canonical(&expr);
    if printed != text {
        return Err(format!(
            "{prefix}: entry \"{text}\" is not canonical text; it prints as \"{printed}\""
        ));
    }
    let Some(classified) = classification(&expr) else {
        return Err(format!(
            "{prefix}: entry \"{text}\" is not a definition or a declaration"
        ));
    };
    if example.is_some() && expected.is_none() {
        return Err(format!(
            "{prefix}: entry \"{text}\" has an example without an expected result"
        ));
    }
    if expected.is_some() && example.is_none() {
        return Err(format!(
            "{prefix}: entry \"{text}\" has an expected result without an example"
        ));
    }
    if degree_example.is_some() && degree_expected.is_none() {
        return Err(format!(
            "{prefix}: entry \"{text}\" has a degree_example without a degree_expected"
        ));
    }
    if degree_expected.is_some() && degree_example.is_none() {
        return Err(format!(
            "{prefix}: entry \"{text}\" has a degree_expected without a degree_example"
        ));
    }
    if approximate.unwrap_or(false) && example.is_none() {
        return Err(format!(
            "{prefix}: entry \"{text}\" is approximate without an example"
        ));
    }
    if classified.function && example.is_none() {
        return Err(format!(
            "{prefix}: the function \"{}\" needs an example",
            classified.name.as_str()
        ));
    }
    if let Some(expected) = &expected {
        parse_canonical(expected).map_err(|error| {
            format!(
                "{prefix}: entry \"{text}\" has an expected result that does not parse: {error}"
            )
        })?;
    }
    if let Some(degree_expected) = &degree_expected {
        parse_canonical(degree_expected).map_err(|error| {
            format!("{prefix}: entry \"{text}\" has a degree_expected that does not parse: {error}")
        })?;
    }
    Ok(Item::Entry {
        expr,
        doc,
        example,
        approximate: approximate.unwrap_or(false),
        expected,
        degree_example,
        degree_expected,
        plot,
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
        Expr::Node(Head::Declare, children) => match children.first() {
            Some(Expr::Sym(name)) => Some(Classification {
                name,
                params: Vec::new(),
                value: None,
                function: false,
            }),
            _ => None,
        },
        _ => None,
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
        let params: BTreeSet<&str> = entry.params.iter().map(|param| param.as_str()).collect();
        let (bound, calls) = bound_and_calls(value);
        for variable in bound {
            let variable = variable.as_str();
            if !params.contains(variable) && !variable.ends_with('_') {
                return Err(format!(
                    "topic \"{id}\": in the definition of \"{name}\", the bound variable \"{variable}\" is not a parameter and does not end in _"
                ));
            }
        }
        for variable in free_variables(value) {
            let variable = variable.as_str();
            if !params.contains(variable)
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

/// Whether `name` is an arbitrary constant, `@` followed by digits, which belongs to no
/// session and so to every topic.
fn is_arbitrary_constant(name: &str) -> bool {
    name.strip_prefix('@')
        .is_some_and(|digits| digits.bytes().all(|b| b.is_ascii_digit()))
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

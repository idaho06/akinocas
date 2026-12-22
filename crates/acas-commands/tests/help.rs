//! The help pane's commands and the syntax page. `F1` opens the keys of the current mode, `?`
//! every key and Help ▸ Input syntax the syntax reference, in Help mode; `Esc` or `F1` closes the
//! pane, back to the mode it was opened from; the arrows and `PgUp`/`PgDn` scroll it through an
//! effect, because the app's scroll area owns the offset.

use std::collections::BTreeSet;

use acas_commands::{
    Action, AppState, CommandId, Effect, HelpKind, HelpRow, HelpScroll, Item, Library, Mode,
    Registry, author_sections, functions_page, library_page, syntax_page, update,
};
use acas_expr::names::{
    BUILTIN_FUNCTIONS, COMMAND_FUNCTIONS, CONSTANTS, IF_FUNCTION, LIST_GENERATORS,
    MATRIX_FUNCTIONS, PIECEWISE_FUNCTION, builtin_accepts,
};

fn registry() -> Registry {
    Registry::builtin()
}

fn run(state: &mut AppState, id: &str) -> Vec<Effect> {
    update(state, &registry(), Action::Run(CommandId::new(id)))
}

fn in_mode(mode: Mode) -> AppState {
    let mut state = AppState::new();
    state.mode = mode;
    state
}

/// The other program's name, assembled so the sources stay free of the spelling.
fn other_program() -> String {
    ['D', 'e', 'r', 'i', 'v', 'e'].into_iter().collect()
}

// ---------------------------------------------------------------- open and close

#[test]
fn f1_opens_the_keys_of_the_current_mode() {
    for mode in [Mode::Home, Mode::Select, Mode::Plot] {
        let mut state = in_mode(mode);
        assert!(run(&mut state, "help.context").is_empty(), "{mode:?}");
        assert_eq!(state.mode, Mode::Help, "{mode:?}");
        assert_eq!(state.help, Some(HelpKind::Context(mode)), "{mode:?}");
    }
}

#[test]
fn esc_closes_help_back_to_the_mode_it_was_opened_from() {
    for mode in [Mode::Home, Mode::Plot] {
        let mut state = in_mode(mode);
        run(&mut state, "help.context");
        assert!(run(&mut state, "help.close").is_empty());
        assert_eq!(state.mode, mode);
        assert_eq!(state.help, None);
    }
}

#[test]
fn f1_from_the_author_line_keeps_its_text() {
    let mut state = in_mode(Mode::Author);
    state.author = "x^2 +".to_string();
    run(&mut state, "help.context");
    assert_eq!(state.help, Some(HelpKind::Context(Mode::Author)));
    run(&mut state, "help.close");
    assert_eq!(state.mode, Mode::Author);
    assert_eq!(state.author, "x^2 +");
}

#[test]
fn question_mark_opens_every_key_and_the_menu_item_the_syntax() {
    let mut state = in_mode(Mode::Home);
    run(&mut state, "help.keys");
    assert_eq!(state.help, Some(HelpKind::Keys));
    run(&mut state, "help.close");
    run(&mut state, "help.syntax");
    assert_eq!(state.help, Some(HelpKind::Syntax));
    assert_eq!(state.mode, Mode::Help);
}

#[test]
fn the_help_keys_scroll_the_pane_through_an_effect() {
    let mut state = in_mode(Mode::Home);
    run(&mut state, "help.keys");
    for (id, step) in [
        ("help.line_up", HelpScroll::LineUp),
        ("help.line_down", HelpScroll::LineDown),
        ("help.page_up", HelpScroll::PageUp),
        ("help.page_down", HelpScroll::PageDown),
    ] {
        assert_eq!(run(&mut state, id), vec![Effect::ScrollHelp(step)], "{id}");
        assert_eq!(state.mode, Mode::Help, "{id}");
        assert_eq!(state.help, Some(HelpKind::Keys), "{id}");
    }
}

#[test]
fn the_help_commands_are_available() {
    let registry = registry();
    for id in [
        "help.context",
        "help.keys",
        "help.syntax",
        "help.functions",
        "help.library",
        "help.close",
        "help.line_up",
        "help.line_down",
        "help.page_up",
        "help.page_down",
    ] {
        assert!(registry.is_available(id), "{id}");
    }
    assert!(registry.is_enabled("help.syntax", Mode::Plot));
    assert!(registry.is_enabled("help.functions", Mode::Plot));
}

#[test]
fn help_functions_opens_the_functions_page() {
    let mut state = in_mode(Mode::Home);
    assert!(run(&mut state, "help.functions").is_empty());
    assert_eq!(state.mode, Mode::Help);
    assert_eq!(state.help, Some(HelpKind::Functions));
}

#[test]
fn help_library_opens_the_library_page() {
    let mut state = in_mode(Mode::Home);
    assert!(run(&mut state, "help.library").is_empty());
    assert_eq!(state.mode, Mode::Help);
    assert_eq!(state.help, Some(HelpKind::Library));
}

#[test]
fn the_library_page_has_a_section_per_topic_and_a_row_per_definition() {
    let library = Library::embedded().expect("the embedded catalog decodes");
    let page = library_page();
    assert_eq!(page.title, "Library");
    let headings: Vec<&str> = page.sections.iter().map(|s| s.heading.as_str()).collect();
    let expected: Vec<String> = library
        .topics()
        .iter()
        .map(|topic| format!("{} ▸ {}", topic.area, topic.title))
        .collect();
    assert_eq!(headings, expected);
    for (section, topic) in page.sections.iter().zip(library.topics()) {
        assert_eq!(
            section.description, topic.description,
            "{}",
            section.heading
        );
    }
    for other in [syntax_page(), functions_page()] {
        assert!(other.sections.iter().all(|s| s.description.is_empty()));
    }
    for (section, topic) in page.sections.iter().zip(library.topics()) {
        let rows: Vec<(String, String, String)> = section
            .rows
            .iter()
            .map(|row| (row.keys.clone(), row.label.clone(), row.detail.clone()))
            .collect();
        let entries: Vec<(String, String, String)> = topic
            .items
            .iter()
            .filter_map(|item| {
                let Item::Entry {
                    doc,
                    example,
                    expected,
                    ..
                } = item
                else {
                    return None;
                };
                let detail = match (example, expected) {
                    (Some(example), Some(expected)) => format!("{example} → {expected}"),
                    _ => String::new(),
                };
                Some((item.signature().expect("a signature"), doc.clone(), detail))
            })
            .collect();
        assert_eq!(rows, entries, "{}", section.heading);
    }
}

#[test]
fn a_math_command_is_refused_in_help_mode() {
    let mut state = in_mode(Mode::Home);
    run(&mut state, "help.keys");
    run(&mut state, "algebra.simplify");
    assert_eq!(state.mode, Mode::Help);
    assert_eq!(state.status_text(&registry()), "Simplify: not in HELP mode");
}

// ---------------------------------------------------------------- the syntax page

/// The rule ids of the input-syntax reference: every bold `**<id>**` that starts a rule.
fn syntax_rule_ids() -> BTreeSet<String> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/input-syntax.md");
    let text = std::fs::read_to_string(path).expect("input-syntax.md");
    text.split("**")
        .filter(|id| is_rule_id(id))
        .map(str::to_string)
        .collect()
}

/// An upper-case letter or two, digits, then an optional lower-case letter.
fn is_rule_id(text: &str) -> bool {
    let letters = text.chars().take_while(char::is_ascii_uppercase).count();
    let rest = &text[letters..];
    let digits = rest.chars().take_while(char::is_ascii_digit).count();
    let tail = &rest[digits..];
    (1..=2).contains(&letters)
        && digits > 0
        && (tail.is_empty() || (tail.len() == 1 && tail.chars().all(|c| c.is_ascii_lowercase())))
}

#[test]
fn the_syntax_page_has_sections_with_examples() {
    let page = syntax_page();
    assert!(!page.title.is_empty());
    assert!(page.sections.len() >= 5, "{:?}", page.sections.len());
    for section in &page.sections {
        assert!(!section.heading.is_empty());
        assert!(!section.rows.is_empty(), "{}", section.heading);
        for row in &section.rows {
            assert!(!row.keys.is_empty(), "{row:?}");
            assert!(!row.label.is_empty(), "{row:?}");
        }
    }
}

#[test]
fn every_rule_id_on_the_syntax_page_is_in_input_syntax() {
    let known = syntax_rule_ids();
    assert!(known.contains("M1") && known.contains("L2a"), "{known:?}");
    let page = syntax_page();
    let mut named = 0;
    for row in page.sections.iter().flat_map(|s| &s.rows) {
        if row.detail.is_empty() {
            continue;
        }
        assert!(is_rule_id(&row.detail), "not a rule id: {row:?}");
        assert!(
            known.contains(&row.detail),
            "unknown rule {}: {row:?}",
            row.detail
        );
        named += 1;
    }
    assert!(named >= 10, "only {named} rows name a rule");
}

#[test]
fn the_syntax_page_covers_the_main_topics() {
    let page = syntax_page();
    let text: String = page
        .sections
        .iter()
        .flat_map(|s| s.rows.iter().map(|r| format!("{} {} ", r.keys, r.label)))
        .collect();
    for needle in [":=", "#", "sqrt", "pi", "`", "=", "[", "^"] {
        assert!(text.contains(needle), "{needle} missing");
    }
}

#[test]
fn the_syntax_page_has_a_comments_section_with_the_rules_t1_to_t6() {
    let page = syntax_page();
    let section = page
        .sections
        .iter()
        .find(|s| s.heading == "Comments")
        .expect("a Comments section");
    let named: BTreeSet<&str> = section.rows.iter().map(|r| r.detail.as_str()).collect();
    for rule in ["T1", "T2", "T3", "T4", "T5", "T6"] {
        assert!(named.contains(rule), "{rule} has no row: {named:?}");
        assert!(
            syntax_rule_ids().contains(rule),
            "{rule} is not in input-syntax.md"
        );
    }
}

#[test]
fn every_comment_example_on_the_syntax_page_is_a_comment() {
    // A session with enough entries for the link example.
    let mut session = acas_session::Session::new();
    for _ in 0..3 {
        session.append_comment("entry".into());
    }
    let page = syntax_page();
    let section = page
        .sections
        .iter()
        .find(|s| s.heading == "Comments")
        .expect("a Comments section");
    for row in &section.rows {
        match acas_session::comment_line(&row.keys, &session) {
            Some(Ok(stored)) => assert!(!stored.is_empty(), "{row:?}"),
            other => panic!("{row:?} is not a comment: {other:?}"),
        }
    }
}

#[test]
fn the_syntax_page_names_the_infinity_and_undefined_constants_and_their_aliases() {
    let page = syntax_page();
    let rows: Vec<&HelpRow> = page.sections.iter().flat_map(|s| s.rows.iter()).collect();
    for (name, alias) in [("zoo", "uinf"), ("nan", "undef")] {
        let row = rows
            .iter()
            .find(|r| r.keys == name)
            .unwrap_or_else(|| panic!("no syntax row for {name}"));
        assert!(
            row.label.contains(alias) || row.detail.contains(alias),
            "the row for {name} does not mention {alias}: {row:?}"
        );
    }
}

#[test]
fn the_syntax_page_names_the_angle_units() {
    let page = syntax_page();
    let rows: Vec<&HelpRow> = page.sections.iter().flat_map(|s| s.rows.iter()).collect();
    let deg = rows
        .iter()
        .find(|r| r.keys == "deg")
        .expect("no syntax row for deg");
    assert!(
        deg.label.contains('°'),
        "the deg row does not show °: {deg:?}"
    );
    let rad = rows
        .iter()
        .find(|r| r.keys == "rad")
        .expect("no syntax row for rad");
    assert!(
        rad.label.contains("radian"),
        "the rad row does not say radian: {rad:?}"
    );
}

#[test]
fn the_syntax_page_names_the_complex_functions() {
    let page = syntax_page();
    let rows: Vec<&HelpRow> = page.sections.iter().flat_map(|s| s.rows.iter()).collect();
    for (keys, word) in [
        ("re(z)", "real"),
        ("im(z)", "imaginary"),
        ("conj(z)", "conjugate"),
        ("phase(z)", "argument"),
    ] {
        let row = rows
            .iter()
            .find(|r| r.keys == keys)
            .unwrap_or_else(|| panic!("no syntax row for {keys}"));
        assert!(
            row.label.contains(word),
            "the {keys} row does not say {word}: {row:?}"
        );
    }
    assert!(
        rows.iter()
            .any(|r| r.keys.contains("conjugate") || r.label.contains("conjugate")),
        "no row mentions the alias conjugate"
    );
}

// ---------------------------------------------------------------- the AUTHOR mode's extra sections

/// All rows of the AUTHOR mode's extra sections, flattened.
fn author_rows() -> Vec<HelpRow> {
    author_sections().into_iter().flat_map(|s| s.rows).collect()
}

#[test]
fn the_author_sections_come_in_this_order() {
    let headings: Vec<String> = author_sections().into_iter().map(|s| s.heading).collect();
    assert_eq!(
        headings,
        ["Define and declare", "Reserved names", "Built-in functions"]
    );
}

#[test]
fn the_reserved_names_list_the_constants_but_not_the_function_words() {
    let sections = author_sections();
    let reserved = sections
        .iter()
        .find(|s| s.heading == "Reserved names")
        .expect("a Reserved names section");
    // One row lists the reserved constants, exactly as the parser knows them.
    let constants = CONSTANTS.join(", ");
    let row = reserved
        .rows
        .iter()
        .find(|r| r.keys == constants)
        .unwrap_or_else(|| panic!("no row listing {constants} in {reserved:?}"));
    assert!(row.label.to_lowercase().contains("reserved"), "{row:?}");
    assert!(row.detail.contains("this name is reserved"), "{row:?}");
    // A function word is refused the same way, but the words are not listed here.
    assert!(
        reserved
            .rows
            .iter()
            .any(|r| r.detail.contains("sin := 3") && r.detail.contains("this name is reserved")),
        "{reserved:?}"
    );
    for row in &reserved.rows {
        assert!(!row.keys.contains("sinh"), "a function list: {row:?}");
    }
}

#[test]
fn the_author_sections_show_how_to_define_a_variable_and_a_function_and_declare() {
    let rows = author_rows();
    let define_variable = rows
        .iter()
        .find(|r| r.keys == "a := 2")
        .unwrap_or_else(|| panic!("no `a := 2` row in {rows:?}"));
    assert!(
        define_variable.detail.contains("ab := 2"),
        "{define_variable:?}"
    );
    let define_function = rows
        .iter()
        .find(|r| r.keys == "f(x) := x^2")
        .unwrap_or_else(|| panic!("no `f(x) := x^2` row in {rows:?}"));
    assert!(
        define_function.detail.contains("g(x, y)"),
        "{define_function:?}"
    );
    let declare = rows
        .iter()
        .find(|r| r.keys.starts_with("x :∈ Real"))
        .unwrap_or_else(|| panic!("no `x :∈ Real` declaration row in {rows:?}"));
    assert!(declare.detail.contains("(0, inf)"), "{declare:?}");
    assert!(declare.detail.contains(":epsilon"), "{declare:?}");
}

#[test]
fn no_rule_id_shows_in_the_author_sections_only_plain_explanations() {
    for row in author_rows() {
        assert!(!row.detail.is_empty(), "no explanation: {row:?}");
        assert!(
            !is_rule_id(&row.detail),
            "a bare rule id shows instead of an explanation: {row:?}"
        );
    }
}

#[test]
fn the_syntax_page_names_only_this_apps_behaviour() {
    let banned = other_program();
    let page = syntax_page();
    assert!(!page.title.contains(&banned), "{}", page.title);
    for section in &page.sections {
        assert!(!section.heading.contains(&banned), "{}", section.heading);
        for row in &section.rows {
            for text in [&row.keys, &row.label, &row.detail] {
                assert!(
                    !text.contains(&banned),
                    "{text} names the other program: {row:?}"
                );
            }
        }
    }
}

#[test]
fn the_author_sections_name_only_this_apps_behaviour() {
    // User-facing help names the app's own behaviour, not the inspiration.
    let banned = other_program();
    for section in author_sections() {
        assert!(!section.heading.contains(&banned), "{}", section.heading);
        for row in &section.rows {
            for text in [&row.keys, &row.label, &row.detail] {
                assert!(
                    !text.contains(&banned),
                    "{text} names the other program: {row:?}"
                );
            }
        }
    }
}

// ---------------------------------------------------------------- the functions page

/// Every row of the functions page.
fn function_rows() -> Vec<HelpRow> {
    functions_page()
        .sections
        .into_iter()
        .flat_map(|section| section.rows)
        .collect()
}

/// The name a row documents: its signature up to the first `(`.
fn row_name(row: &HelpRow) -> &str {
    row.keys.split('(').next().unwrap_or_default().trim()
}

#[test]
fn the_functions_page_documents_every_function_and_constant() {
    let documented: BTreeSet<String> = function_rows()
        .iter()
        .map(|row| row_name(row).to_string())
        .collect();
    let names = BUILTIN_FUNCTIONS
        .iter()
        .chain(MATRIX_FUNCTIONS)
        .chain(LIST_GENERATORS)
        .chain(COMMAND_FUNCTIONS)
        .chain(CONSTANTS)
        .chain(&[PIECEWISE_FUNCTION, IF_FUNCTION]);
    let missing: Vec<&str> = names
        .filter(|name| !documented.contains(**name))
        .copied()
        .collect();
    assert!(missing.is_empty(), "no entry for {missing:?}");
}

#[test]
fn a_function_row_has_a_signature_a_description_and_an_example_with_its_result() {
    let page = functions_page();
    assert_eq!(page.title, "Functions");
    assert!(page.sections.len() >= 6, "{:?}", page.sections.len());
    for section in &page.sections {
        assert!(!section.heading.is_empty());
        assert!(!section.rows.is_empty(), "{}", section.heading);
    }
    for row in function_rows() {
        assert!(!row.keys.is_empty(), "{row:?}");
        assert!(row.label.ends_with('.'), "a sentence: {row:?}");
        let (example, result) = row
            .detail
            .split_once(" → ")
            .unwrap_or_else(|| panic!("`example → result` expected: {row:?}"));
        assert!(
            !example.trim().is_empty() && !result.trim().is_empty(),
            "{row:?}"
        );
        let banned = other_program();
        for text in [&row.keys, &row.label, &row.detail] {
            assert!(
                !text.contains(&banned),
                "{text} names the other program: {row:?}"
            );
        }
    }
}

#[test]
fn a_function_is_documented_once() {
    let rows = function_rows();
    let names: Vec<&str> = rows.iter().map(row_name).collect();
    let unique: BTreeSet<&&str> = names.iter().collect();
    assert_eq!(names.len(), unique.len(), "a name has two rows: {names:?}");
}

// ---------------------------------------------------------------- the built-in functions section

/// The function names every form of which the Built-in functions section must show.
fn function_names() -> Vec<&'static str> {
    BUILTIN_FUNCTIONS
        .iter()
        .chain(MATRIX_FUNCTIONS)
        .chain(LIST_GENERATORS)
        .chain(COMMAND_FUNCTIONS)
        .chain(&[PIECEWISE_FUNCTION, IF_FUNCTION])
        .copied()
        .collect()
}

/// The rows of the Built-in functions section.
fn function_section_rows() -> Vec<HelpRow> {
    author_sections()
        .into_iter()
        .find(|s| s.heading == "Built-in functions")
        .expect("a Built-in functions section")
        .rows
}

/// The forms of a row: one signature per line of its keys.
fn row_forms(row: &HelpRow) -> Vec<&str> {
    row.keys.lines().map(str::trim).collect()
}

/// The number of top-level arguments of `form`, and whether it ends in `…` (any number more).
fn argument_count(form: &str) -> (usize, bool) {
    let inner = form
        .split_once('(')
        .and_then(|(_, rest)| rest.strip_suffix(')'))
        .unwrap_or_default();
    let (mut depth, mut count) = (0_i32, usize::from(!inner.trim().is_empty()));
    for c in inner.chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            ',' if depth == 0 => count += 1,
            _ => {}
        }
    }
    let open = inner.trim_end().ends_with('…');
    (if open { count - 1 } else { count }, open)
}

/// Whether the forms of a function accept `n` arguments.
fn forms_accept(forms: &[&str], n: usize) -> bool {
    forms.iter().any(|form| {
        let (count, open) = argument_count(form);
        if open { n >= count } else { n == count }
    })
}

/// The documented forms of `name` in `rows`: the forms of its row.
fn forms_of<'a>(rows: &'a [HelpRow], name: &str) -> Vec<&'a str> {
    rows.iter()
        .find(|row| row_name(row) == name)
        .map(row_forms)
        .unwrap_or_else(|| panic!("no row for {name}"))
}

#[test]
fn every_function_has_a_row_with_a_description_in_the_built_in_functions_section() {
    let rows = function_section_rows();
    for name in function_names() {
        let row = rows
            .iter()
            .find(|r| row_name(r) == name)
            .unwrap_or_else(|| panic!("no row for {name}"));
        assert!(row.label.ends_with('.') && row.label.len() > 8, "{row:?}");
        assert!(!row.detail.is_empty(), "{row:?}");
    }
}

#[test]
fn a_function_row_shows_every_form_the_parser_accepts_and_no_other() {
    let rows = function_section_rows();
    for name in function_names() {
        let forms = forms_of(&rows, name);
        for n in 0..=6 {
            assert_eq!(
                forms_accept(&forms, n),
                builtin_accepts(name, n),
                "{name} with {n} arguments: the forms are {forms:?}"
            );
        }
    }
}

#[test]
fn the_built_in_functions_are_in_alphabetical_order() {
    let rows = function_section_rows();
    let names: Vec<String> = rows.iter().map(|r| row_name(r).to_lowercase()).collect();
    let mut sorted = names.clone();
    sorted.sort();
    assert_eq!(names, sorted);
}

#[test]
fn the_forms_of_a_function_are_together_in_its_one_row() {
    let rows = function_section_rows();
    for (name, expected) in [
        ("log", &["log(x)", "log(x, b)"][..]),
        ("diff", &["diff(f, x)", "diff(f, x, n)"]),
        ("int", &["int(f, x)", "int(f, x, a, b)"]),
        ("element", &["element(v, i)", "element(m, i, j)"]),
        ("if", &["if(r)", "if(r, t, f)"]),
        ("iterates", &["iterates(f, x, x0)", "iterates(f, x, x0, n)"]),
    ] {
        let forms = forms_of(&rows, name);
        for form in expected {
            assert!(forms.contains(form), "{name}: {form} not in {forms:?}");
        }
    }
    let names: Vec<&str> = rows.iter().map(row_name).collect();
    let unique: BTreeSet<&&str> = names.iter().collect();
    assert_eq!(
        names.len(),
        unique.len(),
        "a function has two rows: {names:?}"
    );
}

#[test]
fn the_functions_page_shows_the_same_forms() {
    let page_rows = function_rows();
    for name in function_names() {
        let forms = forms_of(&page_rows, name);
        for n in 0..=6 {
            assert_eq!(
                forms_accept(&forms, n),
                builtin_accepts(name, n),
                "{name} with {n} arguments on the functions page: {forms:?}"
            );
        }
    }
}

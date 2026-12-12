//! Components with default props: `fn ({ variant = "secondary", label,
//! children = [] }) { … }` declared, `Button { label: "Create" }` called.
//!
//! The call site is a widget literal whose name is a binding in scope; its
//! properties are the props map. A prop left out takes its default, a prop
//! with no default is required, and a prop the component does not declare
//! is refused at load with the nearest declared name.

mod common;

use std::collections::HashMap;
use std::path::PathBuf;

use masque::runtime::config::RuntimeConfig;
use masque::runtime::error::RuntimeError;
use masque::runtime::value::Value;
use masque::runtime::Runtime;
use masque::widget::vocabulary::{scan_source, scan_sources, Kind};

fn field(value: &Value, key: &str) -> Value {
    match value {
        Value::Map(map) => map.get(key).cloned().unwrap_or(Value::Void),
        Value::Widget(w) => w.properties.get(key).cloned().unwrap_or(Value::Void),
        other => panic!("expected a map or a widget, got {other:?}"),
    }
}

fn string(value: Value) -> String {
    match value {
        Value::String(s) => s,
        other => panic!("expected a string, got {other:?}"),
    }
}

/// The component returns what it was given, so each assertion reads the
/// bound locals directly. Two calls, so a default that leaked from one
/// call site into the next would show.
const ECHO: &str = r#"
let Button = fn ({ variant = "secondary", label, size = 12, line = size * 2 }) {
  { variant: variant, label: label, size: size, line: line }
};
let main = fn () {
  [ Button { label: "Create" }, Button { label: "Delete", variant: "danger", size: 20 } ]
};
"#;

#[test]
fn a_left_out_prop_takes_its_default_and_a_passed_one_wins() {
    let result = common::run(ECHO);
    let Value::Array(calls) = result else {
        panic!("expected two calls, got {result:?}")
    };
    assert_eq!(
        string(field(&calls[0], "variant")),
        "secondary",
        "defaulted"
    );
    assert_eq!(string(field(&calls[0], "label")), "Create");
    assert_eq!(string(field(&calls[1], "variant")), "danger", "passed");
    assert!(matches!(field(&calls[0], "size"), Value::Integer(12)));
    assert!(matches!(field(&calls[1], "size"), Value::Integer(20)));
}

#[test]
fn a_default_reads_the_props_before_it() {
    let result = common::run(ECHO);
    let Value::Array(calls) = result else {
        panic!()
    };
    assert!(matches!(field(&calls[0], "line"), Value::Integer(24)));
    assert!(
        matches!(field(&calls[1], "line"), Value::Integer(40)),
        "from the passed size"
    );
}

/// A component builds widgets and takes children as a prop like any other.
#[test]
fn a_component_takes_children_and_builds_a_widget() {
    let src = r#"
let Card = fn ({ title, children = [] }) {
  Flex { key: title, style: { direction: "column" }, children: children }
};
let main = fn () {
  Card { title: "Settings", children: [ Text { text: "a" }, Text { text: "b" } ] }
};
"#;
    let result = common::run(src);
    let Value::Widget(card) = &result else {
        panic!("expected a widget, got {result:?}")
    };
    assert_eq!(card.identifier.get(), "Flex");
    assert_eq!(string(field(&result, "key")), "Settings");
    let Value::Array(children) = field(&result, "children") else {
        panic!()
    };
    assert_eq!(children.len(), 2);
}

fn load_error(src: &str) -> String {
    match Runtime::from_source(src, None) {
        Ok(_) => panic!("the document loaded"),
        Err(e) => e.to_string(),
    }
}

#[test]
fn an_undeclared_prop_is_refused_at_load_with_the_nearest_name() {
    let said = load_error(
        r#"
let Button = fn ({ variant = "secondary", label }) { Flex { key: label } };
let main = fn () { Button { lable: "Create", label: "x" } };
"#,
    );
    assert!(
        said.contains("`lable`") && said.contains("did you mean `label`"),
        "{said}"
    );
    assert!(said.contains(":3:"), "names the call site's line: {said}");
}

#[test]
fn a_missing_required_prop_is_refused_at_load() {
    let found = scan_source(
        "doc.masque",
        r#"
let Button = fn ({ variant = "secondary", label }) { Flex { key: label } };
let main = fn () { Button { variant: "primary" } };
"#,
    );
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].kind, Kind::Missing);
    assert_eq!(found[0].found, "label");
    assert!(found[0]
        .to_string()
        .contains("Button needs the prop `label`"));
}

/// The two checks a fixture could pass by doing nothing: a correct call
/// and a built-in widget beside it are not reported.
#[test]
fn a_correct_call_scans_clean() {
    let found = scan_source(
        "doc.masque",
        r#"
let Button = fn ({ variant = "secondary", label }) { Flex { key: label } };
let main = fn () { Flex { children: [ Button { label: "x" }, Button { label: "y", variant: "quiet" } ] } };
"#,
    );
    assert!(found.is_empty(), "{found:#?}");
}

/// A props map assembled at run time cannot be checked at load; the
/// component checks it when it is called.
#[test]
fn a_props_map_built_at_run_time_is_checked_when_called() {
    let src = r#"
let Button = fn ({ label }) { Flex { key: label } };
let main = fn () { let props = { lable: "x" }; Button(props) };
"#;
    let mut runtime = Runtime::from_source(src, None).expect("loads: nothing to see at load");
    let module = runtime.get_module().unwrap().clone();
    let error = runtime
        .execute_module(&module)
        .expect_err("the call is refused");
    let said = format!("{error:?}");
    assert!(
        said.contains("has no prop `lable`") && said.contains("did you mean `label`"),
        "{said}"
    );
}

/// A component is importable: declared in `@lib/controls.masque`, called
/// by name in the document, and its call sites are checked at load
/// against the declaration in the other file.
#[test]
fn a_component_crosses_an_import() {
    let dir = std::env::temp_dir().join(format!("masque-components-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("controls.masque"),
        r#"let Button = fn ({ variant = "secondary", label }) {
  Flex { key: variant + ":" + label }
};
"#,
    )
    .unwrap();
    let config = || RuntimeConfig::new().with_import_path("@lib", dir.clone());

    let good = r#"import "@lib/controls.masque";
let main = fn () { Button { label: "Create", variant: "primary" } };
"#;
    let mut runtime = Runtime::from_source(good, Some(config())).expect("loads");
    let module = runtime.get_module().unwrap().clone();
    let result = runtime.execute_module(&module).expect("runs");
    assert_eq!(string(field(&result, "key")), "primary:Create");

    let bad = r#"import "@lib/controls.masque";
let main = fn () { Button { label: "Create", varient: "primary" } };
"#;
    match Runtime::from_source(bad, Some(config())) {
        Err(RuntimeError::Vocabulary(found)) => {
            assert_eq!(found.len(), 1, "{found:#?}");
            assert_eq!(found[0].suggestion, Some("variant"));
        }
        Err(other) => panic!("refused for another reason: {other}"),
        Ok(_) => panic!("an undeclared prop crossed the import"),
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The source scan follows a name across the files of one document, as the
/// runtime does.
#[test]
fn the_scan_reads_a_declaration_in_another_file() {
    let files = vec![
        (
            "controls.masque".to_string(),
            r#"let Chip = fn ({ text, selected = false }) { Text { text: text } };"#.to_string(),
        ),
        (
            "doc.masque".to_string(),
            r#"import "./controls.masque";
let main = fn () { Chip { text: "a", chosen: true } };"#
                .to_string(),
        ),
    ];
    let found = scan_sources(&files);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].found, "chosen");
    assert!(
        found[0].to_string().starts_with("doc.masque:2:"),
        "{}",
        found[0]
    );
}

#[test]
fn a_prop_declared_twice_is_a_syntax_error() {
    let said = load_error(r#"let B = fn ({ a, a = 1 }) { a }; let main = fn () { B { a: 1 } };"#);
    assert!(said.contains("declared twice"), "{said}");
}

/// A local of the same name as a widget type is the component; a name
/// nothing binds is still a widget type.
#[test]
fn a_binding_shadows_and_anything_else_is_a_widget() {
    let result = common::run(
        r#"
let main = fn () {
  let Panel = fn ({ inner }) { { inner: inner } };
  [ Panel { inner: 1 }, Flex { key: "plain" } ]
};
"#,
    );
    let Value::Array(items) = result else {
        panic!()
    };
    assert!(matches!(items[0], Value::Map(_)), "the local is called");
    assert!(
        matches!(items[1], Value::Widget(_)),
        "Flex is still a widget"
    );
    let _ = (HashMap::<String, String>::new(), PathBuf::new());
}

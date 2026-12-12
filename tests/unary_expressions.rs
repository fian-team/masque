//! Integration tests for unary expressions (negation and logical not).

mod common;

use common::eval;
use masque::runtime::value::Value;

#[test]
fn negate_integer() {
    assert_eq!(eval("-5"), Value::Integer(-5));
}

#[test]
fn negate_float() {
    assert_eq!(eval("-3.14"), Value::Float(-3.14));
}

#[test]
fn double_negate_integer() {
    assert_eq!(eval("--5"), Value::Integer(5));
}

#[test]
fn logical_not_true() {
    assert_eq!(eval("!true"), Value::Boolean(false));
}

#[test]
fn logical_not_false() {
    assert_eq!(eval("!false"), Value::Boolean(true));
}

#[test]
fn binary_minus_with_unary_minus() {
    assert_eq!(eval("10 - -3"), Value::Integer(13));
}

#[test]
fn negate_variable() {
    assert_eq!(eval("let x = 42; -x"), Value::Integer(-42));
}

#[test]
fn not_variable() {
    assert_eq!(eval("let flag = true; !flag"), Value::Boolean(false));
}

/// Unary minus reads a member access, a parenthesised sum and a map
/// value, so `0 - n` is never needed for a negative number.
#[test]
fn negate_where_a_document_writes_it() {
    assert_eq!(eval("let node = { rim: 3 }; -node.rim"), Value::Integer(-3));
    assert_eq!(eval("let h = 10; -(h + 30) / 2"), eval("let h = 10; 0 - (h + 30) / 2"));
    assert_eq!(
        eval("let m = { translate_y: -16, x: 1 }; m.translate_y"),
        Value::Integer(-16)
    );
    assert_eq!(eval("let m = { s: -0.6 }; m.s"), Value::Float(-0.6));
    assert_eq!(
        eval("let mirror = true; match mirror { true => -1, false => 1 }"),
        Value::Integer(-1)
    );
    assert_eq!(eval("let f = fn (n: int) { n }; f(-2)"), Value::Integer(-2));
}

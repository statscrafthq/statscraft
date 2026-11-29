//! A text variable made of numbers is reported by `describe` with the ALTER TYPE that makes it
//! numeric, and that syntax gives the numbers the text held.

use serde_json::Value;
use statscraft_data::Values;
use statscraft_engine::session::Session;

const DATA: &str = "DATA LIST LIST /id (A3) price (A8) code (A5) note (A6) blank (A3).
BEGIN DATA
a 12.5 007 x1 ' '
b -3 120 y2 ' '
c '1,250.75' 345 z3 ' '
d ' ' 678 w4 ' '
END DATA.
";

fn described(session: &Session) -> Value {
    serde_json::from_str(&session.describe(true).expect("a dataset")).unwrap()
}

fn offered(d: &Value, name: &str) -> Option<String> {
    let variables = d["variables"].as_array().unwrap();
    let v = variables.iter().find(|v| v["name"] == name).unwrap();
    v["numbers_as_text"].as_str().map(str::to_string)
}

#[test]
fn describe_offers_the_change_for_text_that_is_all_numbers_and_the_change_keeps_them() {
    let mut session = Session::default();
    session.run(DATA, None).unwrap();
    let d = described(&session);
    // prices have a decimal part, a negative one and a group mark; one is blank
    assert_eq!(offered(&d, "price").as_deref(), Some("F7.2"));
    // a code with a leading zero, text, an unusual blank-only column and a text column
    assert_eq!(offered(&d, "code"), None);
    assert_eq!(offered(&d, "note"), None);
    assert_eq!(offered(&d, "blank"), None);
    assert_eq!(offered(&d, "id"), None);
    let text = session.describe(false).unwrap();
    assert!(
        text.contains("numbers as text: ALTER TYPE price (F7.2)."),
        "{text}"
    );
    assert_eq!(text.matches("numbers as text").count(), 1, "{text}");

    session.run("ALTER TYPE price (F7.2).", None).unwrap();
    let data = session.dataset().unwrap();
    let price = data.variable("price").unwrap();
    let Values::Numeric(values) = price.values() else {
        panic!("price is numeric now")
    };
    let values: Vec<_> = values.iter().collect();
    assert_eq!(values, [Some(12.5), Some(-3.0), Some(1250.75), None]);
    // numeric now: nothing left to offer
    assert_eq!(offered(&described(&session), "price"), None);
}

#[test]
fn the_decimal_mark_of_the_session_decides_what_a_number_is() {
    let mut session = Session::default();
    session
        .run(
            "DATA LIST LIST /v (A8).\nBEGIN DATA\n'1,5'\n'22,25'\nEND DATA.\nSET DECIMAL=COMMA.",
            None,
        )
        .unwrap();
    assert_eq!(offered(&described(&session), "v").as_deref(), Some("F5.2"));
    session.run("SET DECIMAL=DOT.", None).unwrap();
    assert_eq!(offered(&described(&session), "v"), None);
}

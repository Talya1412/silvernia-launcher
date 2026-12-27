//! No test reads or writes the OS clipboard. The supplied callback records the
//! exact string passed to the writer and whether the channel called it at all.
use serde_json::{json, Value};
use silvernia_core::clip::write_clipboard_request;

fn check(case: &str, input: Option<Value>) {
    let oracle: Value =
        serde_json::from_str(include_str!("fixtures/clipboard-wire-reference.json")).unwrap();
    let expected = &oracle["cases"][case];
    assert!(expected.is_object());
    let mut writes = Vec::new();
    let response = write_clipboard_request(input.as_ref(), |s| {
        assert_eq!(
            input.as_ref().and_then(Value::as_str),
            Some(s),
            "do not trim or coerce"
        );
        writes.push(s.encode_utf16().count());
        case != "host_exception"
    });
    assert_eq!(json!(writes), expected["writes"], "host calls in {case}");
    if case == "host_exception" {
        // Native boolean writer cannot convey the original OS exception text.
        assert_eq!(response["ok"], false);
        assert_eq!(
            response["error"]["code"],
            expected["response"]["error"]["code"]
        );
        assert!(response["error"]["message"]["zh"].as_str().is_some());
        assert!(response["error"]["message"]["en"].as_str().is_some());
    } else {
        assert_eq!(response, expected["response"], "wire reply in {case}");
    }
}
macro_rules! fixture {
    ($name:ident,$v:expr) => {
        #[test]
        fn $name() {
            check(stringify!($name), $v)
        }
    };
}
fixture!(missing, None);
fixture!(null_arg, Some(Value::Null));
fixture!(number, Some(json!(0)));
fixture!(bool, Some(json!(false)));
fixture!(array, Some(json!([])));
fixture!(object, Some(json!({})));
fixture!(empty, Some(json!("")));
fixture!(one, Some(json!("a")));
fixture!(spaces, Some(json!("   ")));
fixture!(ascii_8192, Some(json!("x".repeat(8192))));
fixture!(ascii_8193, Some(json!("x".repeat(8193))));
fixture!(astral_4096, Some(json!("😀".repeat(4096))));
fixture!(astral_4097, Some(json!("😀".repeat(4097))));
fixture!(mixed_edge, Some(json!(format!("x{}y", "😀".repeat(4095)))));
fixture!(mixed_over, Some(json!(format!("x{}", "😀".repeat(4096)))));
fixture!(host_exception, Some(json!("xx")));

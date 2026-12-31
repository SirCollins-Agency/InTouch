//! Deterministic JSON encoding for signed protocol documents.
//!
//! Protocol signatures must never depend on a language's default map ordering
//! or whitespace choices. New v0.4 documents sign the domain-separated,
//! canonical JSON form produced here: object keys are sorted, arrays preserve
//! order, and no insignificant whitespace is emitted. Legacy v1 documents keep
//! their original byte layouts and are verified explicitly by their owners.

use serde_json::Value;

/// Encode a JSON value deterministically (sorted object keys, compact form).
pub fn canonical_json(value: &Value) -> Vec<u8> {
    let mut output = Vec::new();
    write_value(value, &mut output);
    output
}

/// Domain-separated canonical bytes: `<domain>\n<canonical-json>`.
pub fn signing_bytes(domain: &str, value: &Value) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(domain.len() + 1 + 64);
    bytes.extend_from_slice(domain.as_bytes());
    bytes.push(b'\n');
    write_value(value, &mut bytes);
    bytes
}

fn write_value(value: &Value, output: &mut Vec<u8>) {
    match value {
        Value::Null => output.extend_from_slice(b"null"),
        Value::Bool(true) => output.extend_from_slice(b"true"),
        Value::Bool(false) => output.extend_from_slice(b"false"),
        Value::Number(number) => output.extend_from_slice(number.to_string().as_bytes()),
        Value::String(text) => write_string(text, output),
        Value::Array(items) => {
            output.push(b'[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    output.push(b',');
                }
                write_value(item, output);
            }
            output.push(b']');
        }
        Value::Object(map) => {
            let mut entries: Vec<(&String, &Value)> = map.iter().collect();
            entries.sort_by(|(left, _), (right, _)| left.as_bytes().cmp(right.as_bytes()));
            output.push(b'{');
            for (index, (key, item)) in entries.into_iter().enumerate() {
                if index > 0 {
                    output.push(b',');
                }
                write_string(key, output);
                output.push(b':');
                write_value(item, output);
            }
            output.push(b'}');
        }
    }
}

fn write_string(value: &str, output: &mut Vec<u8>) {
    // `serde_json` produces RFC 8259 string escaping, which is compatible with
    // the JSON canonicalization rules we rely on for ASCII protocol fields.
    let encoded = serde_json::to_string(value).expect("JSON strings are serialisable");
    output.extend_from_slice(encoded.as_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn key_order_does_not_change_the_signature_bytes() {
        let left = json!({ "b": 2, "a": 1, "nested": { "y": true, "x": null } });
        let right = json!({ "nested": { "x": null, "y": true }, "a": 1, "b": 2 });
        assert_eq!(canonical_json(&left), canonical_json(&right));
        assert_eq!(
            String::from_utf8(canonical_json(&left)).unwrap(),
            r#"{"a":1,"b":2,"nested":{"x":null,"y":true}}"#
        );
    }

    #[test]
    fn domain_separation_is_part_of_the_message() {
        let value = json!({ "hello": "world" });
        assert_ne!(
            signing_bytes("intouch.example.v1", &value),
            signing_bytes("intouch.example.v2", &value)
        );
    }
}

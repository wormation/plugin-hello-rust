//! Offline example for an HTTP integration using the default guest world.
use serde_json::{Value, json};
use wormation_plugin_sdk::forms::Field;
use wormation_plugin_sdk::guest::wormation::node::host::HttpResponse;
use wormation_plugin_sdk::guest::{NodeError, PortItems};

// These limits apply to all responses combined, including repeated requests.
const MAX_ITEMS: usize = 100_000;
const MAX_BYTES: usize = 16 * 1024 * 1024;

/// Add this fixed checkbox to a node form to offer the full response envelope.
pub fn output_field() -> Value {
    let mut field = Field::switch("useRawData", "Raw data (full response)")
        .default_value(false)
        .runtime_expression(false)
        .render();
    field["widget"] = "checkbox".into();
    field
}

/// Pass a lazy iterator, e.g. requests.iter().map(host::http_fetch).
/// The worker redacts credential reflections in both headers and body.
pub fn response_items(
    config: &Value,
    replies: impl Iterator<Item = Result<HttpResponse, String>>,
) -> Result<PortItems, NodeError> {
    let config = config
        .as_object()
        .ok_or_else(|| NodeError::Config("Expected a configuration object".into()))?;
    let raw = match config.get("useRawData") {
        None => false,
        Some(Value::Bool(flag)) => *flag,
        _ => return Err(NodeError::Config("useRawData must be a boolean".into())),
    };

    let mut items = String::from("[");
    let mut count = 0;
    for reply in replies {
        let response = reply.map_err(NodeError::Execution)?;
        let status = response.status;
        if !(200..300).contains(&status) {
            return Err(NodeError::Execution(format!("HTTP {status}")));
        }
        let body = if response.body.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&response.body)
                .map_err(|_| NodeError::Execution("Invalid JSON response".into()))?
        };
        // Check any service-specific error fields here, before choosing a mode.
        // Full mode keeps a response together. Direct mode splits the outer array once.
        let rows = if raw {
            let headers: Value = response.headers.into_iter().collect();
            let mut envelope = json!({"status": status, "headers": headers});
            envelope["body"] = body;
            vec![envelope]
        } else {
            match body {
                Value::Array(rows) => rows,
                Value::Null => vec![json!({})],
                other => vec![other],
            }
        };
        if rows.len() > MAX_ITEMS - count {
            return Err(NodeError::Execution("Output exceeds 100,000 items".into()));
        }
        for value in rows {
            let row = if value.is_object() {
                value
            } else {
                Value::from_iter([("value", value)])
            };
            let encoded = row.to_string();
            let separator = if count == 0 { "" } else { "," };
            // Count UTF-8 bytes, including separators and the closing bracket.
            if items.len() + separator.len() + encoded.len() + 1 > MAX_BYTES {
                return Err(NodeError::Execution("Output exceeds 16 MiB".into()));
            }
            items.push_str(separator);
            items.push_str(&encoded);
            count += 1;
        }
    }
    items.push(']');
    Ok(PortItems {
        port: "main".into(),
        items,
    })
}

fn fixture(body: &Value) -> HttpResponse {
    HttpResponse {
        status: 200,
        headers: vec![("content-type".into(), "application/json".into())],
        body: serde_json::to_vec(body).unwrap(),
    }
}

// Run both modes against local replies with `cargo run --example http_items`.
fn main() {
    let cases: Vec<Value> = serde_json::from_str(include_str!("http-items.json")).unwrap();
    for case in cases {
        for config in [json!({}), json!({"useRawData": true})] {
            let port =
                response_items(&config, std::iter::once(Ok(fixture(&case["body"])))).unwrap();
            println!("{config} {}: {}", port.port, port.items);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wormation_plugin_sdk::forms::schema;

    fn output(config: &Value, bodies: &[Value]) -> Value {
        let port = response_items(config, bodies.iter().map(|body| Ok(fixture(body)))).unwrap();
        assert_eq!(port.port, "main");
        serde_json::from_str(&port.items).unwrap()
    }

    #[test]
    fn static_checkbox_and_validation_before_dispatch() {
        let form = schema(json!({"fields": [output_field()]})).unwrap();
        assert_eq!(
            form["fields"][0],
            json!({
                "name": "useRawData", "label": "Raw data (full response)", "type": "boolean",
                "widget": "checkbox", "default": false, "runtimeExpression": false
            })
        );
        for flag in [json!(null), json!("false"), json!(1), json!([]), json!({})] {
            let replies = std::iter::once_with(|| panic!("unexpected HTTP request"));
            assert!(matches!(
                response_items(&json!({"useRawData": flag}), replies),
                Err(NodeError::Config(_))
            ));
        }
    }

    #[test]
    fn shared_fixtures_in_both_modes() {
        let cases: Vec<Value> = serde_json::from_str(include_str!("http-items.json")).unwrap();
        for case in cases {
            let bodies = std::slice::from_ref(&case["body"]);
            for config in [json!({}), json!({"useRawData": false})] {
                assert_eq!(output(&config, bodies), case["items"]);
            }
            assert_eq!(
                output(&json!({"useRawData": true}), bodies),
                json!([{
                    "status": 200, "headers": {"content-type": "application/json"}, "body": case["body"]
                }])
            );
        }
    }

    #[test]
    fn empty_first_list_and_different_counts_preserve_input_order() {
        let bodies = [json!([]), json!([2, 1]), json!({"id": 3})];
        assert_eq!(
            output(&json!({}), &bodies),
            json!([{"value": 2}, {"value": 1}, {"id": 3}])
        );
        let full = output(&json!({"useRawData": true}), &bodies);
        assert_eq!(full.as_array().unwrap().len(), 3);
        for (index, body) in bodies.iter().enumerate() {
            assert_eq!(&full[index]["body"], body);
        }
    }

    #[test]
    fn empty_response_and_redacted_reflections() {
        let replies = || {
            let mut empty = fixture(&Value::Null);
            empty.status = 204;
            empty.body.clear();
            let mut reflected = fixture(&json!({"token": "[redacted]"}));
            reflected.headers = vec![("x-token".into(), "[redacted]".into())];
            [Ok(empty), Ok(reflected)].into_iter()
        };
        let direct = response_items(&json!({}), replies()).unwrap();
        assert_eq!(direct.items, r#"[{},{"token":"[redacted]"}]"#);
        let full = response_items(&json!({"useRawData": true}), replies()).unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&full.items).unwrap(),
            json!([
                {"status": 204, "headers": {"content-type": "application/json"}, "body": null},
                {"status": 200, "headers": {"x-token": "[redacted]"}, "body": {"token": "[redacted]"}}
            ])
        );
    }

    #[test]
    fn failures_stop_requests_and_never_return_partial_output() {
        for raw in [false, true] {
            let mut malformed = fixture(&Value::Null);
            malformed.body = b"{private".to_vec();
            let mut failed = fixture(&json!({"private": true}));
            failed.status = 503;
            for (reply, message) in [
                (Err("timeout".into()), "timeout"),
                (Ok(malformed), "Invalid JSON response"),
                (Ok(failed), "HTTP 503"),
            ] {
                let mut calls = 0;
                let replies = [Ok(fixture(&json!(1))), reply, Ok(fixture(&json!(3)))]
                    .into_iter()
                    .inspect(|_| calls += 1);
                assert!(matches!(
                    response_items(&json!({"useRawData": raw}), replies),
                    Err(NodeError::Execution(error)) if error == message
                ));
                assert_eq!(calls, 2);
            }
        }
    }

    #[test]
    fn checks_total_count_before_expanding_a_list() {
        let rows = Value::Array(vec![Value::Null; MAX_ITEMS]);
        let first = fixture(&json!({}));
        let replies = [Ok(first), Ok(fixture(&rows))].into_iter();
        assert!(matches!(
            response_items(&json!({}), replies),
            Err(NodeError::Execution(error)) if error.contains("100,000")
        ));
        assert_eq!(
            output(&json!({}), &[rows]).as_array().unwrap().len(),
            MAX_ITEMS
        );
    }

    #[test]
    fn serialized_byte_limit_includes_array_framing_across_requests() {
        let part = json!({"s": "ä".repeat(1_000_000)});
        let remaining = MAX_BYTES - 8 * (part.to_string().len() + 1) - 2;
        let replies = |extra| {
            let len = remaining - json!({"value": ""}).to_string().len() + extra;
            std::iter::repeat_n(&part, 8)
                .map(|v| Ok(fixture(v)))
                .chain([Ok(fixture(&json!("x".repeat(len))))])
        };
        assert_eq!(
            response_items(&json!({}), replies(0)).unwrap().items.len(),
            MAX_BYTES
        );
        for raw in [false, true] {
            assert!(matches!(
                response_items(&json!({"useRawData": raw}), replies(1)),
                Err(NodeError::Execution(error)) if error.contains("16 MiB")
            ));
        }
    }
}

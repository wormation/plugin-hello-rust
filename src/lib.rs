use serde_json::{Map, Value, json};
use wormation_plugin_sdk::guest::rustmation::node::host::{
    self, HttpRequest, LogLevel,
};
use wormation_plugin_sdk::guest::{self, Context, Descriptor, NodeError, NodeResult, PortItems};

const POSTMAN_ECHO_URL: &str = "https://postman-echo.com/post";
const MAX_ECHO_ITEMS: usize = 10;

struct HelloRust;

impl guest::exports::rustmation::node::node::Guest for HelloRust {
    fn descriptors() -> Vec<Descriptor> {
        vec![Descriptor {
            kind: "example.hello-rust".into(),
            display_name: "Hello World (Rust)".into(),
            category: "Examples".into(),
            description: "Formats a greeting using host-rendered fields, dynamic ports, and an optional Postman Echo call.".into(),
            icon: "message-square".into(),
            inputs: vec!["main".into()],
            outputs: vec!["main".into()],
            dynamic_outputs: true,
            config_schema: json!({
                "fields": [
                    {
                        "name": "mode",
                        "label": "Greeting mode",
                        "type": "select",
                        "default": "standard",
                        "options": [
                            {"value": "standard", "label": "Standard"},
                            {"value": "custom", "label": "Custom"}
                        ]
                    },
                    {
                        "name": "greeting",
                        "label": "Custom greeting",
                        "type": "string",
                        "default": "Hello",
                        "placeholder": "Welcome",
                        "showIf": {"mode": ["custom"]}
                    },
                    {
                        "name": "note",
                        "label": "Note",
                        "type": "text",
                        "default": "",
                        "placeholder": "Optional note added to each item"
                    },
                    {
                        "name": "repeat",
                        "label": "Repeat count",
                        "type": "number",
                        "default": 1
                    },
                    {
                        "name": "uppercase",
                        "label": "Uppercase",
                        "type": "boolean",
                        "default": false
                    },
                    {
                        "name": "extraFields",
                        "label": "Extra fields",
                        "type": "keyValue",
                        "default": []
                    },
                    {
                        "name": "splitUnnamed",
                        "label": "Route unnamed items separately",
                        "type": "boolean",
                        "default": false
                    },
                    {
                        "name": "callPostmanEcho",
                        "label": "Send to Postman Echo",
                        "type": "boolean",
                        "default": false
                    }
                ]
            })
            .to_string(),
        }]
    }

    fn output_ports(_kind: String, config: String) -> Vec<String> {
        let split = serde_json::from_str::<Value>(&config)
            .ok()
            .and_then(|value| value.get("splitUnnamed").and_then(Value::as_bool))
            .unwrap_or(false);
        if split {
            vec!["main".into(), "unnamed".into()]
        } else {
            vec!["main".into()]
        }
    }

    fn execute(_kind: String, ctx: Context) -> Result<NodeResult, NodeError> {
        let config_value = guest::parse_config(&ctx)?;
        let config = config_value
            .as_object()
            .ok_or_else(|| NodeError::Config("config must be a JSON object".into()))?;

        let mode = match config.get("mode") {
            None | Some(Value::Null) => "standard",
            Some(Value::String(value)) if value == "standard" || value == "custom" => value,
            _ => return Err(NodeError::Config("mode must be 'standard' or 'custom'".into())),
        };

        let prefix = if mode == "custom" {
            match config.get("greeting") {
                Some(Value::String(value)) if !value.trim().is_empty() => value.trim(),
                _ => {
                    return Err(NodeError::Config(
                        "greeting must be a non-empty string".into(),
                    ));
                }
            }
        } else {
            "Hello"
        };

        let note = match config.get("note") {
            None | Some(Value::Null) => None,
            Some(Value::String(value)) => {
                let trimmed = value.trim();
                if trimmed.is_empty() {
                    None
                } else {
                    Some(trimmed.to_owned())
                }
            }
            _ => return Err(NodeError::Config("note must be a string".into())),
        };

        let repeat = parse_repeat(config.get("repeat"))?;
        let uppercase = parse_bool(config.get("uppercase"), "uppercase")?;
        let extras = parse_extra_fields(config.get("extraFields"))?;
        let split_unnamed = parse_bool(config.get("splitUnnamed"), "splitUnnamed")?;
        let call_postman_echo = parse_bool(config.get("callPostmanEcho"), "callPostmanEcho")?;
        let credential_configured = config
            .get("credential")
            .and_then(Value::as_str)
            .is_some_and(|value| !value.trim().is_empty());

        let items: Vec<Value> = match ctx.inputs.iter().find(|input| input.port == "main") {
            Some(main) => serde_json::from_str(&main.items)
                .map_err(|error| NodeError::Execution(error.to_string()))?,
            None => Vec::new(),
        };

        if call_postman_echo && items.len() > MAX_ECHO_ITEMS {
            return Err(NodeError::Config(format!(
                "callPostmanEcho supports at most {MAX_ECHO_ITEMS} items per run"
            )));
        }

        host::log(
            LogLevel::Info,
            &format!(
                "Processing {} item(s) in {mode} mode (postman_echo={call_postman_echo})",
                items.len()
            ),
        );

        let mut main_items = Vec::new();
        let mut unnamed_items = Vec::new();

        for mut item in items {
            let object = item
                .as_object_mut()
                .ok_or_else(|| NodeError::Execution("expected an object item".into()))?;

            let (has_name, name) = match object.get("name").and_then(Value::as_str) {
                Some(raw) if !raw.trim().is_empty() => (true, raw.trim().to_owned()),
                _ => (false, "world".to_owned()),
            };

            let single = format!("{prefix} {name}");
            let mut message = std::iter::repeat_n(single.as_str(), repeat)
                .collect::<Vec<_>>()
                .join(", ");
            if uppercase {
                message = message.to_uppercase();
            }

            object.insert("message".into(), Value::String(message.clone()));
            object.insert(
                "credentialConfigured".into(),
                Value::Bool(credential_configured),
            );
            if let Some(ref note_text) = note {
                object.insert("note".into(), Value::String(note_text.clone()));
            }
            if !extras.is_empty() {
                object.insert("extras".into(), Value::Object(extras.clone()));
            }

            if call_postman_echo {
                let echo = call_echo(&message, &name, note.as_deref(), &extras)?;
                object.insert("echo".into(), echo);
            }

            if split_unnamed && !has_name {
                unnamed_items.push(item);
            } else {
                main_items.push(item);
            }
        }

        let mut outputs = vec![PortItems {
            port: "main".into(),
            items: serde_json::to_string(&main_items)
                .map_err(|error| NodeError::Execution(error.to_string()))?,
        }];
        if split_unnamed {
            outputs.push(PortItems {
                port: "unnamed".into(),
                items: serde_json::to_string(&unnamed_items)
                    .map_err(|error| NodeError::Execution(error.to_string()))?,
            });
        }
        Ok(NodeResult::Output(outputs))
    }
}

fn parse_bool(value: Option<&Value>, name: &str) -> Result<bool, NodeError> {
    match value {
        None | Some(Value::Null) => Ok(false),
        Some(Value::Bool(flag)) => Ok(*flag),
        _ => Err(NodeError::Config(format!("{name} must be a boolean"))),
    }
}

fn parse_repeat(value: Option<&Value>) -> Result<usize, NodeError> {
    let invalid = || NodeError::Config("repeat must be an integer between 1 and 5".into());
    match value {
        None | Some(Value::Null) => Ok(1),
        Some(Value::Number(number)) => {
            if let Some(count) = number.as_u64() {
                if (1..=5).contains(&count) {
                    return Ok(count as usize);
                }
            } else if let Some(float) = number.as_f64() {
                if float.is_finite() && float.fract() == 0.0 && (1.0..=5.0).contains(&float) {
                    return Ok(float as usize);
                }
            }
            Err(invalid())
        }
        _ => Err(invalid()),
    }
}

fn parse_extra_fields(value: Option<&Value>) -> Result<Map<String, Value>, NodeError> {
    let invalid = || {
        NodeError::Config("extraFields must be an array of {name, value} string pairs".into())
    };
    let Some(value) = value else {
        return Ok(Map::new());
    };
    if value.is_null() {
        return Ok(Map::new());
    }
    let entries = value.as_array().ok_or_else(invalid)?;
    let mut extras = Map::new();
    for entry in entries {
        let object = entry.as_object().ok_or_else(invalid)?;
        let name = object.get("name").and_then(Value::as_str).ok_or_else(invalid)?;
        let field_value = object
            .get("value")
            .and_then(Value::as_str)
            .ok_or_else(invalid)?;
        let key = name.trim();
        if !key.is_empty() {
            extras.insert(key.to_owned(), Value::String(field_value.to_owned()));
        }
    }
    Ok(extras)
}

fn call_echo(
    message: &str,
    name: &str,
    note: Option<&str>,
    extras: &Map<String, Value>,
) -> Result<Value, NodeError> {
    let mut payload = Map::new();
    payload.insert("message".into(), Value::String(message.to_owned()));
    payload.insert("name".into(), Value::String(name.to_owned()));
    if let Some(note_text) = note {
        payload.insert("note".into(), Value::String(note_text.to_owned()));
    }
    if !extras.is_empty() {
        payload.insert("extras".into(), Value::Object(extras.clone()));
    }
    let body = serde_json::to_vec(&Value::Object(payload))
        .map_err(|error| NodeError::Execution(error.to_string()))?;

    let response = host::http_fetch(&HttpRequest {
        method: "POST".into(),
        url: POSTMAN_ECHO_URL.into(),
        headers: vec![
            ("content-type".into(), "application/json".into()),
            ("accept".into(), "application/json".into()),
        ],
        body: Some(body),
    })
    .map_err(NodeError::Execution)?;

    if !(200..300).contains(&response.status) {
        return Err(NodeError::Execution(format!(
            "Postman Echo returned HTTP {}",
            response.status
        )));
    }

    let parsed: Value = serde_json::from_slice(&response.body)
        .map_err(|_| NodeError::Execution("Postman Echo returned invalid JSON".into()))?;
    let body_obj = parsed
        .as_object()
        .ok_or_else(|| NodeError::Execution("Postman Echo returned invalid JSON".into()))?;

    let url = body_obj
        .get("url")
        .and_then(Value::as_str)
        .unwrap_or(POSTMAN_ECHO_URL);
    let data = body_obj
        .get("json")
        .filter(|value| !value.is_null())
        .or_else(|| body_obj.get("data"))
        .cloned()
        .unwrap_or(Value::Null);
    let headers = body_obj
        .get("headers")
        .filter(|value| value.is_object())
        .cloned()
        .unwrap_or_else(|| Value::Object(Map::new()));

    Ok(json!({
        "status": response.status,
        "url": url,
        "data": data,
        "headers": headers,
    }))
}

guest::export!(HelloRust with_types_in guest);

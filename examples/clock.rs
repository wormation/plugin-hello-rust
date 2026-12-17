use wormation_plugin_sdk::guest_v3::{self as api, *};

struct Clock;

impl api::exports::wormation::node::node::Guest for Clock {
    fn descriptors() -> Vec<Descriptor> {
        vec![Descriptor {
            kind: "example.clock".into(),
            display_name: "Clock".into(),
            category: "Examples".into(),
            description: "Read execution time".into(),
            icon: "clock".into(),
            inputs: vec!["main".into()],
            outputs: vec!["main".into()],
            dynamic_outputs: false,
            config_schema: r#"{"fields":[]}"#.into(),
            automatic_retry: false,
            requires: vec![Capability::Clock],
        }]
    }

    fn output_ports(_: String, _: String) -> Vec<String> {
        vec!["main".into()]
    }

    fn execute(_: String, ctx: Context) -> Result<NodeResult, NodeError> {
        let ms = host::now_ms().map_err(NodeError::Execution)?;
        let mut rows = Vec::new();
        for port in ctx.inputs {
            let items: Vec<serde_json::Value> = serde_json::from_str(&port.items)
                .map_err(|_| NodeError::Execution("invalid input".into()))?;
            for index in 0..items.len() {
                rows.push(Outcome::Item(OutputItem {
                    port: "main".into(),
                    item: serde_json::json!({"ms":ms}).to_string(),
                    origin: Some(Source {
                        port: port.port.clone(),
                        index: index as u32,
                    }),
                }));
            }
        }
        Ok(NodeResult::Output(rows))
    }
}

api::export_v3!(Clock with_types_in api);

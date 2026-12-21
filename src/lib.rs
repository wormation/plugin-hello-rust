//! A Wormation node is a library. Start at descriptors() for setup or execute() for a run.
use serde_json::{Value, json};
use wormation_plugin_sdk::forms::{Field, schema};
use wormation_plugin_sdk::guest::exports::wormation::node::node::Guest;
use wormation_plugin_sdk::guest::{self, Context, Descriptor, NodeError, NodeResult};

// Share the default between the editor and runs that omit the setting.
const DEFAULT_GREETING: &str = "Hello";

struct HelloRust;

impl Guest for HelloRust {
    /// Discovery: tell Wormation how to display and configure this node.
    fn descriptors() -> Vec<Descriptor> {
        // The first argument is the saved JSON key; the second is the editor label.
        let greeting = Field::text("greeting", "Greeting")
            .description("Text to put before each name.")
            .default_value(DEFAULT_GREETING)
            .required(true)
            .render();

        vec![Descriptor {
            kind: "example.hello-rust".into(), // Must match manifest.toml.
            display_name: "Hello World (Rust)".into(),
            category: "Data".into(), // Palette section for item transforms.
            description: "Writes a greeting to each item's message field.".into(),
            icon: "plugin:hello".into(), // Defined under [icons] in manifest.toml.
            inputs: vec!["main".into()],
            outputs: vec!["main".into()],
            dynamic_outputs: false,
            // Validate the form we defined above, then encode it for the host.
            config_schema: schema(json!({"fields": [greeting]}))
                .expect("valid greeting form")
                .to_string(),
        }]
    }

    /// Required by Guest. With dynamic_outputs off, the host uses outputs directly.
    fn output_ports(_kind: String, _config: String) -> Vec<String> {
        vec!["main".into()]
    }

    /// Execution: read settings once, then transform every item in input order.
    fn execute(_kind: String, ctx: Context) -> Result<NodeResult, NodeError> {
        // CLI callers can bypass the editor. Report bad settings as config errors.
        let config = guest::parse_config(&ctx)?;
        let config = config
            .as_object()
            .ok_or_else(|| NodeError::Config("config must be an object".into()))?;
        let greeting = match config.get("greeting") {
            None => DEFAULT_GREETING,
            Some(Value::String(text)) if !text.trim().is_empty() => text.trim(),
            _ => {
                return Err(NodeError::Config(
                    "greeting must be a non-empty string".into(),
                ));
            }
        };

        // Each port carries a JSON array. A missing input produces no greetings.
        let Some(input) = ctx.inputs.iter().find(|input| input.port == "main") else {
            return guest::main(vec![]);
        };
        let mut items: Vec<Value> = serde_json::from_str(&input.items)
            .map_err(|error| NodeError::Execution(error.to_string()))?;

        // Customize this loop first. Updating each object preserves its other fields.
        for item in &mut items {
            let object = item
                .as_object_mut()
                .ok_or_else(|| NodeError::Execution("expected an object item".into()))?;
            let name = object
                .get("name")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .unwrap_or("world");
            object.insert("message".into(), format!("{greeting} {name}").into());
        }

        // The SDK serializes the array and labels the output port "main".
        guest::main(items)
    }
}

// Export these methods through the SDK's WebAssembly interface.
guest::export!(HelloRust with_types_in guest);

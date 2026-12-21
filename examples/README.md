# Map HTTP responses to items

[http_items.rs](http_items.rs) runs natively using [local replies](http-items.json).
It makes no network calls and stays outside `plugin.wasm`. Run these commands
from the repository root:

```sh
cargo run --locked --example http_items
cargo test --locked --example http_items
```

To reuse the mapping in an HTTP integration, include `output_field()` in
the descriptor's `fields` array. Validate the settings before sending requests
by passing a lazy iterator:

```rust
let port = response_items(&config, requests.iter().map(host::http_fetch))?;
Ok(NodeResult::Output(vec![port]))
```

| Response | `main` by default |
| --- | --- |
| `{"id":7,"body":"note"}` | `[{"id":7,"body":"note"}]` |
| `[{"id":1},2,null,[3]]` | `[{"id":1},{"value":2},{"value":null},{"value":[3]}]` |
| `[]` | `[]` |
| `null` or an empty response | `[{}]` |
| `false` | `[{"value":false}]` |

**Raw data (full response)** (`useRawData: true`) returns one
`{status, headers, body}` per successful request, even for an empty list.
The default is `false`. The example stops on a failed request, invalid JSON
or more than 100,000 items or 16 MiB of serialized output across requests.
Check service-specific errors even on HTTP 200. Let the worker inject
credentials and avoid logging responses.

Changing the default response shape of a published integration requires a
new major version. In a draft, check expressions such as `{{ $json.id }}` and
downstream action counts for multiple results and empty arrays.

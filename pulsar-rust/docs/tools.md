# Tools

Tools are what an agent can call through [MCP](mcp.md). Every resource has built-in tools; an app adds its own with a
small typed API.

## Built-in tools

For a resource with the key `cars`:

| Tool | Does | Needs |
|---|---|---|
| `cars_search` | the list page's search and filters, 25 per page | `view_any` |
| `cars_get` | one record, with the detail page's values | `view_any`, then `view` |
| `cars_create` | the create form | `create` |
| `cars_update` | the edit form, with only the given fields | `view_any`, then `update` |
| `cars_delete` | the delete button | `view_any`, then `delete` |
| `cars_take_out_of_rotation` | one tool per action | `view_any` and the action gate |

Dashes in keys become underscores. Input schemas come from the fields: a required field is required on create, a
select lists its options, a belongs-to takes an id. Media and morph-to fields aren't in tool schemas. `scope`,
policies, validation, defaults and events run exactly as in the UI.

A tool answers a list of blocks: `text`, `record`, `records`, or on failure one `error` block with
`The given data was invalid.` (and every message per field), `This action is unauthorized.` or
`No car has the id 4.`

## Custom tools

```rust
#[derive(Deserialize)]
pub struct AvailableCars {
    from: Date,
    to: Date,
    location_id: Option<u64>,
}

pub struct FindAvailableCars;

impl panel::Tool for FindAvailableCars {
    type User = User;
    type Input = AvailableCars;

    const NAME: &'static str = "find_available_cars";
    const TITLE: &'static str = "Find available cars";
    const DESCRIPTION: &'static str = "List the cars with no reservation or unavailability between two dates.";
    const READ_ONLY: bool = true;

    fn schema() -> panel::schema::Object {
        panel::schema::object()
            .date("from", "The first day the car is needed.")
            .date("to", "The last day the car is needed.")
            .integer("location_id", "Only cars at this location.")
            .optional()
    }

    async fn handle(user: User, input: AvailableCars) -> laravel::Result<Vec<Value>> {
        let filters = [("available_from", input.from.to_string()), ("available_to", input.to.to_string())];

        Ok(vec![panel::search_records::<CarsResource>(&user, "", &filters, 1).await?])
    }
}
```

Register it with `.tool::<FindAvailableCars>()` **before** `.permissions::<C>()`, which generates the permission
`use find_available_cars` for it.

- `NAME` matches `^[a-z][a-z0-9_]{0,63}$` and is unique among all tools; the panel checks at boot.
- `schema()` declares the input: `string`, `integer`, `number`, `boolean` and `date`; `.optional()` makes the last
  property optional. It writes the same JSON Schema the Go package does.
- A missing required field answers `The {name} field is required.`; a value of the wrong type
  `The {name} field is invalid.`
- `READ_ONLY` lets the assistant run the tool without asking the admin to confirm, and tells MCP clients it changes
  nothing. Leave it off for anything that writes.
- `features()` returns resource keys. On those resources' pages, the assistant is told the tool is featured there.
- `can()` decides who may use the tool; with the permission integration it also needs `use {name}`.
- `panel::text` and `panel::search_records` build blocks; `search_records` runs a resource's own search, so its scope
  and filters apply.

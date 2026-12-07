# Tools

Tools are what an agent can call through [MCP](mcp.md). Every resource has built-in tools; an app adds its own with a
small typed API.

## Built-in tools

For a resource with the key `cars`:

| Tool | Does | Needs |
|---|---|---|
| `cars_search` | the list page's search and filters, 25 per page | `ViewAny` |
| `cars_get` | one record, with the detail page's values | `ViewAny`, then `View` |
| `cars_create` | the create form | `Create` |
| `cars_update` | the edit form, with only the given fields | `ViewAny`, then `Update` |
| `cars_delete` | the delete button | `ViewAny`, then `Delete` |
| `cars_take_out_of_rotation` | one tool per action | `ViewAny` and the action gate |

Dashes in keys become underscores. Input schemas come from the fields: a required field is required on create, a
select lists its options, a belongs-to takes an id. Media and morph-to fields aren't in tool schemas. `Scope`,
policies, validation, defaults and events run exactly as in the UI.

A tool answers a list of blocks: `text`, `record`, `records`, or on failure one `error` block with
`The given data was invalid.` (and every message per field), `This action is unauthorized.` or
`No car has the id 4.`

## Custom tools

```go
type AvailableCars struct {
	From       date.Date `json:"from" panel:"The first day the car is needed."`
	To         date.Date `json:"to" panel:"The last day the car is needed."`
	LocationID *int64    `json:"location_id" panel:"Only cars at this location."`
}

var FindAvailableCars = panel.Tool[AvailableCars, models.User]{
	Name:        "find_available_cars",
	Title:       "Find available cars",
	Description: "List the cars with no reservation or unavailability between two dates.",
	ReadOnly:    true,
	Features:    []string{"cars", "reservations"},
	Handle: func(ctx context.Context, as *models.User, input AvailableCars) ([]panel.Block, error) {
		filters := map[string]string{"available_from": input.From.String(), "available_to": input.To.String()}
		records, err := panel.SearchRecords(ctx, admin.Cars, "", filters, 1)

		return []panel.Block{records}, err
	},
}

options.Tools = []panel.ToolDefinition{FindAvailableCars}
```

- `Name` matches `^[a-z][a-z0-9_]{0,63}$` and is unique among all tools; the panel checks at boot.
- The schema comes from the input struct: `json` names, `panel` descriptions, strings, integers, numbers, booleans,
  `date.Date` and slices. A pointer or `omitempty` field is optional.
- A missing required field answers `The {name} field is required.`; a value of the wrong type
  `The {name} field is invalid.`
- `ReadOnly` lets the assistant run the tool without asking the admin to confirm, and tells MCP clients it changes
  nothing. Leave it off for anything that writes.
- `Features` lists resource keys. On those resources' pages, the assistant is told the tool is featured there.
- `Can` decides who may use the tool. With the permission integration, each tool also needs the generated
  permission `use {name}`; list your tools in `permission.Config.Tools` too, so seeding knows them.
- `panel.TextBlock` and `panel.SearchRecords` build blocks; `SearchRecords` runs a resource's own search, so its
  scope and filters apply.

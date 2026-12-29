# Request

`read` returns an item as JSON; `edit` patches that JSON and `create` takes it. Fields left out keep their default.

```json
{
  "kind": "request",
  "name": "Create order",
  "method": "POST",
  "url": "{{base}}/orders/:id",
  "params": [{ "name": "page", "value": "1", "enabled": true }],
  "pathParams": [{ "name": "id", "value": "42" }],
  "headers": [{ "name": "Accept", "value": "application/json" }],
  "body": { "type": "json", "text": "{\"sku\": \"A1\"}" },
  "scripts": { "beforeRequest": "", "afterResponse": "" },
  "description": "Markdown"
}
```

- `url` holds no query string: every `?key=value` goes into `params`.
- Body `type`: `none`, `json`, `xml`, `html`, `javascript`, `text` (use `text`), `form` (use `form`: rows of name and value), `multipart` (use `parts`), `graphql` (use `query` and `variables`), `file`.
- Folders and collections: `{ "kind": "folder", "name": "Orders", "children": [ ...items ] }`. A collection also takes `variables`, `headers`, `auth`, `scripts`.
- You create and edit requests, folders, collections and environments. Of anything else, such as a mock or a dataset, only the name and description.
- Environments: `{ "kind": "environment", "name": "Staging", "variables": [{ "name": "base", "value": "https://..." }] }`.

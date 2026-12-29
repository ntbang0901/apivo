# Checks

`checks` is a table of assertions without code, on a request, folder or collection.

```json
[
  { "check": "status", "is": "equals", "value": "200" },
  { "check": "time", "is": "below", "value": "800" },
  { "check": "json", "path": "$.items[0].id", "is": "exists" },
  { "check": "header", "path": "content-type", "is": "contains", "value": "json" }
]
```

`check`: `status`, `time`, `size`, `header`, `cookie`, `body`, `json`, `xpath`, `css`, `schema`, `example`. A range of statuses is written `200..299`. Prefer checks over scripts for simple assertions.

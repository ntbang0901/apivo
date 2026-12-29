# Authorization

`auth` on a request, folder or collection. Leave it out to use the parent's; `{ "type": "none" }` sends none.

- `{ "type": "bearer", "token": "{{token}}" }`
- `{ "type": "basic", "username": "an", "password": "{{password}}" }`
- `{ "type": "apikey", "key": "X-Api-Key", "value": "{{apiKey}}", "in": "header" }`
- `oauth2`, `oauth1`, `digest`, `ntlm`, `awsv4`, `hawk`, `edgegrid`, `jwt` follow the collection format's parameter names.

Never type a secret into a request. Use a variable, and set it with `set_variables` without a value so the user types it. Changing `auth` or an address asks the user every time.

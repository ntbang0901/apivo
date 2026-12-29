# Variables

Write `{{name}}` in addresses, headers, bodies and auth. Higher wins: environment, then collection, then globals.

- `variables` lists what an item can use and where each comes from.
- `set_variables` sets values. A variable marked `secret` keeps its value on this machine only; leave `value` out and the user types it in the app.
- `{{vault:name}}` reads the user's vault when sending.
- A secret only goes to addresses the user has sent it to before; a new address asks them. Changing a variable an address is written with asks every time.

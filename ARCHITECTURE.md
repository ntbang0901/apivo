# Architecture

apivo has three layers:

- **Engine**: Rust crates that read collections, resolve variables, sign, send and run scripts. The app and the command line share them.
- **App core**: `crates/service` and the crates that store and convert data. It does not know where the interface runs.
- **Interface**: React and TypeScript in `app/src`. It displays, and asks the core for everything else.

The same interface runs in two places: the Tauri window (`app/src-tauri`), or a browser connected through `crates/bridge`, which development and the end-to-end tests use.

The product is called apivo, and every package under `crates/` is called `apivo-<folder>`. It was called `s1post` before; see [names from before the rename](#names-from-before-the-rename).

## Crates

### Engine

| Crate | Job |
|---|---|
| `core` | Types shared by the others: request, response, headers, variables, cookies |
| `model` | The collection model the engine runs: reads and writes collection and environment JSON, substitutes variables, turns the typed URL into the sent one |
| `dynamic` | Dynamic variables such as `{{$guid}}`, and functions applied to variables |
| `cookies` | Cookie jar following RFC 6265 |
| `http` | The HTTP client: connections, TLS, proxies, HTTP/1.1, HTTP/2, redirects, decompression, timings |
| `socket` | WebSocket framing over a connection that has already switched protocols |
| `grpc` | gRPC without network or files: `.proto` definitions, protobuf JSON, frames, status, reflection |
| `grpc-call` | gRPC calls over the HTTP/2 connection of `http` |
| `auth` | Request signing for each kind of authorization. Sends nothing |
| `oauth` | Builds OAuth 2.0 token requests and reads the answers. Sends nothing |
| `webapi` | `URL`, `crypto`, `Buffer`, streams and Node-style modules for scripts |
| `script` | Runs scripts in QuickJS. A script reaches the network, files or secrets only through the host that runs it |
| `inspect` | Reads and formats response content, filters it, compares two versions |
| `runner` | Ties the engine together into one run, reports through events and masks secrets |

`http`, `auth`, `cookies` and `script` do not depend on each other. They meet in `runner`.

### App

| Crate | Job |
|---|---|
| `service` | Everything the interface asks for |
| `store` | The shape of each item and how it is written as YAML. The only crate that writes those files |
| `local` | Data that stays on this machine, in one SQLite file |
| `agent` | What an AI agent may do: its tools, permissions, JSON Patch and the private line to the app. No network, no files |
| `shared` | Workspace work the app and the command line must do identically, secrets above all |
| `exchange` | Import, export and code generation |
| `spec` | Builds collections from OpenAPI, Swagger, RAML, WSDL and WADL |
| `dataset` | Loads CSV, JSON and spreadsheets into SQLite tables that can be queried with SQL |
| `keystore` | Reads values from external secret stores and keeps them in memory |
| `mock` | Mock server answering with saved examples or scripts |
| `monitor` | Computes when a schedule is due and keeps the machine awake while it runs |
| `scan` | Finds credentials left in plain text. Never returns the value it found |
| `git` | Runs the user's own `git`, without repository hooks or prompts |
| `report` | HTML and JUnit report templates |
| `cli` | The `apivo` command |
| `bridge` | A local HTTP door to `service` for a browser. It listens on this machine only and needs a token made at every start |
| `testkit` | Small test servers |

The desktop program in `app/src-tauri` is also the `apivo` command when it is started under that name. It is the only package that depends on Tauri.

### Sync and server

| Crate | Job |
|---|---|
| `wire` | Message and error shapes, and the rules for accepting a change. Shared by client and server |
| `sync` | The client side of syncing, as a state machine that opens no file and no connection itself |
| `remote` | Talks to a server: sign in, push, pull, wait for news, pin its certificate |
| `access` | The only place that decides who may do what |
| `server` | The `apivo-server` program |

## One door into the core

The interface calls `call('group.action', params)` from `app/src/engine`. In Rust the call reaches `App::call` in `crates/service/src/app.rs`, which finds the route of that name. Routes live in `crates/service/src/domain`.

| | Tauri window | Browser |
|---|---|---|
| Call | the `call` command | `POST /rpc` |
| Events | the `engine` event | `GET /events` |
| Large content | the `s1blob` scheme | `GET /blob/…` |

The TypeScript types in `app/src/engine/api.ts` are generated from the Rust types with `pnpm bindings`, and a test fails when they are out of date. The core announces changes, such as a file edited by another program, as events.

## AI agents

`apivo mcp` speaks MCP over stdio (both protocol generations). It carries each tool call over a Unix socket to the running app, and runs it itself when the app is closed. The app opens no network port; the socket is readable by its owner only, and both ends check the user.

Tools live in `crates/agent` and are carried out in `service/src/domain/agent`, through one door, `App::call_tool`.

- Everything an agent reads passes through one covering step that knows the workspace's secrets.
- Changes are asked about as the connection's level says. Addresses, authorization and settings are asked every time.
- A secret goes to an address only after the user sent it there or agreed to. This is recorded on this machine, never in the workspace.
- A script an agent wrote runs sealed until the user reviews it: it sees `•••` for secrets, cannot open the vault and only reaches addresses already used. Until then sync keeps it on this machine, and `apivo run` and `apivo send` refuse it.
- Each turn is journalled before it is carried out, so it can be undone, keeping later edits by the user.
- The `agents` key of the workspace file can only tighten these limits.

These cover the tools only: an agent that can run commands on the computer can also run `apivo` itself.

## A request, from Send to response

1. The interface takes the request as it is in the editor, saved or not, asks whatever must be asked first, and calls `request.send`.
2. `service` builds a plan (`domain/request/plan.rs`). The engine receives the whole collection, because a script may run other requests. Variables are merged from the workspace files, the local values of this machine and the vault.
3. `runner` runs it (`runner/src/item.rs`): pre-request scripts, variable substitution, body, token, signature, send, then post-response scripts and tests. When the server asks for it, as Digest and NTLM do, it signs and sends again.
4. `http` follows redirects, picks a proxy, sets up TLS and speaks HTTP/1.1 or HTTP/2.
5. While the run goes on, `service` turns engine events into console lines with secrets masked.
6. The interface gets a report without the body. The body stays in Rust and is fetched in pieces when it is shown.

The command line uses the same `runner`, with its own listener that writes to the terminal and to report files. It does not go through `service`, except for monitors.

Checks entered in the table of a request, folder or collection have no engine of their own. They are turned into script tests when the collection is handed to the engine, so every way of running behaves the same.

## Data

### Workspace

A workspace is a folder that can go into Git.

```text
<workspace>/
  apivo.yaml               format version, ID, name
  globals.yaml             global variables
  collections/<name>/
    collection.yaml        shared variables, authorization, headers, scripts
    <request>.yaml         one request with its saved examples
    <folder>/folder.yaml
  environments/<name>.yaml
  datasets/<name>.yaml     sources and saved views
  mocks/<name>/mock.yaml
  monitors/<name>.yaml     what to run and when
  proto/                   .proto files used by gRPC requests
```

Values of secret variables are never written here: `store` removes them just before writing.

### This machine

History, cookies, local variable values, secrets, the vault, run results and settings are in `apivo.db` in the app data folder (`dev.apivo.desktop` under the usual place of the system). `APIVO_DATA` points somewhere else. Secrets, local values and the vault are encrypted with AES-256-GCM. The key is a file in the same folder that only its owner can read.

## Sync

The workspace stays a folder of files. Syncing only reads and writes them, one background task per connected workspace.

One round (`crates/sync`, driven by `crates/service/src/domain/sync`):

1. Send again the pack still waiting from last time, if any.
2. Pull all news from the server.
3. Merge it three ways: the version last synced, the local files and the server's copy.
4. Record what is about to be written, write the files, then record the new base. A round cut short is picked up safely.
5. Pack what still differs and push it.

- Where both sides changed the same thing, the user is asked and chooses.
- Content travels as written in the file, so keys this version does not know are kept.
- Values of secret variables are not sent, and the server refuses them.
- When many items have vanished and the app did not delete them, sync stops and asks before removing them from the server.

`apivo-server` is one executable with one data folder: `server.yaml`, the SQLite databases, large content in `blobs/` named by SHA-256, its key and its certificate. It serves HTTPS with a self-signed certificate that the app pins from the invite link, with your own certificate, or plain HTTP behind a proxy that handles TLS. It keeps items as JSON and does not depend on `store`, so an older server keeps kinds of item that a newer app adds. Content is not encrypted on the server's disk. Each start opens a new epoch, which lets a client notice that the server was restored from an older copy.

`setup` makes the owner; `apivo-server member` makes the other accounts, writing to the same database while the server runs. A new member chooses their password with a one-time code. Releases carry static Linux builds and `deploy/server/compose.template.yaml` filled in by `deploy/server/render.py` with their checksums.

Every route states which key it needs when it is built; `apivo-server doors` lists them and `/api/v1/openapi.json` describes them.

## Tests

| Command | What it covers |
|---|---|
| `cargo test` | Every crate except the desktop window. Test servers listen on 127.0.0.1 |
| `pnpm test` in `app/` | Interface logic and components against a fake core |
| `pnpm e2e` in `app/` | The real interface and the real core, in WebKit through `bridge` |
| `pnpm native` in `app/` | The Tauri window itself: IPC, menus, permissions, links |

- `crates/runner`, `crates/script`, `crates/auth` and `crates/model` compare their behavior with recorded fixtures.
- `crates/sync/tests` runs several simulated machines through random sequences of edits, lost connections, interrupted writes and permission changes against the server's real storage. Set `APIVO_SIM` for longer runs.

## Names from before the rename

Files, links, variables and installed commands that carry `s1post` are still read, and new ones are written as `apivo`. `apivo_core::brand` holds both names.

- **App data.** On first start the folder `dev.s1post.desktop` is copied to `dev.apivo.desktop` (`local::home`). The database is copied with `VACUUM INTO`, checked against the original and put in place last, so an interrupted copy runs again. Paths into the old folder are rewritten in the copy. The old folder is left as it was. A folder named by `APIVO_DATA` is used as it is, including its `s1post.db`.
- **Workspaces.** A workspace with `s1post.yaml` keeps that file, its `s1post:` key and `.s1post-scan` until the user renames it, because the earlier version looks for them. When a sync or a merge leaves both scan lists, they are read as one and the next change writes one.
- **Installed programs.** Links to the command, launch agents, timers and crontab lines of the earlier name are pointed at the app when it starts. The Linux package also installs `/usr/bin/s1post-app`, because the version being updated relaunches the app by that path.
- **Stored identifiers.** The ignore list and scan results record the header presets of the manifest as `s1post.yaml`, whatever the file is called. No encryption, signature or key derivation includes the app name.
- **Server.** A server set up under the earlier name keeps its data folder.

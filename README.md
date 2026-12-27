<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/assets/apivo-dark.svg">
    <img src=".github/assets/apivo-light.svg" alt="apivo" width="280">
  </picture>
</p>

<p align="center">A native, local-first API client for HTTP, gRPC and WebSocket.</p>

<p align="center">
  <a href="https://ntbang0901.github.io/apivo/">Website</a> ·
  <a href="https://github.com/ntbang0901/apivo/releases">Download</a>
</p>

---

apivo is a desktop app for building, sending and testing API requests. The engine is written in Rust, the window runs on Tauri, and everything you create stays in plain files on your own disk. There is no account to create.

## Features

- **Requests** over HTTP/1.1, HTTP/2, gRPC and WebSocket, with GraphQL bodies, file uploads and a timing breakdown for every phase of the connection
- **Authorization** with API key, Bearer, Basic, Digest, OAuth 1.0a, OAuth 2.0, AWS Signature, AWS SSO, Hawk, NTLM, JWT, ASAP and Akamai EdgeGrid
- **Collections as files**: each request, folder and environment is a readable YAML file, so changes can be reviewed and merged in Git
- **Scripts and tests** in JavaScript, plus a no-code table of checks
- **Collection runs** with iterations, CSV and JSON data files, parallel workers, and HTML or JUnit reports
- **Mock servers** built from saved examples, with scenarios and injected failures
- **Datasets** that turn CSV, JSON and spreadsheets into tables you can query with SQL
- **Secrets** kept in an encrypted vault, and a scanner that finds credentials before you commit them
- **Code snippets** for 38 languages and libraries
- **Import** from cURL, OpenAPI, Swagger, RAML, WSDL, WADL, HAR, `.http` files and other API clients
- **Command line** for running the same collections in CI

## Download

Installers for macOS, Windows and Linux are on the [releases page](https://github.com/ntbang0901/apivo/releases). apivo is in beta, so file formats may still change.

The beta is not signed with a paid certificate, so the first launch needs one extra step:

- **macOS 14 or later**: open the app once, then go to System Settings, Privacy & Security, and choose Open Anyway.
- **Windows 10 and 11**: if SmartScreen appears, choose More info, then Run anyway.
- **Linux**: install the `.deb`, or make the `.AppImage` executable and run it.

## Building from source

You need Rust 1.96, Node.js 24 and pnpm 10, plus the [Tauri system dependencies](https://tauri.app/start/prerequisites/) for your platform.

```sh
cd app
pnpm install
pnpm tauri dev      # run the app in development
pnpm tauri build    # build an installer
```

## Testing

```sh
cargo test          # engine and services
cd app
pnpm test           # interface unit tests
pnpm e2e            # end-to-end tests against the real engine
pnpm lint
```

## Project layout

| Path | Contents |
|---|---|
| `app/src` | Interface: React, TypeScript, CodeMirror |
| `app/src-tauri` | Desktop shell |
| `crates/http`, `grpc`, `grpc-call`, `socket` | Network clients |
| `crates/runner`, `script`, `webapi` | Collection runs and the script sandbox |
| `crates/auth`, `oauth`, `cookies` | Request signing, tokens and the cookie jar |
| `crates/store`, `local` | Workspace files, and data that never leaves the machine |
| `crates/exchange`, `spec` | Import and export |
| `crates/mock`, `dataset`, `scan`, `git`, `report` | Feature crates |
| `crates/service` | The single entry point the interface calls |
| `crates/cli` | Command line |
| `crates/shared` | Workspace logic shared by the app and the command line |
| `crates/server`, `access`, `wire` | Self-hosted sync server |

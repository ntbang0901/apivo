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
- **Monitors** that run a collection on a schedule from your own machine
- **Git** in the app: status, diffs, commits, branches, pull and push
- **Sync** of a workspace between your machines through a server you run yourself. This part is young: the server is built from source and has a single owner account
- **Command line** for running the same collections in CI

## Download

macOS 14 or later, and Linux on 64-bit Intel or AMD:

```sh
curl -fsSL https://ntbang0901.github.io/apivo/install.sh | sh
```

Windows 10 and 11, in PowerShell:

```powershell
irm https://ntbang0901.github.io/apivo/install.ps1 | iex
```

The scripts download the latest release, check it against the published checksum and install it. apivo is in beta, so file formats may still change.

You can also take an installer from the [releases page](https://github.com/ntbang0901/apivo/releases). The beta is not signed with a paid certificate, so a file downloaded in a browser needs one extra step on first launch:

- **macOS 14 or later**: open the app once, then go to System Settings, Privacy & Security, and choose Open Anyway.
- **Windows 10 and 11**: if SmartScreen appears, choose More info, then Run anyway.
- **Linux**: install the `.deb`, or make the `.AppImage` executable and run it.

To uninstall, move `apivo.app` to the Trash on macOS, use Settings, Apps on Windows, or run `sudo apt remove apivo` on Debian and Ubuntu. For the AppImage, delete `~/.local/bin/apivo.AppImage` and `~/.local/share/applications/apivo.desktop`. Your workspaces are left in place.

## Building from source

You need Rust 1.96 (rustup picks it up from `rust-toolchain.toml`), Node.js 24, pnpm 10, Perl and make for OpenSSL, which is compiled from source, and the [Tauri system dependencies](https://tauri.app/start/prerequisites/) for your platform.

```sh
cd app
pnpm install
pnpm tauri dev                            # run the app in development
pnpm tauri build                          # macOS: apivo.app
pnpm tauri build --bundles deb,appimage   # Linux packages
pnpm tauri build --bundles nsis           # Windows installer
```

Builds are written to `target/release`.

The command line and the sync server build on their own:

```sh
cargo build --release -p s1post-cli       # target/release/s1post
cargo build --release -p s1post-server    # target/release/s1post-server
```

To start a server, set up an empty data folder once, then run it. `setup` reads the owner's password, at least 12 characters, from standard input and prints the link the app connects with.

```sh
printf %s "$PASSWORD" | target/release/s1post-server setup --login admin --password-stdin --data ~/s1post-server
target/release/s1post-server serve --data ~/s1post-server
```

It listens on `127.0.0.1:8443`. To reach it from other machines, give `setup` both `--listen` and `--address`; `target/release/s1post-server setup --help` also lists the certificate options.

## Testing

```sh
cargo test                              # engine and app core
cd app
pnpm test                               # interface unit tests
pnpm exec playwright install webkit     # once
pnpm e2e                                # end-to-end tests against the real core
pnpm lint
```

## Project layout

| Path | Contents |
|---|---|
| `app/src` | Interface: React, TypeScript, CodeMirror |
| `app/src-tauri` | Desktop shell |
| `app/tests` | End-to-end tests |
| `crates` | Engine, app core, command line and sync server, in Rust |

[ARCHITECTURE.md](ARCHITECTURE.md) explains what each crate does, how a request travels through them and how sync works.

## Privacy

apivo has no account and no telemetry. It connects to the addresses your requests, scripts and authorization settings name, and to the Git, sync, mock and secret services you set up yourself. Apart from that, it asks this project's website whether a new version is available. You can turn that off in Settings, About.

## Code signing policy

Releases are built from this repository by GitHub Actions or by the maintainer, and every update is signed with the project's own key. The Windows installer does not carry a code signing certificate yet. The project is applying for free code signing by [SignPath.io](https://signpath.io) with a certificate from the [SignPath Foundation](https://signpath.org).

- Author and reviewer: [ntbang0901](https://github.com/ntbang0901)
- Approver of each signed release: [ntbang0901](https://github.com/ntbang0901)

## License

apivo is available under the [Apache License 2.0](LICENSE). Every release lists the licenses of the libraries it includes in `THIRD-PARTY-NOTICES.txt`.

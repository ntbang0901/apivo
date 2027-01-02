// Generated from crates/service. Do not edit: run `pnpm bindings`.

export type Absorb = { 
/**
 * Directory of the receiving workspace.
 */
to: string, collections: boolean, environments: boolean, datasets: boolean, history: boolean, drafts: boolean, };

export type Absorbed = { receipt: Receipt, 
/**
 * Globals with the same name and another value: the receiving workspace keeps its own.
 */
keptGlobals: Array<string>, 
/**
 * Such files with other content in the same place: the receiving workspace keeps its copy.
 */
keptFiles: Array<string>, };

/**
 * Who is signed in to a server.
 */
export type Account = { id: string, login: string, name: string, };

export type AddKeystore = { name: string, config: Config, credentials?: { [key in string]: string }, remember?: boolean, };

export type AddMember = { server: string, login: string, name?: string, role: string, };

export type AddRemote = { url: string, };

export type AddService = { server: string, name: string, 
/**
 * `developer` on the team, or `viewer`, `editor` or `admin` with `workspace`.
 */
role: string, workspace?: string, 
/**
 * One collection of the workspace, for `viewer` or `editor`.
 */
root?: string, };

export type AddVaultItem = { name: string, 
/**
 * Missing leaves it empty, to fill later.
 */
value?: string, note?: string, domains?: Array<string>, };

/**
 * Result of adding several cookies, enough to undo.
 */
export type AddedCookies = { added: Array<CookieSlot>, 
/**
 * Old versions of overwritten cookies.
 */
replaced: Array<CookieView>, skipped: Array<SkippedLine>, };

export type AddedKeystore = { id: string, };

export type AddedVaultItem = { id: string, };

export type AddressText = { text: string, };

export type AdoptHistory = { 
/**
 * ID of the draft.
 */
from: string, 
/**
 * ID of the request just saved.
 */
to: string, };

export type AdoptScratch = { path: string, name: string, };

/**
 * What the person is asked to agree to, told in the app's facts and not the agent's words.
 */
export type AgentAction = { "kind": "connect" } | { "kind": "change", changes: Array<AgentChange>, } | { "kind": "sensitive", changes: Array<AgentChange>, 
/**
 * Where requests go now and where they would go.
 */
moves: Array<AgentMove>, } | { "kind": "send", request: string, method: string, url: string, environment: string | null, 
/**
 * Variables and vault items going with it.
 */
secrets: Array<string>, newPairs: Array<AgentPair>, } | { "kind": "run", 
/**
 * Requests to be sent, every iteration counted.
 */
total: number, 
/**
 * How many use a method that changes data.
 */
changing: number, iterations: number, requests: Array<AgentRunLine>, newPairs: Array<AgentPair>, } | { "kind": "settings", changes: Array<AgentSettingChange>, } | { "kind": "secret", name: string, scope: string, reason: string, };

export type AgentActivity = { turns: Array<AgentTurnView>, working: Array<AgentWorking>, };

/**
 * One item a change touches, before and after, with typed secrets covered.
 */
export type AgentChange = { name: string, kind: Kind | null, what: AgentWhat, before: string, 
/**
 * For a move, the name of the new place. Empty when it goes back to where it was.
 */
after: string, };

export type AgentConflict = { 
/**
 * ID of the journal line, to resolve it.
 */
step: number, name: string, 
/**
 * The parts both changed. Empty when it is about the whole item.
 */
parts: Array<string>, };

export type AgentConnectionView = { workspace: string, 
/**
 * `null` when the app no longer knows that workspace.
 */
workspaceName: string | null, name: string, program: string, 
/**
 * `read`, `ask` or `edit`.
 */
access: string, at: number, };

/**
 * One change, before and after, as YAML with typed secrets covered.
 */
export type AgentDiff = { before: string, after: string, };

/**
 * Requests that would go to another server.
 */
export type AgentMove = { 
/**
 * Empty when the address could not be worked out before.
 */
from: string, to: string, 
/**
 * Names of the secrets going along, in braces.
 */
secrets: Array<string>, };

/**
 * A secret about to go somewhere it never went.
 */
export type AgentPair = { 
/**
 * The variable or vault item, in braces. Empty when the address itself is new.
 */
secret: string, origin: string, };

export type AgentReachView = { 
/**
 * Empty means the address alone.
 */
secret: string, origin: string, at: number, };

export type AgentRunLine = { name: string, method: string, url: string, };

/**
 * A script an agent wrote: sealed until reviewed, or approved since.
 */
export type AgentScriptView = { 
/**
 * Sent back to `agent.review`.
 */
hash: string, 
/**
 * The request, folder or collection holding it.
 */
item: string, name: string, source: string, approved: boolean, 
/**
 * The folders and collection above, so a request can tell which scripts run with it.
 */
above: Array<string>, };

export type AgentSettingChange = { name: string, before: string, after: string, };

export type AgentSettings = { 
/**
 * Off closes the door agents connect through and hides everything about them.
 */
enabled: boolean, 
/**
 * Days to keep a conversation in the chat panel, 0 forever.
 */
keepDays: number, 
/**
 * The buttons that ask an agent, in the Send menu and next to what failed.
 */
quickActions: boolean, };

/**
 * What stands between the user and talking to an agent. Each has one next step.
 */
export type AgentState = "ready" | "missing" | "outdated" | "needsNode" | "needsBridge";

export type AgentStatus = { 
/**
 * `false` on systems where `apivo mcp` cannot reach the app.
 */
supported: boolean, 
/**
 * The program that serves agents, by its full path. `None` when this build ships none.
 */
program: string | null, };

export type AgentStepView = { id: number, 
/**
 * `edit`, `create`, `delete`, `move`, `variable`, `setting` or `send`.
 */
kind: string, item: string, name: string, 
/**
 * `false` while it runs, or when the app closed before it ended.
 */
done: boolean, 
/**
 * `''`, `undone`, `kept` or `conflict`.
 */
state: string, 
/**
 * The parts waiting for a choice.
 */
parts: Array<string>, method: string | null, url: string | null, status: number | null, };

export type AgentTurnView = { id: number, by: string, program: string, startedAt: number, lastAt: number, undone: boolean, steps: Array<AgentStepView>, };

export type AgentWhat = "created" | "changed" | "moved" | "deleted";

/**
 * A call running now.
 */
export type AgentWorking = { session: string, by: string, tool: string, 
/**
 * The item it works on, by name. Empty when the call names none.
 */
about: string, item: string | null, waiting: boolean, };

/**
 * Who to tell when the monitor fails.
 */
export type AlertDoc = { 
/**
 * An operating system notification.
 */
system: boolean, to: Array<string>, 
/**
 * Notify after how many failed runs in a row.
 */
after: number, 
/**
 * How many times at most per failure streak.
 */
most: number, recovered: boolean, 
/**
 * Notify how many days before a certificate expires.
 */
certificateDays: number, };

export type AllowHost = { 
/**
 * Vault item name.
 */
name: string, host: string, };

export type AllowRemoval = { 
/**
 * `true` confirms deletion, on the server too. `false` brings it back.
 */
allow: boolean, };

export type AllowScripts = { id: string, 
/**
 * Exactly the script text the user just read.
 */
sources: Array<string>, };

export type AllowVault = { id: string, 
/**
 * Exactly the items copied, replacing the earlier permission.
 */
names: Array<string>, };

export type AnswerAsk = { id: number, answer: AskAnswer, };

export type AnswerKeystore = { id: string, 
/**
 * An MFA code, password, token or new Secret ID.
 */
value: string, };

export type AnswerWith = "mine" | "theirs" | "picked" | "merged" | "both";

export type Answered = { 
/**
 * Pass back to `sync.undoAnswer`.
 */
undo: string, 
/**
 * The item just created when keeping both.
 */
added: string | null, };

export type Answering = { question: string, take: AnswerWith, 
/**
 * Keys of places taken from the other, when `take` is `picked`.
 */
other?: Array<string>, 
/**
 * YAML the user merged, when `take` is `merged`.
 */
text?: string, 
/**
 * The text the user started merging from. Changes to the file while they merged are kept.
 */
from?: string, };

/**
 * Errors shown directly to the user.
 */
export type ApiError = { code: ErrorCode, message: string, detail: JsonValue | null, };

/**
 * Told to every window when something changes not caused by that window.
 */
export type AppEvent = { "type": "itemsChanged", added: Array<string>, changed: Array<string>, removed: Array<string>, 
/**
 * Order or position in the tree changed.
 */
moved: boolean, } | { "type": "trashChanged" } | { "type": "mockStateChanged", id: string, } | { "type": "monitorsChanged" } | { "type": "monitorRan", monitor: string, point: MonitorPoint, } | { "type": "draftChanged", id: string, 
/**
 * The window that wrote it, so it need not hear itself.
 */
window: string | null, } | { "type": "workspaceChanged" } | { "type": "workspacesChanged" } | { "type": "workspaceMoved", path: string, } | { "type": "workspaceLost" } | { "type": "workspaceRemoved" } | { "type": "sending", send: string, 
/**
 * `host:port` being connected to. `null` once connected and waiting for the server.
 */
connecting: string | null, } | { "type": "readingStore", send: string, store: string, done: boolean, } | { "type": "receiving", send: string, 
/**
 * Name of the response in memory.
 */
id: string, 
/**
 * Increases when the server is asked again, such as Digest: drop what was read.
 */
turn: number, status: number, bytes: number, 
/**
 * Complete SSE events.
 */
events: number, 
/**
 * Fully received; the send only runs post-response scripts now.
 */
done: boolean, } | { "type": "cloneProgress", job: string, stage: CloneStage, 
/**
 * Percentage of this phase.
 */
percent: number, } | { "type": "valuesChanged", scopes: Array<string>, } | { "type": "cookiesChanged" } | { "type": "tokensChanged" } | { "type": "loginChanged", login: LoginView, } | { "type": "envFilesChanged" } | { "type": "settingsChanged" } | { "type": "historyAdded", entry: HistoryEntry, } | { "type": "historyChanged" } | { "type": "console", entries: Array<ConsoleEntry>, } | { "type": "vaultChanged" } | { "type": "keystoreSignIn", view: KeystoreSignInView, } | { "type": "asked", ask: Ask, } | { "type": "askClosed", id: number, } | { "type": "runStarted", entry: RunEntry, } | { "type": "runProgress", run: number, rows: Array<RunRow>, counts: RunCounts, 
/**
 * Milliseconds since start.
 */
elapsed: number, 
/**
 * The running request, by position in the run's request list.
 */
now: number | null, } | { "type": "runEnded", entry: RunEntry, } | { "type": "runsChanged" } | { "type": "dataProgress", job: string, source: string, done: number, total: number, } | { "type": "dataReady", dataset: string, source: string, } | { "type": "queryProgress", job: string, rows: number, done: boolean, trouble: DatasetTrouble | null, } | { "type": "dataFilesChanged" } | { "type": "liveChanged", log: string, 
/**
 * Messages received since the last clear, dropped ones included.
 */
total: number, 
/**
 * Sequence number of the latest message, 0 when empty.
 */
last: number, dropped: number, } | { "type": "scanChanged" } | { "type": "scanProgress", job: string, 
/**
 * Workspaces scanned.
 */
done: number, total: number, 
/**
 * ID of the workspace being scanned.
 */
workspace: string, } | { "type": "mocksChanged" } | { "type": "scenarioRenamed", mock: string, from: string, to: string, } | { "type": "mockCalls", run: number, 
/**
 * Empty when too many at once: the UI rereads from the log.
 */
rows: Array<CallRecord>, counts: MockCounts, } | { "type": "socketChanged", session: string, state: SocketState, retry: SocketRetry | null, closed: SocketClosed | null, heartbeat: SocketHeartbeat, step: number, } | { "type": "remotesChanged" } | { "type": "syncChanged", state: LinkState, } | { "type": "agentChanged" } | { "type": "chatChanged", chat: string, } | { "type": "resync" };

export type AppInfo = { version: string, 
/**
 * `macos`, `windows` or `linux`.
 */
platform: string, dataDir: string, 
/**
 * Suggested directory for new workspaces.
 */
workspacesDir: string, 
/**
 * Where the app records its failures.
 */
logFile: string, };

/**
 * App-wide settings. Entries missing from the saved copy take defaults.
 */
export type AppSettings = { 
/**
 * Following the system uses `day_theme` and `night_theme`, otherwise always `fixed_theme`.
 */
theme: ThemeChoice, 
/**
 * Theme used when not following the system. Empty or unknown to this build, the UI takes the
 * default matching `theme`'s light or dark, and keeps the text here.
 */
fixedTheme: string, dayTheme: string, nightTheme: string, language: Language, 
/**
 * Zoom of the whole UI, in percent.
 */
zoom: number, requestLayout: RequestLayout, 
/**
 * The variables table shows one value column, or Initial and Current.
 */
variableColumns: VariableColumns, 
/**
 * Show the method name or icon beside tab names.
 */
tabIcons: boolean, 
/**
 * When out of room wrap tabs onto rows instead of scrolling.
 */
wrapTabs: boolean, 
/**
 * A single click opens a request temporarily; the tab is replaced by another if unchanged.
 */
previewTabs: boolean, 
/**
 * Ask when closing a tab with unsaved changes. Off keeps them as a draft.
 */
confirmClose: boolean, autoSave: boolean, editor: EditorSettings, 
/**
 * Default sending options. Collections, folders and requests can override.
 */
send: SendSettings, 
/**
 * Milliseconds, 0 means no limit.
 */
scriptTimeoutMs: number, 
/**
 * MB, 0 means no limit.
 */
maxResponseMb: number, 
/**
 * Add a `Cache-Control: no-cache` header.
 */
sendNoCache: boolean, response: ResponseSettings, 
/**
 * Name of the header carrying a unique ID per send. Empty sends none.
 */
requestIdHeader: string, files: FileSettings, proxy: ProxySettings, certificates: Array<ClientCertificate>, 
/**
 * PEM file with extra trusted CAs.
 */
caFiles: Array<string>, 
/**
 * Write TLS session keys to this file for Wireshark.
 */
tlsKeyLog: string, 
/**
 * Leaving a gRPC request's address field asks the server for its methods.
 */
grpcReflection: boolean, history: HistorySettings, runs: RunSettings, monitors: MonitorSettings, datasets: DatasetSettings, changes: ChangeSettings, mocks: MockSettings, vault: VaultSettings, 
/**
 * Days to keep deleted things in the trash, 0 forever.
 */
trashDays: number, 
/**
 * Shortcuts the user changed: command name to keys. An empty string disables it.
 */
shortcuts: { [key in string]: string }, 
/**
 * Disable all app shortcuts. Menus and the command palette still work.
 */
shortcutsOn: boolean, 
/**
 * How to listen to the sync server.
 */
syncListen: SyncListen, 
/**
 * Check the release site for a new version. Only asks, never downloads.
 */
checkUpdates: boolean, intro: IntroSettings, agents: AgentSettings, };

export type ApplyImport = { id: string, choices: Array<FileChoice>, };

export type ArchiveWorkspace = { id: string, archived: boolean, };

export type Ask = { id: number, 
/**
 * The collection run that is waiting. `null` for a send.
 */
run: number | null, 
/**
 * The conversation of the chat panel whose agent caused this, so it is asked there.
 */
chat?: string, about: AskAbout, };

export type AskAbout = { "type": "questions", request: string, questions: Array<Asked>, } | { "type": "signIn", 
/**
 * Connection ID.
 */
store: string, storeName: string, 
/**
 * The item needed.
 */
item: string, step: Step, } | { "type": "unlock", 
/**
 * The item needed.
 */
name: string, } | { "type": "script", 
/**
 * Collection name, or request name when it is in no collection.
 */
owner: string, 
/**
 * The request is in no collection.
 */
single: boolean, 
/**
 * Name of the collection, folder or request holding the script.
 */
place: string, 
/**
 * The whole script, for the user to read before deciding.
 */
source: string, phase: ScriptPhase, 
/**
 * The running request.
 */
request: string, action: VaultAction, 
/**
 * The item needed comes first, then others the script mentions.
 */
names: Array<string>, 
/**
 * The place was already always allowed, but not with this script.
 */
changed: boolean, } | { "type": "agent", turn: number, 
/**
 * The name the agent gave itself.
 */
by: string, 
/**
 * The program that started it.
 */
program: string, workspace: string, workspaceName: string, 
/**
 * Offers to allow the same for the rest of the turn.
 */
forTurn: boolean, action: AgentAction, } | { "type": "cookies", owner: string, single: boolean, place: string, source: string, phase: ScriptPhase, request: string, host: string, changed: boolean, };

export type AskAnswer = "once" | "always" | "turn" | "readOnly" | "deny" | { "filled": { [key in string]: string } };

export type Asked = { name: string, 
/**
 * Default value.
 */
default: string | null, 
/**
 * Choose only one of these. Empty allows anything.
 */
options: Array<string>, 
/**
 * Typing is hidden and not remembered.
 */
masked: boolean, };

export type AuditFilter = { actor?: string, act?: string, 
/**
 * Milliseconds since 1970.
 */
from?: number, to?: number, };

export type AuditFormat = "csv" | "json";

export type AuditLine = { seq: number, at: number, team: string | null, actor: string | null, actorName: string | null, credential: string | null, ip: string | null, act: string, place: string, allowed: boolean, 
/**
 * Number of refusals counted within one minute.
 */
times: number, detail: JsonValue, };

export type AuditPage = { lines: Array<AuditLine>, 
/**
 * Pass as `before` for the next page. `null` at the end of the log.
 */
next: number | null, };

/**
 * Authorization type and its parameters, named as in the collection format.
 */
export type AuthDoc = { 
/**
 * `none` means deliberately no authorization. To use the parent's, leave this whole entry
 * empty.
 */
type: string, } & ({ [key in string]: number | string | boolean | Array<JsonValue> | { [key in string]: JsonValue } | null });

/**
 * Where AWS keys come from.
 */
export type AwsKeySource = { "source": "profile", profile: string, } | { "source": "typed", accessKeyId: string, };

/**
 * Without any keys.
 */
export type AwsProfileView = { name: string, region: string | null, 
/**
 * Keys only after signing in through the browser.
 */
needsLogin: boolean, 
/**
 * Why this profile cannot be used.
 */
problem: string | null, };

/**
 * AWS Secrets Manager and Parameter Store.
 */
export type AwsStore = { region: string, keys: AwsKeySource, 
/**
 * ARN or serial number of the MFA device.
 */
mfaSerial: string, roleArn: string, 
/**
 * Replaces the AWS endpoint, for example LocalStack or a VPC endpoint.
 */
endpoint: string, };

export type BackgroundStatus = { 
/**
 * This operating system and build can run in the background.
 */
supported: boolean, on: boolean, 
/**
 * The system really called in the last few minutes.
 */
running: boolean, 
/**
 * Installed files.
 */
file: string | null, 
/**
 * What the user needs to know or still do.
 */
note: string | null, };

/**
 * The daily copies of one server, as this machine has them set up.
 */
export type BackupCopies = { folder: string, keep: number, doneAt: number | null, 
/**
 * Name of the newest copy written here.
 */
file: string | null, 
/**
 * Why the last try brought nothing.
 */
error: string | null, 
/**
 * The server takes the key no more, so nothing comes until it is turned on again.
 */
stopped: boolean, };

export type BackupFile = { name: string, at: number, bytes: number, 
/**
 * What opening it as a restore would came to. `null` when it was not tried.
 */
sound: boolean | null, };

export type BackupState = { 
/**
 * Whether backups are made by themselves.
 */
automatic: boolean, 
/**
 * The folder on the server, as written there.
 */
folder: string, bytes: number, 
/**
 * Newest first.
 */
files: Array<BackupFile>, 
/**
 * Why the last automatic backup failed, until one succeeds.
 */
failure: ServerProblem | null, 
/**
 * When a backup was last copied away from the server.
 */
leftAt: number | null, 
/**
 * The reminder to copy backups away was not turned off.
 */
remind: boolean, };

/**
 * A vault item held back because the receiving host is not in its allowed list.
 */
export type BarredView = { 
/**
 * Vault item name.
 */
name: string, 
/**
 * With the port when not the default.
 */
host: string, 
/**
 * The server redirected there, rather than the request being sent straight to it.
 */
redirected: boolean, };

export type BaseAddress = { 
/**
 * The address, or the variable name starting it.
 */
name: string, count: number, };

export type BeginLogin = { 
/**
 * A name the UI gives, to follow and cancel.
 */
login: string, 
/**
 * The request needing the token. Only its auth, location and environment are used.
 */
request: Compose, 
/**
 * Language of the page shown in the browser after sign-in.
 */
language?: string, };

/**
 * A blank the user fills before creating the collection.
 */
export type Blank = { name: string, label: string, value: string, secret: boolean, };

/**
 * One difference in the body.
 */
export type BodyDifference = { kind: DifferenceKind, 
/**
 * JSONPath. Empty when comparing by line.
 */
path: string, 
/**
 * The same place in every array element.
 */
pattern: string, left: string | null, right: string | null, 
/**
 * Line in the two texts, from 1.
 */
leftLine: number | null, rightLine: number | null, };

/**
 * The request body. Only the part matching `type` is sent; the others are kept so the user can
 * switch types without losing what they typed.
 */
export type BodyDoc = { type: BodyKind, text: string, form: Array<Field>, parts: Array<PartDoc>, 
/**
 * A path, relative to the workspace folder when it is relative.
 */
file: string, query: string, 
/**
 * JSON as typed, possibly with `{{variable}}`.
 */
variables: string, operationName: string, };

export type BodyKind = "none" | "json" | "xml" | "html" | "javascript" | "text" | "form" | "multipart" | "file" | "graphql";

export type BodyPreview = { 
/**
 * `null` when the content is not text.
 */
text: string | null, 
/**
 * `text` after masking. `null` when there was nothing to mask.
 */
masked: string | null, bytes: number, 
/**
 * `text` is only the head.
 */
truncated: boolean, };

/**
 * What deleting a branch would lose.
 */
export type BranchLoss = { 
/**
 * Some commit is held by no other branch or tag.
 */
unmerged: boolean, 
/**
 * Like `unmerged` when the remote branch is deleted too.
 */
unmergedWithRemote: boolean, 
/**
 * The branch of the same name on a remote, such as `origin/fix`.
 */
upstream: string | null, };

export type BranchName = { name: string, };

/**
 * The workspace is on another Git branch than at the last sync.
 */
export type BranchNote = { current: string, previous: string, };

export type BranchView = { name: string, current: boolean, 
/**
 * Only on the remote; this machine has no matching branch.
 */
remote: boolean, };

/**
 * Variables copied to the new collection, so undo drops exactly those.
 */
export type Brought = { scope: string, names: Array<string>, };

export type BrowseKeystore = { id: string, 
/**
 * The place being viewed, empty for the root.
 */
at: string, after?: string, query?: string, };

export type BrowserId = { id: string, };

export type BrowserPage = { 
/**
 * Pass it to `remote.browserWait` and `remote.browserCancel`.
 */
id: string, 
/**
 * The page to open in the browser.
 */
url: string, };

export type BrowserStart = { 
/**
 * The server ID the user was shown.
 */
server: string, address: string, };

export type BuiltPage = { 
/**
 * The name to ask for through the blob door.
 */
name: string, };

export type CallDetail = { request: Message, response: Message, candidates: Array<Candidate>, notes: Array<string>, };

export type CallFilter = { 
/**
 * A piece of the path.
 */
path?: string, method?: string, 
/**
 * `call` or `system`.
 */
kind?: string, 
/**
 * First digit of the status, e.g. 4 for any 4xx, 0 for no answer.
 */
status?: number, since: number | null, until: number | null, 
/**
 * A request header name and a piece of its value.
 */
header?: string, headerValue?: string, };

export type CallKind = "call" | "system" | "script" | "state";

export type CallPage = { 
/**
 * Newest first, without details.
 */
rows: Array<CallRecord>, 
/**
 * There are older lines.
 */
more: boolean, };

export type CallRecord = { seq: number, 
/**
 * Milliseconds since 1970.
 */
at: number, kind: CallKind, method: string, 
/**
 * Includes the part after `?`.
 */
path: string, 
/**
 * 0 when there was no answer.
 */
status: number, elapsedMs: number, example: ExampleRef | null, scenario: string, 
/**
 * The fault applied.
 */
fault: string | null, 
/**
 * One sentence on why the result is what it is.
 */
note: string | null, score: number | null, 
/**
 * Left empty when calls arrive faster than they can be recorded.
 */
detail: CallDetail | null, 
/**
 * The number of the call this `script` or `state` line belongs to.
 */
call: number | null, };

export type CallView = { call: CallRecord, 
/**
 * Values are masked and the mock still runs, so they can be viewed.
 */
hides: boolean, 
/**
 * The call rebuilt as a request to send from the app. Masked headers are dropped.
 */
request: RequestDoc, mock: string, };

export type Calls = { run: number, filter: CallFilter, 
/**
 * Only calls older than this number.
 */
before: number | null, limit?: number, };

export type CancelDatasetJob = { job: string, };

export type CancelSearch = { search: string, };

export type CancelSend = { send: string, };

/**
 * An example considered for a call.
 */
export type Candidate = { request: string, example: string, 
/**
 * Request name and example name.
 */
name: string, 
/**
 * Left empty in logs recorded earlier.
 */
method: string, path: string, 
/**
 * `null` when ruled out.
 */
score: number | null, 
/**
 * Why it was ruled out or where it differs from the call.
 */
why: Array<string>, };

export type CertificateProblem = "selfSigned" | "expired" | "notYetValid" | "expiresSoon" | "wrongHost";

export type CertificateView = { subject: string, issuer: string, serial: string, 
/**
 * Unix milliseconds.
 */
validFrom: number, validTo: number, altNames: Array<string>, sha256: string, 
/**
 * As of receiving the response.
 */
problems: Array<CertificateProblem>, };

export type ChangeAction = "added" | "changed" | "removed" | "moved" | "conflict";

export type ChangeKey = { server: string, key: string, name?: string, off?: boolean, };

export type ChangeKeystore = { id: string, name?: string, config?: Config, 
/**
 * Only keys being replaced. Empty text removes that key.
 */
credentials?: { [key in string]: string }, remember?: boolean, };

export type ChangeMember = { server: string, member: string, role?: string, active?: boolean, };

export type ChangePassword = { server: string, old: string, new: string, };

export type ChangeService = { server: string, service: string, name?: string, role?: string, workspace?: string, root?: string, active?: boolean, };

/**
 * Change history the app keeps locally.
 */
export type ChangeSettings = { 
/**
 * Versions kept per item, 0 means no limit.
 */
keep: number, 
/**
 * Days kept, 0 forever.
 */
days: number, };

export type ChangeSharing = { access: Sharing, };

export type ChangeUpkeep = { server: string, history?: number, audit?: number, sessionIdle?: number, sessionMax?: number, 
/**
 * Whether to remind that no backup leaves the server.
 */
remind?: boolean, 
/**
 * Changes nothing; says what the change would remove.
 */
dryRun?: boolean, };

export type ChangeVaultItem = { id: string, name?: string, note?: string, domains?: Array<string>, enabled?: boolean, };

export type ChangedKeystore = { 
/**
 * The old sign-in key was dropped because the connection points elsewhere.
 */
cleared: boolean, };

export type ChangedRequest = { id: string, 
/**
 * Empty when the request was deleted and is no longer in the trash.
 */
name: string, method: string, 
/**
 * Collection name, then folders.
 */
path: Array<string>, };

/**
 * Why this charset was chosen.
 */
export type CharsetSource = "chosen" | "header" | "mark" | "content" | "default";

export type ChatAgent = { id: string, name: string, state: AgentState, version: string | null, 
/**
 * The version needed, of the agent when outdated, of Node when that is missing.
 */
needs: string | null, 
/**
 * Typed in a terminal to sign in.
 */
signIn: string, 
/**
 * Where to get it.
 */
page: string, 
/**
 * For the bridge: the package, its version, where it comes from and where it goes.
 */
bridge: ChatBridge | null, };

export type ChatAgentsParams = { 
/**
 * Ask the terminal for its `PATH` again, after installing something.
 */
refresh?: boolean, };

export type ChatAnswerParams = { chat: string, question: number, 
/**
 * Absent to cancel.
 */
option?: string, };

export type ChatBridge = { package: string, version: string, source: string, folder: string, };

export type ChatCheckParams = { text: string, };

export type ChatConfigureParams = { chat: string, mode?: string, setting?: ChatSettingValue, 
/**
 * Empty for the agent's own folder.
 */
folder?: string, };

export type ChatEntry = { "type": "user", text: string, items: Array<ChatItem>, 
/**
 * The agent's task list for this turn, as last told.
 */
plan: Array<PlanEntry>, 
/**
 * How far the turn may go, when a button of the app started it.
 */
limits?: TurnLimits, } | { "type": "text", text: string, } | { "type": "thought", text: string, } | { "type": "tool", call: ToolLine, } | { "type": "asked", tool: ToolLine, 
/**
 * The choice taken, by its name. `None` while open or when cancelled.
 */
answer: string | null, open: boolean, } | { "type": "notice", notice: ChatNotice, 
/**
 * The agent's or the system's words, for the details.
 */
detail: Array<string>, } | { "type": "end", stop: ChatStop, 
/**
 * The line of Agent activity holding what the turn changed.
 */
turn: number | null, changed: number, };

export type ChatIdParams = { chat: string, };

export type ChatInstallParams = { agent: string, };

/**
 * Something attached to a message. The agent gets the ID and the name and reads it itself, so it
 * always comes through the door that covers secrets.
 */
export type ChatItem = { kind: ChatItemKind, id: string, name: string, };

export type ChatItemKind = "request" | "folder" | "collection" | "environment" | "send" | "run" | "conflict";

export type ChatMessage = { seq: number, rev: number, entry: ChatEntry, };

/**
 * Why a conversation could not go on.
 */
export type ChatNotice = "exited" | "tooLong" | "tooFast" | "notProtocol" | "version" | "silent" | "refused" | "signIn" | "startFailed" | "gone" | "forced";

export type ChatProblem = { notice: ChatNotice, detail: Array<string>, };

/**
 * A question of the agent about its own tools, open in the conversation.
 */
export type ChatQuestion = { id: number, tool: ToolLine, choices: Array<Choice>, };

/**
 * A message that has not been sent yet, such as one typed while the agent was still working.
 */
export type ChatQueued = { id: number, text: string, items: Array<ChatItem>, 
/**
 * Set by the buttons that start a turn: how far it may go.
 */
limits?: TurnLimits, };

export type ChatReadParams = { chat: string, 
/**
 * Only messages changed after this revision.
 */
after?: number, };

export type ChatRenameParams = { chat: string, title: string, };

export type ChatSendParams = { chat: string, text: string, items?: Array<ChatItem>, 
/**
 * Write secret values found in the text as their variable names.
 */
replaceSecrets?: boolean, 
/**
 * How far the turn this message starts may go.
 */
limits?: TurnLimits, };

export type ChatSettingValue = { id: string, value: string, };

export type ChatStartParams = { agent: string, folder?: string, 
/**
 * Start the process of this conversation again instead of a new one.
 */
chat?: string, };

export type ChatStarted = { 
/**
 * The new conversation, unless the agent could not be started.
 */
id: string | null, problem: ChatProblem | null, };

export type ChatState = { running: boolean, 
/**
 * The process is being started for a message.
 */
starting: boolean, stoppingSince: number | null, queue: Array<ChatQueued>, questions: Array<ChatQuestion>, modes: Modes | null, settings: Array<Setting>, commands: Array<Command>, usage: Usage | null, 
/**
 * The process is running.
 */
alive: boolean, 
/**
 * The agent cannot open this conversation again.
 */
readOnly: boolean, 
/**
 * The code folder the agent works in.
 */
folder: string | null, };

export type ChatStop = "done" | "stopped" | "limit" | "declined" | "failed";

export type ChatStopParams = { chat: string, 
/**
 * End the process of an agent that does not stop.
 */
force?: boolean, };

export type ChatSummary = { id: string, agent: string, title: string, updatedAt: number, running: boolean, };

export type ChatUnqueueParams = { chat: string, id: number, };

export type ChatView = { id: string, agent: string, title: string, messages: Array<ChatMessage>, state: ChatState, };

export type CheckDatasetSql = { id: string, doc?: DatasetDoc, sql: string, environment?: string, };

/**
 * One row of the check table: what to look at, how to compare, what to expect.
 *
 * `check` and `is` are text rather than enums, so a row written by a newer app can still be read
 * and is kept.
 */
export type CheckDoc = { 
/**
 * `status`, `time`, `size`, `header`, `cookie`, `body`, `json`, `xpath`, `css`, `schema`
 * or `example`.
 */
check: string, 
/**
 * Header or cookie name, JSONPath, XPath, CSS selector, or example name.
 */
path: string, is: string, 
/**
 * Expected value, accepts `{{variable}}`. A range is written `200..299`.
 */
value: JsonValue | null, 
/**
 * Test name set by the user. Empty lets the app name it.
 */
name: string, enabled: boolean, };

export type CheckFile = { path: string, text: string, };

export type CheckKind = "gone" | "environment" | "data" | "mock" | "question" | "vaultMissing" | "vaultLocked" | "keystore" | "script" | "login" | "variable" | "careful" | "proxy";

export type CheckLine = { 
/**
 * Name of the test this row produces.
 */
title: string, 
/**
 * Why this row cannot run yet.
 */
problem: string | null, 
/**
 * Equals `TestView.row` of the result this row produces.
 */
key: string, };

export type CheckMonitor = { 
/**
 * A saved monitor.
 */
id?: string, 
/**
 * Or one being edited, not saved.
 */
doc?: MonitorDoc, };

export type CheckParams = { items: Array<ScanItem>, };

export type CheckProblem = { kind: CheckKind, text: string, 
/**
 * Names of the things mentioned in `text`.
 */
names: Array<string>, 
/**
 * ID of the item to open for fixing. Gone things have none.
 */
item: string | null, 
/**
 * The scheduled run would send nothing.
 */
blocks: boolean, };

export type CheckedOut = { path: string, 
/**
 * All arrived. If the network drops midway the rest arrives when the workspace is opened.
 */
complete: boolean, };

export type Checkout = { server: string, workspace: string, 
/**
 * A new directory to download into.
 */
path: string, };

/**
 * One answer an agent offers to its own question.
 */
export type Choice = { id: string, name: string, kind: ChoiceKind, };

export type ChoiceKind = "allowOnce" | "allowAlways" | "rejectOnce" | "rejectAlways";

export type ChooseOptions = { id: string, file: string, options: Record<string, JsonValue>, };

export type ChoosePassword = { server: string, address: string, pin: string | null, login: string, 
/**
 * The one-time code the server owner sent.
 */
code: string, password: string, };

/**
 * An existing item in the workspace the import could replace.
 */
export type Clash = { id: string, name: string, };

export type ClearMockState = { mock: string, };

export type ClientAuthView = { 
/**
 * The certificate sent. `null` when none matched the address.
 */
certificate: CertificateView | null, };

/**
 * Client certificates for addresses matching a pattern.
 */
export type ClientCertificate = { id: string, 
/**
 * For example `https://*.example.com`.
 */
host: string, cert: string, 
/**
 * Empty when the key is in the certificate file, or for PFX.
 */
key: string, enabled: boolean, };

export type ClientKind = "app" | "cli" | "web";

export type CloneJob = { job: string, };

export type CloneStage = "receiving" | "unpacking";

export type CloneWorkspace = { url: string, path: string, 
/**
 * A name set by the caller, to receive progress and to stop.
 */
job: string, };

export type Cloned = { path: string, 
/**
 * Paths of workspaces found inside. Empty means the repository has none.
 */
workspaces: Array<string>, };

export type CloseDataset = { result: string, };

export type CloseTerminal = { id: string, 
/**
 * Close even with a command running.
 */
force?: boolean, };

/**
 * Addresses declared with `// @endpoint` lines.
 */
export type CodeEndpoint = { 
/**
 * A path relative to the mock folder.
 */
file: string, line: number, method: string, path: string, };

/**
 * Where the code is failing.
 */
export type CodeProblem = { scenario: string, message: string, 
/**
 * `file:line:column`, the path relative to the mock folder.
 */
at: string | null, 
/**
 * The previous working version is still answering.
 */
stale: boolean, };

/**
 * The part of a collection that is not in its child files.
 */
export type CollectionDoc = { name: string, 
/**
 * Markdown.
 */
description: string, tags: Array<string>, 
/**
 * Lifecycle state set by the user, for example "In progress".
 */
status: string, 
/**
 * Every request inside sends these headers, unless it sets a header of the same name itself.
 */
headers: Array<Field>, auth: AuthDoc | null, scripts: Scripts, 
/**
 * Applies to every request inside.
 */
checks: Array<CheckDoc>, variables: Array<VariableDoc>, settings: SendSettings, 
/**
 * IDs of the environments to use with this collection. The first is turned on when the
 * collection opens.
 */
environments: Array<string>, 
/**
 * Named run setups, reused by the team and the command line.
 */
runs: Array<RunConfig>, grpc: GroupGrpc, };

export type CollectionName = { id: string, name: string, };

export type CollectionPoint = { 
/**
 * Collection or folder.
 */
id: string, reference: string, };

export type ColumnKind = "text" | "number" | "boolean";

/**
 * A slash command of the agent.
 */
export type Command = { name: string, description: string, 
/**
 * What to type after the name, when it takes something.
 */
hint: string | null, };

export type CommandLineInfo = { state: CommandState, 
/**
 * Where the command is, or will be put.
 */
path: string, 
/**
 * Where the link points, when not at this app.
 */
target: string | null, 
/**
 * The terminal searches this place.
 */
reachable: boolean, 
/**
 * A command to run once so the terminal searches this place.
 */
fix: string | null, };

export type CommandState = "absent" | "ready" | "stale" | "foreign";

/**
 * A command typed by the user, with a `{name}` placeholder.
 */
export type CommandStore = { line: string, 
/**
 * Take this field when the command prints JSON. Empty takes everything printed.
 */
field: string, };

export type Commit = { id: string, 
/**
 * Unix milliseconds.
 */
at: number, author: string, title: string, };

export type CommitChanges = { message: string, keys: Array<string>, };

export type Committed = { 
/**
 * Short commit hash.
 */
id: string, 
/**
 * Entries committed, including those that had to go along.
 */
items: number, };

export type Companion = { name: string, 
/**
 * Upper case. `None` for a gRPC request, as nothing says which method only reads.
 */
method: string | null, };

export type Compare = { mine: Doc, theirs: Doc, 
/**
 * Also shows secrets typed directly into the request.
 */
reveal: boolean, };

export type CompareAnswers = { left: CompareSide, right: CompareSide, rules?: CompareRules, 
/**
 * Returns both texts to show side by side.
 */
texts?: boolean, };

/**
 * How loosely or strictly a response is compared with an example.
 */
export type CompareRules = { 
/**
 * Places not to compare: `$.items[*].id` in the body, `header:X-Plan`, or `status`.
 */
ignored: Array<string>, 
/**
 * Arrays in another order still count as equal.
 */
anyOrder: boolean, 
/**
 * Array items are matched by this field. Empty matches by similarity.
 */
key: string, 
/**
 * Object keys in another order also count as a difference.
 */
keyOrder: boolean, };

export type CompareRuns = { run: number, 
/**
 * Empty means the previous run of the same things.
 */
other?: number, };

/**
 * One side of a comparison.
 */
export type CompareSide = { "type": "report", id: string, response: ResponseView, } | { "type": "history", id: number, } | { "type": "example", example: ExampleDoc, };

export type Compared = { 
/**
 * YAML as in the file.
 */
mine: string, theirs: string, 
/**
 * Some values are masked.
 */
hidden: boolean, };

export type ComparedAnswers = { 
/**
 * Total differences, ignored ones excluded.
 */
count: number, 
/**
 * `[left, right]` when the status codes differ.
 */
status: [number, number] | null, headers: Array<HeaderDifference>, form: ComparedForm, 
/**
 * Differences in the body. `changes` holds only some when there are too many.
 */
bodyCount: number, changes: Array<BodyDifference>, 
/**
 * `null` when not requested, not text, or too long to show.
 */
texts: ComparedTexts | null, 
/**
 * Bytes of the two bodies.
 */
sizes: [number, number], 
/**
 * Something is masked, so whether it differs is unknown.
 */
masked: boolean, 
/**
 * Ignore lines that could not be understood.
 */
unread: Array<string>, 
/**
 * Why lines are compared although both are JSON.
 */
problem: string | null, };

export type ComparedForm = "json" | "text" | "bytes" | "missing" | "cut";

export type ComparedTexts = { left: string, right: string, 
/**
 * Line ranges not compared, ends included.
 */
leftSkipped: Array<[number, number]>, rightSkipped: Array<[number, number]>, 
/**
 * Keys or elements of the right side were reordered to match the left.
 */
rearranged: boolean, };

/**
 * What connecting would do.
 */
export type Comparison = { here: number, there: number, 
/**
 * On both sides and identical.
 */
same: number, 
/**
 * On both sides but different: asked after connecting.
 */
differ: number, };

/**
 * The HTTP request being composed.
 */
export type Compose = { doc: RequestDoc, 
/**
 * A saved item whose document is being edited.
 */
item?: string, 
/**
 * Folder or collection holding the unsaved item.
 */
parent?: string, environment?: string, 
/**
 * Draft ID of an unsaved item, so history knows which sends share a tab.
 */
draft?: string, 
/**
 * Trial values for undeclared variables. For this send only; not saved.
 */
trials?: { [key in string]: string }, 
/**
 * Answers for `{{?One-time code}}` variables. Not saved.
 */
answers?: { [key in string]: string }, };

export type Config = { "kind": "hashiCorp" } & HashiCorp | { "kind": "aws" } & AwsStore | { "kind": "onePassword" } & OnePassword | { "kind": "command" } & CommandStore;

export type ConfirmPassword = { server: string, password: string, };

export type ConflictField = { 
/**
 * Key in the file, such as `url` or `headers`.
 */
part: string, base: string, mine: string, theirs: string, };

export type ConflictSide = "mine" | "theirs";

export type ConflictsLeft = { 
/**
 * Places still to resolve.
 */
left: number, };

export type ConnectSocket = { 
/**
 * A name the UI gives.
 */
session: string, doc: Doc, place: Place, };

export type ConnectionId = { workspace: string, name: string, };

export type ConnectionView = { local: string | null, remote: string | null, reused: boolean, proxy: string | null, tls: TlsView | null, 
/**
 * Name of the mock that answered instead of the host in the URL.
 */
mock: string | null, };

export type ConsoleBody = { "type": "log", level: Level, values: Array<JsonValue>, 
/**
 * `values` with secrets masked. `null` when nothing needed masking.
 */
masked: Array<JsonValue> | null, } | { "type": "warning", text: string, } | { "type": "query", dataset: string, source: string | null, sql: string, 
/**
 * `null` when the query failed.
 */
rows: number | null, 
/**
 * Milliseconds.
 */
elapsed: number, error: string | null, } | { "type": "keystore", 
/**
 * Connection name.
 */
store: string, 
/**
 * The vault item needed.
 */
item: string | null, what: string, status: number | null, 
/**
 * Milliseconds.
 */
elapsed: number, error: string | null, } | { "type": "scriptError", problem: ScriptProblem, } | { "type": "testFailed", test: TestView, } | { "type": "traffic", source: TrafficSource, hops: Array<HopView>, error: Failure | null, };

export type ConsoleEntry = { id: number, at: number, 
/**
 * The send or run that produced this line.
 */
send: string, item: string | null, name: string | null, body: ConsoleBody, };

export type Content = { "type": "text", text: string, } | { "type": "diff", path: string, 
/**
 * `None` for a new file.
 */
before: string | null, after: string, };

/**
 * How to show content.
 */
export type ContentKind = "json" | "xml" | "html" | "javascript" | "css" | "yaml" | "graphql" | "csv" | "msgpack" | "events" | "text" | "image" | "audio" | "video" | "pdf" | "binary";

export type CookieDraft = { name: string, value: string, 
/**
 * No leading dot.
 */
domain: string, 
/**
 * Sent only to this domain, not to subdomains.
 */
hostOnly: boolean, path: string, 
/**
 * Unix milliseconds. `null` is a session cookie.
 */
expires: number | null, secure: boolean, httpOnly: boolean, 
/**
 * `strict`, `lax` or `none`.
 */
sameSite: string | null, };

/**
 * The field the error belongs to.
 */
export type CookieField = "name" | "value" | "domain" | "path" | "expires" | "text";

export type CookieFile = { path: string, };

/**
 * A host whose cookies one place's scripts may read without asking.
 */
export type CookieGrantView = { owner: string, name: string, host: string, at: number, };

export type CookieProblem = { field: CookieField, message: string, };

/**
 * The jar tells cookies apart by exactly these three.
 */
export type CookieSlot = { name: string, domain: string, path: string, };

export type CookieView = { created: number, name: string, value: string, 
/**
 * No leading dot.
 */
domain: string, 
/**
 * Sent only to this domain, not to subdomains.
 */
hostOnly: boolean, path: string, 
/**
 * Unix milliseconds. `null` is a session cookie.
 */
expires: number | null, secure: boolean, httpOnly: boolean, 
/**
 * `strict`, `lax` or `none`.
 */
sameSite: string | null, };

export type CreateItem = { doc: Doc, place: Spot, };

export type CreateKey = { server: string, name: string, limits: KeyLimits, 
/**
 * `null`: it never expires.
 */
days: number | null, 
/**
 * A service account of the team to own the key.
 */
service?: string, };

export type CreateWorkspace = { path: string, name: string, 
/**
 * Empty gives an empty workspace.
 */
template?: Template, };

export type Created = { id: string, };

export type CreatedItems = { ids: Array<string>, };

export type CsvOptions = { 
/**
 * One character, or `\t`.
 */
delimiter?: string, encoding?: string, 
/**
 * `false` when the first row is already data.
 */
header?: boolean, };

/**
 * What could not be converted, or the user has to finish by hand.
 */
export type CurlNote = { 
/**
 * For example `command 2`. Empty when there is one command.
 */
place: string, text: string, };

export type CurrentPassword = { current: string, };

export type CustomPattern = { id: string, name: string, 
/**
 * The secret is the first capture group, or the whole match without one.
 */
regex: string, enabled: boolean, };

/**
 * Why the body is incomplete.
 */
export type CutBy = "stopped" | "broken" | "timeout" | "tooLarge";

export type CutView = { by: CutBy, reason: string, };

/**
 * A data file copied to the receiving workspace. The original stays in the scratch space, as when
 * a dataset is deleted.
 */
export type DataCopy = { from: string, 
/**
 * Relative to the receiving workspace directory.
 */
to: string, };

export type DataFileKind = "csv" | "json" | "sheet";

export type DatasetAnswer = { result: string, columns: Array<DatasetColumn>, 
/**
 * Rows so far.
 */
rows: number, done: boolean, page: Array<TableRow>, elapsedMs: number, };

export type DatasetBroken = { id: string, 
/**
 * Why the first broken source cannot be read.
 */
message: string, };

export type DatasetColumn = { name: string, 
/**
 * For display: `integer`, `number`, `text`, `boolean`, `json`, or the database type.
 */
kind: string, };

/**
 * Data that can be queried with SQL: sources are tables, views are saved questions.
 */
export type DatasetDoc = { name: string, description: string, sources: Array<SourceDoc>, views: Array<ViewDoc>, };

export type DatasetExported = { rows: number, };

export type DatasetFormat = "csv" | "json" | "ndjson" | "sql";

export type DatasetGenerated = { name: string, 
/**
 * Text, `{{$randomFullName}}` and the other dynamic variables; `{{$row}}` is the row number.
 */
value: string, };

/**
 * The head of a file and the guessed read options, for the user to check and fix before adding it.
 */
export type DatasetLook = { kind: DataFileKind, 
/**
 * Including everything the app guessed.
 */
options: ReadOptions, sheets: Array<string>, columns: Array<DatasetColumn>, rows: unknown[][], 
/**
 * Rows with a different field count within the part seen.
 */
ragged: number, size: number, };

export type DatasetPart = { id: string, name: string, kind: PartOf, };

/**
 * The shape of `response.table`, plus column types and whether the result was cut.
 */
export type DatasetRowPage = { columns: Array<string>, kinds: Array<string>, rows: number, found: number, page: Array<TableRow>, 
/**
 * The query has more rows but the screen keeps only `rows`.
 */
truncated: boolean, };

export type DatasetSampled = { id: string, };

export type DatasetSettings = { 
/**
 * Largest total size of data file caches, in GB.
 */
cacheGb: number, };

export type DatasetShape = { sources: Array<SourceShape>, };

export type DatasetSql = { sql: string, };

export type DatasetTaken = { 
/**
 * The path to write into the dataset.
 */
path: string, };

export type DatasetText = { text: string, revision: string, };

export type DatasetTextSaved = { revision: string, };

/**
 * Why a query or source cannot be used, with the position in the query.
 */
export type DatasetTrouble = { kind: TroubleKind, message: string, 
/**
 * Characters from the start of the query.
 */
at?: number, };

export type DatasetUsage = { 
/**
 * Names of views reading this source.
 */
views: Array<string>, 
/**
 * Saved run setups taking data from this part, as `collection / setup`.
 */
runs: Array<string>, };

export type DatasetWhat = { view: string, } | { sql: string, 
/**
 * Queries this source's database directly.
 */
source?: string, };

export type Days = { days: number, from: SettingFrom, };

export type DeleteBranch = { name: string, 
/**
 * Also delete the branch of the same name on the remote.
 */
remote: boolean, 
/**
 * Named by the caller, so `git.stop` can stop it.
 */
job: string, };

/**
 * Enough to create it again as it was.
 */
export type DeletedBranch = { head: string, 
/**
 * The branch it was following.
 */
upstream: string | null, 
/**
 * The tip of the remote branch, when that one was deleted too.
 */
remoteHead: string | null, };

/**
 * Enough for someone else to diagnose this machine, and safe to post publicly.
 */
export type Diagnostics = { version: string, system: string, 
/**
 * Linux only.
 */
desktop: string | null, log: string, };

export type DifferenceKind = "added" | "removed" | "changed" | "order";

export type DiscardChanges = { keys: Array<string>, };

export type DiscardedChanges = { 
/**
 * Versions moved to the trash.
 */
trashed: number, };

export type DisconnectSocket = { session: string, 
/**
 * Close code, 1000 by default.
 */
code?: number, reason?: string, 
/**
 * Also drop the session and its messages.
 */
forget?: boolean, };

export type Discover = { request: Compose, 
/**
 * The provider's base address, or its full `.well-known` address. May hold variables.
 */
address: string, };

/**
 * One item of a workspace.
 */
export type Doc = { "kind": "collection" } & CollectionDoc | { "kind": "folder" } & FolderDoc | { "kind": "request" } & RequestDoc | { "kind": "environment" } & EnvironmentDoc | { "kind": "dataset" } & DatasetDoc | { "kind": "websocket" } & WebSocketDoc | { "kind": "grpc" } & GrpcDoc | { "kind": "mock" } & MockDoc;

export type DoneNote = { file: string, place: string, text: string, 
/**
 * The item mentioned, when it is certain which one it is.
 */
item: string | null, 
/**
 * The variable of `item` this is about, under the name it has now.
 */
variable: string | null, };

/**
 * A `.env` file after the user has looked at it and edited it.
 */
export type DotenvChoice = { 
/**
 * Name of the new environment, used when there is no `into`.
 */
name: string, into?: string, variables: Array<EnvValue>, watch: boolean, };

export type DownloadBackup = { server: string, 
/**
 * The file to write. One already there is replaced: the dialog that chose it has asked.
 */
path: string, 
/**
 * A particular backup on the server; the newest when left out.
 */
name?: string, };

export type Downloaded = { path: string, bytes: number, };

export type DraftId = { id: string, };

export type DuplicateItem = { id: string, name?: string, 
/**
 * Versions being edited: the copy takes the text the user sees rather than the file's.
 */
drafts?: Array<EditedDoc>, };

export type Duplicated = { id: string, 
/**
 * Secrets the copy has no value for.
 */
secrets: Array<LeftVariables>, };

/**
 * A built-in variable with a new value on each use, such as `$guid`.
 */
export type DynamicVariable = { name: string, about: string, };

/**
 * The version being edited, used instead of the file's.
 */
export type EditedDoc = { id: string, doc: Doc, 
/**
 * Where it will be saved, when the item has no file yet.
 */
parent?: string, };

export type EditorSettings = { 
/**
 * Empty uses the bundled monospace font.
 */
fontFamily: string, fontSize: number, indent: number, useTabs: boolean, wordWrap: boolean, lineNumbers: boolean, closeBrackets: boolean, closeQuotes: boolean, 
/**
 * Suggest variable and function names when typing `{{`.
 */
variableSuggestions: boolean, vim: boolean, };

export type EnableMonitor = { id: string, on: boolean, };

export type EncodeText = { kind: PayloadKind, text: string, };

export type EndSession = { server: string, session: string, };

export type Ended = { revoked: number, };

/**
 * An address the mock can answer, or will once it has an example.
 */
export type EndpointView = { request: string, name: string, method: string, path: string, examples: Array<ExampleView>, };

/**
 * One line differing between the last read and the file now.
 */
export type EnvChange = { name: string, kind: EnvChangeKind, secret: boolean, 
/**
 * `null` for a secret, or when that side has no value.
 */
before: string | null, after: string | null, };

export type EnvChangeKind = "added" | "changed" | "removed";

export type EnvFileState = "same" | "changed" | "missing";

export type EnvFileUpdated = { 
/**
 * Use with `import.undo`.
 */
id: string, changes: number, };

/**
 * A variable taken from a `.env` file; its value stays on this machine.
 */
export type EnvValue = { name: string, value: string, secret: boolean, };

export type Envelope = { 
/**
 * `null` means app-wide.
 */
workspace: string | null, event: AppEvent, };

export type EnvironmentDoc = { name: string, description: string, 
/**
 * Color to recognize the environment in use, for example red for production.
 */
color: string, 
/**
 * A production environment where data is easy to damage: the app shows its color around the Send
 * button.
 */
careful: boolean, 
/**
 * Ask before sending a request that can change data.
 */
confirmChanges: boolean, 
/**
 * ID of the environment this one takes variables from before adding its own.
 */
extends: string | null, variables: Array<VariableDoc>, };

export type EnvironmentId = { environment: string, };

export type ErrorCode = "notFound" | "conflict" | "invalid" | "refused" | "noWorkspace" | "locked" | "vaultLocked" | "keystoreSignIn" | "internal";

export type EventKind = { name: string, count: number, };

export type EventPage = { 
/**
 * Types present in the response, in order of appearance.
 */
kinds: Array<EventKind>, total: number, 
/**
 * Events left after filtering.
 */
found: number, page: Array<StreamEvent>, };

/**
 * A request and response pair saved as an example.
 */
export type ExampleDoc = { id: string, name: string, request: ExampleRequest | null, response: ExampleResponse, 
/**
 * Every resend is compared with this example. A request has only one baseline; with more, the
 * first counts.
 */
baseline: boolean, rules: CompareRules, };

export type ExampleNode = { id: string, name: string, status: number, 
/**
 * Compared with the response after each send.
 */
baseline: boolean, };

/**
 * The example used to answer.
 */
export type ExampleRef = { request: string, example: string, name: string, };

export type ExampleRequest = { method: string, url: string, params: Array<Field>, pathParams: Array<Field>, headers: Array<Field>, body: BodyDoc, };

export type ExampleResponse = { 
/**
 * 0 when the user has not set a status code.
 */
status: number, reason: string, headers: Array<Field>, body: string, 
/**
 * `body` is base64 because the content is not text.
 */
base64: boolean, 
/**
 * Only the start of the body is kept because it is too long.
 */
cut: boolean, 
/**
 * `json`, `xml`, `html`, `text`. Empty guesses from the headers.
 */
language: string, };

export type ExampleView = { id: string, name: string, status: number, };

export type ExportAudit = { server: string, filter?: AuditFilter, path: string, format: AuditFormat, };

export type ExportCookies = { path: string, 
/**
 * Empty means every domain.
 */
domain?: string, };

export type ExportDataset = { result: string, path: string, format: DatasetFormat, };

export type ExportFile = { name: string, size: number, };

/**
 * A writable format and the options the user has when writing.
 */
export type ExportFormat = { id: string, options: Array<OptionSpec>, };

/**
 * Something left out of the file, or written another way.
 */
export type ExportNote = { item: string, 
/**
 * Path to the item, such as `Shop / Orders / Create order`.
 */
name: string, note: OmissionNote, };

export type ExportPlan = { files: Array<ExportFile>, 
/**
 * Suggested file name: the file itself, or a ZIP of all files.
 */
fileName: string, zipName: string, 
/**
 * Always a ZIP, never a directory.
 */
archive: boolean, 
/**
 * A single text file, so it can be copied.
 */
isText: boolean, 
/**
 * Secret variables with a value on this machine, by where they live.
 */
secrets: Array<SecretsOf>, 
/**
 * Variables whose local value differs from the shared one.
 */
localValues: number, 
/**
 * Passwords and tokens written directly, which would be in the file.
 */
plain: Array<PlainSecret>, 
/**
 * The workspace blocks: nothing is exported while secrets are written directly.
 */
blocked: boolean, omissions: Array<ExportNote>, 
/**
 * Names of items with unsaved text. The export takes the saved version.
 */
unsaved: Array<string>, };

export type ExportRun = { run: number, format: RunFormat, path: string, };

export type ExportVault = { path: string, 
/**
 * Missing writes a readable file, only with `plain`.
 */
password?: string, plain?: boolean, 
/**
 * Missing means every item.
 */
ids?: Array<string>, };

export type Exported = { rows: number, };

export type ExportedVault = { count: number, 
/**
 * Items from external stores, so not in the file.
 */
linked: number, };

export type Failure = { kind: FailureKind, 
/**
 * Node-style code, such as `ECONNREFUSED`.
 */
code: string, message: string, 
/**
 * What the user should try.
 */
hint: string | null, barred: BarredView | null, 
/**
 * The external store could not give the value.
 */
keystore: KeystoreFailure | null, };

/**
 * Error kind, for the UI to offer the right button.
 */
export type FailureKind = "dns" | "connect" | "certificate" | "notTls" | "tls" | "clientCertificate" | "proxy" | "timeout" | "redirects" | "protocol" | "closed" | "bodyTooLarge" | "headersTooLarge" | "url" | "header" | "invalid" | "outsideFile" | "file" | "certificateFile" | "loginNeeded" | "token" | "vaultHost" | "vaultLocked" | "keystore" | "keystoreSignIn" | "unanswered" | "other";

/**
 * How to end the connection instead of answering fully.
 */
export type FaultEnd = "close" | "hang" | "cut";

/**
 * One row of a table: a param, a header or a form field.
 */
export type Field = { name: string, 
/**
 * `null` means a name only, like `?debug` without `=`.
 */
value: string | null, description: string, enabled: boolean, };

/**
 * A change: a workspace item, or another file in its directory.
 */
export type FileChange = { 
/**
 * Item ID, or the path for a file that is not an item.
 */
key: string, item: string | null, kind: Kind | null, name: string, method: string | null, 
/**
 * Names of the containing collection and folders.
 */
trail: Array<string>, action: ChangeAction, 
/**
 * A file the app wrote, preselected for commit.
 */
own: boolean, 
/**
 * Relative to the workspace directory. More than one when renamed or moved.
 */
paths: Array<string>, parts: Array<PartChange>, 
/**
 * One version is broken, so no semantic comparison.
 */
broken: boolean, 
/**
 * The current version is broken; committing it hands a broken file to the team.
 */
unreadable: boolean, };

/**
 * What to import from one file and where to put it. A file missing from the list is not imported.
 */
export type FileChoice = { file: string, 
/**
 * In the order of the collections in the plan.
 */
collections: Array<Take>, environments: Array<Take>, requests: boolean, globals: TakeGlobals, 
/**
 * The collection or folder that holds what is imported. A collection placed here becomes a
 * folder.
 */
place?: string, 
/**
 * Name of the new collection that holds loose requests, when no existing place is chosen.
 */
group?: string, dotenv?: DotenvChoice, };

export type FileOf = { id: string, };

export type FilePath = { path: string, };

export type FileProblem = { message: string, line: number | null, column: number | null, path: string, };

export type FileSettings = { 
/**
 * Lets requests send files outside the workspace. Off by default, since someone else's
 * collection could send your private files.
 */
allowOutside: boolean, };

export type FileText = { path: string, text: string, 
/**
 * Passed back on save, so a change made elsewhere is not overwritten.
 */
revision: string, };

export type Filter = { language: FilterLanguage, text: string, };

export type FilterLanguage = "jsonpath" | "jq";

export type FindData = { app: OtherApp, 
/**
 * `false` only asks where it would look, without reading.
 */
look: boolean, };

export type Finding = { 
/**
 * Relative to the workspace folder, with `/`.
 */
path: string, line: number | null, column: number | null, code: FindingCode, 
/**
 * A message for the user.
 */
message: string, fix: Fix | null, };

export type FindingCode = "broken" | "conflictMarkers" | "unknownKey" | "duplicateId" | "missingReference" | "badFileName" | "duplicateVariable" | "syncCopy" | "secretInFile" | "leftoverFile";

/**
 * A fix the app can make itself.
 */
export type Fix = { "type": "newId" } | { "type": "rename", to: string, } | { "type": "dropKey", key: string, };

export type FixProblem = { path: string, fix: Fix, };

export type FolderDoc = { name: string, description: string, tags: Array<string>, headers: Array<Field>, auth: AuthDoc | null, scripts: Scripts, 
/**
 * Like `CollectionDoc::checks`.
 */
checks: Array<CheckDoc>, settings: SendSettings, grpc: GroupGrpc, };

export type FolderInfo = { 
/**
 * The full path of what was asked.
 */
path: string, exists: boolean, isWorkspace: boolean, 
/**
 * Other files are inside. A workspace can still be created, for example in a code repository.
 */
hasFiles: boolean, 
/**
 * The nearest workspace containing this directory.
 */
inside: string | null, };

export type FolderPath = { path: string, };

export type ForRequest = { request: string, };

export type ForgetValues = { 
/**
 * Missing means every store.
 */
id?: string, };

export type ForgetWorkspace = { id: string, 
/**
 * `false` lists it again.
 */
forgotten: boolean, };

export type ForgotPassword = { server: string, address: string, pin: string | null, email: string, };

/**
 * An importable format and the options the user has.
 */
export type FormatInfo = { id: string, name: string, options: Array<OptionSpec>, };

export type FormatText = { text: string, kind: ContentKind, 
/**
 * Indent per level, for example two spaces.
 */
indent: string, };

export type FoundCollection = { name: string, clash: Clash | null, outline: Array<OutlineNode>, 
/**
 * Items not sent because the collection is too large.
 */
more: number, };

export type FoundData = { 
/**
 * Places searched, shortened with `~` for the user to read.
 */
searched: Array<string>, places: Array<FoundPlace>, };

export type FoundEnvironment = { name: string, clash: Clash | null, variables: Array<FoundVariable>, };

export type FoundGlobal = { name: string, 
/**
 * The workspace already has a global of this name.
 */
exists: boolean, };

export type FoundPlace = { 
/**
 * The path to import: a directory, or a file standing for it.
 */
path: string, shown: string, requests: number | null, 
/**
 * Unix milliseconds.
 */
modified: number | null, };

export type FoundVariable = { name: string, 
/**
 * `.env` files only, the only place values can be edited before importing.
 */
value: string | null, secret: boolean, };

export type FromCall = { run: number, seq: number, };

export type FromResponse = { id: string, status: number, 
/**
 * Milliseconds that send took.
 */
elapsed: number, 
/**
 * The response `Content-Type`, empty when absent.
 */
contentType: string, };

/**
 * Something the request needs that the library cannot do, so the generated code behaves differently.
 */
export type Gap = "redirects" | "alwaysRedirects" | "timeout" | "insecure" | "http2" | "pickFile" | "formFiles" | "partDetails" | "textPartType" | "method" | "headerLetters" | "emptyHeader" | "browserHeader" | "bodyOfGet";

export type GenerateData = { columns: Array<DatasetGenerated>, rows: number, 
/**
 * The same seed gives the same data; empty differs each time.
 */
seed?: number, 
/**
 * File name written into `datasets/files`, never over an existing file. The extension picks
 * the format.
 */
name?: string, 
/**
 * Full path of a file written outside the workspace, instead of `name`. With neither, preview
 * only.
 */
to?: string, 
/**
 * ID to cancel midway with `dataset.cancel`.
 */
job?: string, };

export type GeneratedData = { seed: number, rows: number, 
/**
 * The first rows.
 */
preview: unknown[][], path: string | null, };

export type GitConflict = { key: string, path: string, name: string, kind: Kind | null, 
/**
 * Fields both sides changed differently.
 */
fields: Array<ConflictField>, 
/**
 * The side that deleted, when the other edited.
 */
deleted: ConflictSide | null, 
/**
 * Cannot compare by field: take a whole side or edit by hand.
 */
whole: boolean, hidden: boolean, };

export type GitFacts = { "state": "outside" } | { "state": "unknown" } | { "state": "new" } | { "state": "tracked", created: Commit, changed: Commit, commits: number, };

export type GitIdentity = { name: string, email: string, };

export type GitJob = { 
/**
 * A name set by the caller, to stop with `git.stop`.
 */
job: string, };

export type GitOperation = "merge" | "rebase" | "cherryPick" | "revert";

export type GitState = "missing" | "none" | "ready";

export type GitStatus = { state: GitState, 
/**
 * `null` when on a commit rather than a branch.
 */
branch: string | null, 
/**
 * Current commit, short. `null` when there is none.
 */
head: string | null, upstream: string | null, ahead: number, behind: number, 
/**
 * A merge or rebase in progress.
 */
operation: GitOperation | null, changes: Array<FileChange>, 
/**
 * Changed files outside the workspace directory. Never part of the app's commits.
 */
outside: number, 
/**
 * Those among them already staged.
 */
stagedOutside: number, conflictsOutside: number, remotes: Array<RemoteView>, };

/**
 * The gRPC part set for every request in a collection or folder.
 */
export type GroupGrpc = { definition: GrpcDefinition | null, };

export type GrpcAddParams = { 
/**
 * Dropped files, with content.
 */
files?: Array<GrpcNewFile>, 
/**
 * Files or directories chosen in a dialog.
 */
paths?: Array<string>, 
/**
 * Files missing at compile time: only copy the part of the directory holding them, and make it
 * an import path.
 */
missing?: Array<string>, 
/**
 * The user agreed to overwrite.
 */
overwrite?: boolean, };

export type GrpcAdded = { 
/**
 * With anything here no file has been copied.
 */
conflicts: Array<GrpcConflict>, 
/**
 * Added to `definition.files`.
 */
files: Array<string>, 
/**
 * Added to `definition.importPaths`.
 */
importPaths: Array<string>, 
/**
 * Missing files that the chosen place does not have.
 */
missed: Array<string>, };

export type GrpcAddress = { reading: GrpcReading | null, 
/**
 * The scheme comes from this variable, so the lock button cannot change it.
 */
variable: string | null, missing: Array<string>, error: string | null, };

export type GrpcCallParams = { 
/**
 * A name the UI gives, to send more messages and cancel.
 */
send: string, 
/**
 * Name of this tab's message log. Each call starts with an empty one.
 */
log: string, request: GrpcCompose, };

export type GrpcClosedBy = "server" | "you" | "deadline" | "network" | "app";

/**
 * The gRPC request being composed.
 */
export type GrpcCompose = { doc: GrpcDoc, 
/**
 * A saved item whose document is being edited.
 */
item?: string, 
/**
 * Folder or collection holding the unsaved item.
 */
parent?: string, environment?: string, 
/**
 * Draft ID of an unsaved item, so history knows which sends share a tab.
 */
draft?: string, 
/**
 * Trial values for undeclared variables. For this send only; not saved.
 */
trials?: { [key in string]: string }, 
/**
 * Answers for `{{?One-time code}}` variables. Not saved.
 */
answers?: { [key in string]: string }, };

export type GrpcConflict = { path: string, before: string, after: string, };

/**
 * Where to get the protobuf definition.
 */
export type GrpcDefinition = { 
/**
 * Ask the server even when a parent has a file.
 */
reflection: boolean, 
/**
 * A `.proto` file, a folder, a `.protoset` file or an https link. Paths are relative to the
 * workspace root.
 */
files: Array<string>, importPaths: Array<string>, };

export type GrpcDefinitionParams = { request: GrpcCompose, 
/**
 * Drops the stored one and reads or asks again.
 */
refresh?: boolean, 
/**
 * Asks the server when nothing is stored.
 */
ask?: boolean, 
/**
 * The app asks on leaving the address field; the user did not click.
 */
auto?: boolean, };

export type GrpcDefinitionView = { address: GrpcAddress, source: GrpcSource, 
/**
 * The collection or folder setting the definition.
 */
from?: string, 
/**
 * `None` without a definition.
 */
key?: string, services: Array<GrpcService>, problems: Array<GrpcProblem>, files: Array<string>, fetchedAt: number, 
/**
 * Why there is no method list yet.
 */
error?: string, hint?: GrpcHint, };

export type GrpcDetail = { kind: string, json: string, };

/**
 * A gRPC call as the user wrote it, with `{{variable}}` still in place.
 */
export type GrpcDoc = { name: string, description: string, tags: Array<string>, 
/**
 * `grpcs://`, `grpc://` or just host and port.
 */
url: string, 
/**
 * `package.Service/Method`.
 */
method: string, 
/**
 * Empty follows the folder, then the collection, then reflection.
 */
definition: GrpcDefinition | null, 
/**
 * The first message is that of a unary call; the rest are for streams.
 */
messages: Array<GrpcMessage>, metadata: Array<Field>, auth: AuthDoc | null, options: GrpcOptions, 
/**
 * Only `verifyTls`, `disabledTls` and `ciphers` have an effect.
 */
settings: SendSettings, };

export type GrpcEnumShape = { name: string, comment: string, values: Array<GrpcEnumValue>, };

export type GrpcEnumValue = { name: string, number: number, comment: string, deprecated: boolean, };

export type GrpcFieldShape = { name: string, jsonName: string, number: number, 
/**
 * The type of the value; for a map, the type of the map value.
 */
value: GrpcValueShape, repeated: boolean, 
/**
 * The key type when the field is a map.
 */
mapKey: string | null, oneof: string | null, comment: string, deprecated: boolean, };

export type GrpcFinishParams = { send: string, };

/**
 * What the app suggests doing right away when a call fails.
 */
export type GrpcHint = { "kind": "useTls" } | { "kind": "usePlain" } | { "kind": "definition" } | { "kind": "serverName", "name": string };

export type GrpcMessage = { name: string, 
/**
 * JSON.
 */
text: string, };

export type GrpcMessageShape = { name: string, comment: string, fields: Array<GrpcFieldShape>, };

export type GrpcMethod = { 
/**
 * `package.Service/Method`, exactly as on the wire and as written in the request file.
 */
path: string, comment: string, kind: GrpcMethodKind, input: string, output: string, deprecated: boolean, };

export type GrpcMethodKind = "unary" | "serverStream" | "clientStream" | "bidi";

export type GrpcNewFile = { 
/**
 * Relative to where the user chose, such as `api/shop.proto` when the whole `api` directory
 * was chosen.
 */
path: string, 
/**
 * Base64, since `.protoset` is binary.
 */
content: string, };

export type GrpcOptions = { 
/**
 * Empty means no limit.
 */
deadlineMs: number | null, 
/**
 * Name used for SNI and certificate checks when it differs from the host in the address.
 */
serverName: string, showDefaults: boolean, 
/**
 * Largest message to receive. Empty is 64 MB, 0 is no limit.
 */
maxMessageMb: number | null, };

/**
 * One mistake in the definitions.
 */
export type GrpcProblem = { 
/**
 * Empty when it cannot be tied to a file.
 */
file: string, line: number | null, column: number | null, text: string, 
/**
 * The name of an imported file that was not found.
 */
missing: string | null, };

/**
 * How the app reads the address, shown on the lock button next to the address field.
 */
export type GrpcReading = { tls: boolean, 
/**
 * The address states a scheme, so nothing is guessed.
 */
written: boolean, reason: string, };

export type GrpcResult = { kind?: GrpcMethodKind, code: number, name: string, 
/**
 * The meaning of the code, in English.
 */
explain: string, 
/**
 * The message the server sent with the code, or the app's message when the app closed the stream.
 */
message: string, details: Array<GrpcDetail>, metadata: Array<[string, string]>, trailers: Array<[string, string]>, sent: number, received: number, sentBytes: number, receivedBytes: number, 
/**
 * Number of first messages dropped from the body because they did not fit.
 */
dropped: number, closedBy: GrpcClosedBy, hint?: GrpcHint, };

export type GrpcSayParams = { send: string, text: string, };

export type GrpcService = { name: string, comment: string, methods: Array<GrpcMethod>, };

/**
 * Every type reachable from `root`.
 */
export type GrpcShape = { root: string, messages: Array<GrpcMessageShape>, enums: Array<GrpcEnumShape>, };

export type GrpcSource = "files" | "server";

export type GrpcTypeParams = { key: string, type: string, };

export type GrpcValueShape = { "kind": "scalar", "type": string } | { "kind": "message", "type": string } | { "kind": "enum", "type": string };

/**
 * HashiCorp Vault, or OpenBao since it speaks the same protocol.
 */
export type HashiCorp = { address: string, namespace: string, skipVerify: boolean, auth: VaultAuth, };

export type HeaderDifference = { name: string, kind: DifferenceKind, left: string | null, right: string | null, 
/**
 * Different but not counted, because it changes per send or the user ignored it.
 */
ignored: boolean, 
/**
 * The UI masks values until the user reveals them.
 */
secret: boolean, };

/**
 * A group of frequently used headers that can be inserted into any request. Stored in
 * `apivo.yaml` so the team shares them.
 */
export type HeaderPreset = { id: string, name: string, headers: Array<Field>, };

export type HealthCheck = { 
/**
 * Stable name of what was checked.
 */
id: string, ok: boolean, message: string, 
/**
 * What to do about it. Only when not ok.
 */
fix: string | null, };

/**
 * A waiting item: not yet received, or not yet sent.
 */
export type HeldItem = { id: string, name: string, reason: HeldReason, };

export type HeldReason = "broken" | "newer" | "notTaken" | "denied" | "invalid" | "unreviewed";

export type HistoryAction = "baseline" | "created" | "edited" | "moved" | "removed" | "restored" | "imported" | "synced" | "agent";

/**
 * One send, enough for one history row.
 */
export type HistoryEntry = { id: number, at: number, 
/**
 * ID of the saved request, or of the draft for a send from an unsaved tab.
 */
item: string | null, name: string, method: string, url: string, status: number | null, 
/**
 * Milliseconds.
 */
elapsed: number | null, 
/**
 * Body bytes after decompression.
 */
size: number | null, error: string | null, 
/**
 * `send` when the user sent it, `run` for a collection run.
 */
source: string, 
/**
 * Pinned by the user, so age cleanup keeps it.
 */
kept: boolean, };

export type HistoryFilter = { 
/**
 * Words that must appear in the name or URL, ignoring case and accents.
 */
text?: string, method?: string, outcome?: HistoryOutcome, kept?: boolean, item?: string, 
/**
 * Collection or folder ID: only requests inside it.
 */
within?: string, 
/**
 * Only rows older than this one, for loading more while scrolling.
 */
before?: number, limit?: number, };

export type HistoryId = { id: number, };

export type HistoryIds = { ids: Array<number>, };

export type HistoryOutcome = "success" | "clientError" | "serverError" | "noResponse";

export type HistorySettings = { enabled: boolean, saveResponses: boolean, 
/**
 * Responses larger than this (MB) keep only status and headers. 0 means no limit.
 */
maxResponseMb: number, 
/**
 * Sends kept, pinned ones not counted.
 */
keep: number, };

/**
 * Disk space history takes.
 */
export type HistoryUsage = { count: number, kept: number, bytes: number, };

export type HitPlace = { pointer: string, from: number, };

export type HopResponse = { status: number, reason: string, version: string, headers: Array<Pair>, headerBytes: number, bodyBytes: number, body: BodyPreview, };

export type HopView = { method: string, url: string, 
/**
 * `url` after masking. `null` when the URL had nothing to mask.
 */
maskedUrl: string | null, version: string, headers: Array<Pair>, headerBytes: number, 
/**
 * Body bytes that crossed the network.
 */
bodyBytes: number, body: BodyPreview, 
/**
 * `null` when the failure came before a response.
 */
response: HopResponse | null, timings: TimingsView, connection: ConnectionView | null, refusedCookies: Array<RefusedCookieView>, };

export type HttpChoice = "1.1" | "2" | "auto";

export type IgnoreParams = { items: Array<ScanItem>, places: Array<ScanSpotRef>, reason?: string, 
/**
 * Removes them from the list, to undo.
 */
undo?: boolean, };

export type ImportCounts = { collections: number, folders: number, requests: number, examples: number, environments: number, variables: number, headerPresets: number, };

export type ImportDone = { 
/**
 * What was just added or replaced, in the order of the plan.
 */
items: Array<ImportedItem>, 
/**
 * Number of global variables added or changed.
 */
globals: number, 
/**
 * Number of header presets added.
 */
headerPresets: number, notes: Array<DoneNote>, 
/**
 * Number of notes left out of `notes` because there were too many.
 */
unlisted: number, };

export type ImportError = { message: string, line: number | null, column: number | null, };

export type ImportFile = { id: string, 
/**
 * Empty for pasted text.
 */
name: string, 
/**
 * Path on this machine. Only with it can the file be followed.
 */
path: string | null, format: string | null, formatName: string | null, error: ImportError | null, 
/**
 * Name of the collection already holding every variable of this `.env` file.
 */
coveredBy: string | null, options: Array<OptionSpec>, chosen: Record<string, JsonValue>, counts: ImportCounts, collections: Array<FoundCollection>, 
/**
 * Set when the workspace already has the collection of this specification.
 */
update: ImportUpdate | null, requests: Array<OutlineNode>, environments: Array<FoundEnvironment>, globals: Array<FoundGlobal>, notes: Array<ImportNote>, 
/**
 * Notes not in `notes` because there were too many.
 */
unlisted: number, };

export type ImportId = { id: string, };

export type ImportNote = { 
/**
 * Name of the item the note is about, empty for the whole file.
 */
place: string, text: string, };

export type ImportPlan = { files: Array<ImportFile>, 
/**
 * Unrecognised files in a directory or archive. Only the first names.
 */
ignored: Array<string>, ignoredCount: number, };

export type ImportRun = { path?: string, 
/**
 * File content, when dragged onto the window: the app then has no path.
 */
text?: string, };

export type ImportSource = { "type": "path", path: string, } | { "type": "text", text: string, 
/**
 * The branch and folder the user chose for a repository address, replacing what the
 * address says.
 */
branch?: string, folder?: string, } | { "type": "file", name: string, content: string, };

/**
 * A collection that can take what is new in the specification instead of being imported again.
 */
export type ImportUpdate = { collection: string, 
/**
 * What to compare it with: a path, or the address as the user gave it.
 */
source: string, 
/**
 * Whether it remembers a specification, so that edits are told from what it was given.
 */
linked: boolean, };

export type ImportVault = { path: string, password?: string, onTaken: OnTaken, };

export type ImportedItem = { id: string, kind: Kind, name: string, };

export type ImportedSecret = { name: string, hasValue: boolean, domains: Array<string>, 
/**
 * The vault already has an item of this name.
 */
taken: boolean, };

export type IncomingView = { turn: number, 
/**
 * Milliseconds from send to headers.
 */
waited: number, events: number, 
/**
 * The body is text, readable with `response.tail`.
 */
textual: boolean, response: ResponseView, };

export type InsertTree = { tree: ItemTree, place: Spot, };

/**
 * The introduction for first-time users. It is something the app remembers, not a user setting, so
 * it does not travel in the settings file.
 */
export type IntroSettings = { 
/**
 * The current step, to resume there after quitting midway. 0 means never shown.
 */
step: number, 
/**
 * Finished, skipped, or this machine used the app before.
 */
done: boolean, 
/**
 * A tour is still owed, offered after the first response.
 */
tourDue: boolean, };

/**
 * What someone needs to choose a password. The code is shown only this once.
 */
export type Invitation = { login: string, link: string, code: string, expiresAt: number, };

export type ItemFacts = { path: string, 
/**
 * Relative to the workspace directory.
 */
inside: string, 
/**
 * Byte.
 */
size: number, 
/**
 * Unix milliseconds. Empty when the disk records no creation time.
 */
created: number | null, modified: number | null, git: GitFacts, };

export type ItemHistory = { id: string, };

export type ItemId = { id: string, };

/**
 * An item with everything inside.
 */
export type ItemTree = { id: string, doc: Doc, children: Array<ItemTree>, };

export type ItemView = { id: string, kind: Kind, doc: Doc, 
/**
 * Sent back on save, to detect outside edits.
 */
revision: string, path: string, 
/**
 * IDs of the containing levels, collection first.
 */
ancestors: Array<string>, };

export type Join = { server: string, workspace?: string, 
/**
 * Who else can open the workspace being created. Ignored when joining one.
 */
access?: Sharing, };

export type JsonOptions = { 
/**
 * JSONPath to the array holding the rows. Empty means the first array of objects found.
 */
rows?: string, };

export type JsonPlace = { path: string, 
/**
 * `string`, `number`, `integer`, `boolean`, `object`, `array` or `null`.
 */
kind: string, };

export type JsonValue = number | string | boolean | Array<JsonValue> | { [key in string]: JsonValue } | null;

export type JwtView = { header: JsonValue, claims: JsonValue, };

export type KeepBody = "whole" | "head";

export type KeepCopies = { server: string, folder: string, keep: number, };

export type KeepHistory = { ids: Array<number>, kept: boolean, };

export type KeyInfo = { id: string, name: string, account: string, accountName: string, 
/**
 * The owner is a service account, whose keys the people looking after it may rotate.
 */
service: boolean, 
/**
 * Last four characters of the token.
 */
hint: string, limits: KeyLimits, createdAt: number, usedAt: number | null, usedIp: string | null, expiresAt: number | null, off: boolean, revokedAt: number | null, };

/**
 * What a key may do, intersected with its creator's rights at the time of the call. An unknown
 * field rejects the whole key: a limit an old server does not understand must not turn into no
 * limit.
 */
export type KeyLimits = { 
/**
 * `read`, `run`, `write` or `backup`. Empty means everything the creator can do.
 */
acts?: string, workspace?: string, root?: string, 
/**
 * May manage other keys of the same account.
 */
keys?: boolean, };

export type KeyPolicy = { 
/**
 * `null`: no limit.
 */
maxDays: number | null, };

export type KeystoreAwsProfile = { name: string, needsLogin: boolean, problem: string | null, };

export type KeystoreEntry = { name: string, place: string, folder: boolean, 
/**
 * Name of the vault item taken from exactly this place.
 */
linked: string | null, };

export type KeystoreFailure = { 
/**
 * Connection name.
 */
store: string, 
/**
 * Vault item name.
 */
item: string, };

export type KeystoreId = { id: string, };

export type KeystoreList = { stores: Array<KeystoreView>, 
/**
 * Names of stores created by a newer app that this one cannot read.
 */
unreadable: Array<string>, };

export type KeystorePage = { entries: Array<KeystoreEntry>, next: string | null, };

export type KeystoreReach = { signedIn: boolean, detail: string, };

export type KeystoreSignInState = "waiting" | "done" | "failed" | "cancelled";

export type KeystoreSignInView = { 
/**
 * Connection ID.
 */
store: string, step: Step, state: KeystoreSignInState, 
/**
 * The page to open.
 */
url: string | null, 
/**
 * The code to confirm on that page.
 */
code: string | null, until: number | null, error: string | null, };

export type KeystoreState = { "type": "ready", 
/**
 * Session expiry, Unix milliseconds.
 */
until: number | null, } | { "type": "signedOut" } | { "type": "noCredentials" } | { "type": "signingIn" } | { "type": "failed", reason: string, at: number, } | { "type": "locked" };

export type KeystoreTools = { 
/**
 * Programs found on the machine.
 */
found: Array<string>, 
/**
 * There is the `~/.vault-token` of the `vault` command.
 */
vaultTokenFile: boolean, awsProfiles: Array<KeystoreAwsProfile>, 
/**
 * `false` when this build is not allowed to run programs.
 */
programs: boolean, };

export type KeystoreView = { id: string, name: string, config: Config, remember: boolean, 
/**
 * Names of the sign-in keys filled in. Their values never leave Rust.
 */
filled: Array<string>, state: KeystoreState, 
/**
 * How to sign in, when there is something to sign in to.
 */
step: Step | null, 
/**
 * Holds a session, so can sign out.
 */
signedIn: boolean, 
/**
 * Vault items taken from this store.
 */
items: number, };

export type Kind = "collection" | "folder" | "request" | "environment" | "dataset" | "websocket" | "grpc" | "mock";

export type KnownWorkspace = { id: string, path: string, name: string, openedAt: number, starred: boolean, archivedAt: number | null, presence: Presence, 
/**
 * Why `apivo.yaml` cannot be read.
 */
problem: string | null, 
/**
 * The current Git branch, or short commit hash when on none.
 */
branch: string | null, look: Look | null, };

export type Language = "system" | "vi" | "en";

export type LargeBody = { size: number, 
/**
 * Bytes left when keeping only the head.
 */
head: number, binary: boolean, };

export type LastSendParams = { item: string, };

/**
 * Variables that do not travel, or travel without values.
 */
export type LeftVariables = { 
/**
 * Name of the collection or environment holding them.
 */
name: string, variables: Array<string>, };

export type Level = "log" | "info" | "warn" | "error" | "debug";

/**
 * Says that this request takes its content from another request.
 */
export type LinkDoc = { 
/**
 * ID of the original.
 */
to: string, 
/**
 * The parts written here. A part not listed is read from the original and is not in this file.
 */
own: Array<LinkPart>, };

export type LinkMany = { store: string, items: Array<NewLink>, 
/**
 * Shared by every item.
 */
domains?: Array<string>, };

export type LinkNode = { to: string, 
/**
 * The original is no longer in the workspace.
 */
lost: boolean, };

/**
 * A part of a request that can follow the original or be written separately. Each part
 * matches one section the user sees in the editor.
 */
export type LinkPart = "name" | "address" | "params" | "auth" | "headers" | "body" | "scripts" | "settings" | "docs" | "examples";

export type LinkState = { mode: SyncMode, phase: Phase, why: StopReason | null, 
/**
 * A sentence saying why it stopped or is offline.
 */
message: string | null, 
/**
 * Changes the server has not received.
 */
pending: number, 
/**
 * Conflicts waiting for a choice.
 */
questions: number, 
/**
 * Things waiting: broken files, needing a newer app, not editable, to be reviewed.
 */
held: number, syncedAt: number | null, server: ServerRef | null, 
/**
 * User name in use on that server.
 */
account: string | null, removals: Array<Removal>, branch: BranchNote | null, 
/**
 * IDs of items with open conflicts.
 */
asking: Array<string>, 
/**
 * The workspace is in a Git repository.
 */
git: boolean, };

export type LinkVaultItem = { 
/**
 * Missing adds a new item.
 */
id?: string, name: string, store: string, place: string, domains?: Array<string>, note?: string, };

export type LinkedVaultItem = { id: string, };

export type ListKeys = { server: string, 
/**
 * Every key of the team rather than one's own.
 */
team: boolean, };

export type ListTemplates = { language: TemplateLanguage, };

export type LoadDatasetSource = { id: string, doc?: DatasetDoc, source: string, 
/**
 * Reads the file again even with a cache.
 */
fresh?: boolean, job: string, };

/**
 * What this machine keeps for a workspace that its directory does not.
 */
export type LocalData = { secrets: number, drafts: number, history: number, trash: number, };

/**
 * This machine's own value of a variable.
 */
export type LocalValue = { name: string, 
/**
 * `null` when secret, or deleted by a script.
 */
value: JsonValue | null, secret: boolean, removed: boolean, };

export type LocateFile = { id: string, };

export type LocatedFile = { path: string, };

export type LogEntry = { id: number, at: number, what: string, item: string, kind: string, 
/**
 * The item name, or a count for summary rows.
 */
name: string, by: string, };

export type LogName = { log: string, };

export type LogPage = { 
/**
 * Only rows older than this one.
 */
before?: number, };

export type LoginAnswer = { login: string, 
/**
 * The whole browser address after signing in.
 */
address: string, };

export type LoginOf = { login: string, };

export type LoginState = "waiting" | "exchanging" | "done" | "failed" | "cancelled";

/**
 * What the user has to do.
 */
export type LoginStep = { "type": "browser", 
/**
 * The sign-in page to open.
 */
url: string, 
/**
 * Where the browser returns.
 */
callback: string, 
/**
 * The app receives the answer itself. Otherwise catch it in the sign-in window or paste
 * it.
 */
listens: boolean, } | { "type": "device", code: string, page: string, 
/**
 * The page with the code filled in.
 */
filledPage: string | null, };

export type LoginView = { 
/**
 * A name the UI gives.
 */
id: string, state: LoginState, step: LoginStep | null, 
/**
 * When the app stops waiting, Unix milliseconds.
 */
until: number | null, 
/**
 * An answer was rejected but the app is still waiting.
 */
notice: string | null, error: string | null, token: TokenView | null, };

export type Look = { 
/**
 * `#rrggbb`. Empty uses the app's colour.
 */
accent: string, tint: Tint, };

export type LookAtFile = { 
/**
 * Absolute, or relative to the workspace directory.
 */
path: string, options?: ReadOptions, };

export type LookForTools = { 
/**
 * Ask the shell again, since the user may have just installed something. Asking can take
 * seconds.
 */
again?: boolean, };

export type MadeExample = { 
/**
 * `null` when the body is too large and must be confirmed, see `large`.
 */
example: ExampleDoc | null, 
/**
 * Places masked as secret.
 */
masked: number, 
/**
 * The binary body holds a secret so it was not kept.
 */
bodyDropped: boolean, large: LargeBody | null, };

export type MadeFromCall = { item: string, example: string, };

export type MadeMock = { mock: string, 
/**
 * The collection the mock uses, if any.
 */
collection: string | null, 
/**
 * `true` when the collection was just created with the mock.
 */
created: boolean, 
/**
 * What could not be converted.
 */
warnings: Array<string>, };

export type MakeExample = { 
/**
 * `SendReport::id` of the response still in memory.
 */
report: string, response: ResponseView, 
/**
 * The request as sent.
 */
request: Compose, name: string, 
/**
 * The answer when the body is too large.
 */
keep?: KeepBody, };

export type MakeFrom = { "type": "collection", id: string, } | { "type": "spec", source: ImportSource, } | { "type": "json", method: string, path: string, status: number, body: string, } | { "type": "template", template: MockTemplate, } | { "type": "sends", ids: number[], } | { "type": "rows", paths: Array<string>, } | { "type": "dataset", id: string, } | { "type": "blank" } | { "type": "cart" } | { "type": "postman", path: string, };

export type MakeMock = { from: MakeFrom, 
/**
 * The environment providing variables for response templates.
 */
environment?: string, 
/**
 * Answer with code. Only for collections and API documents; empty answers with examples.
 */
code?: MockMode, 
/**
 * Code regenerates when the source changes and nobody has edited it.
 */
sync?: boolean, };

export type MarkParams = { keys: Array<string>, status: ScanStatus, reason?: string, };

export type MarkResolved = { key: string, };

export type MediaPiece = "opening" | "middle";

export type MemberInfo = { id: string, login: string, name: string, 
/**
 * `owner`, `teamManager`, `admin`, `developer` or empty.
 */
role: string, active: boolean, 
/**
 * Has chosen a password.
 */
joined: boolean, 
/**
 * Live sign-ins.
 */
devices: number, 
/**
 * Milliseconds since 1970 of the latest call with any of their keys.
 */
seen: number | null, online: boolean, 
/**
 * The person asking.
 */
you: boolean, 
/**
 * Roles the person asking may give this one. Empty when the role cannot be changed.
 */
canGive: Array<string>, canTurnOff: boolean, canReset: boolean, };

export type Members = { people: Array<MemberInfo>, 
/**
 * Roles the person asking may give to someone new.
 */
canAdd: Array<string>, };

export type Message = { headers: Array<[string, string]>, body: string, 
/**
 * `body` is base64 because it is not text.
 */
base64: boolean, 
/**
 * Only the start is kept.
 */
cut: boolean, };

export type MessageFilter = { side?: MessageSide, 
/**
 * Only these labels.
 */
labels?: Array<string>, hiddenLabels?: Array<string>, 
/**
 * Search labels, tags and content, ignoring case.
 */
text?: string, };

/**
 * Positions count from the session's first matching message, the oldest being 0, so a message's
 * position does not change as messages arrive or are dropped.
 */
export type MessagePage = { 
/**
 * Held messages within the asked positions, in position order.
 */
rows: Array<MessageRow>, 
/**
 * The position right after the newest match.
 */
total: number, 
/**
 * Matches dropped, which is also the position of the oldest held match.
 */
base: number, 
/**
 * Messages of the session dropped, matching or not.
 */
dropped: number, 
/**
 * Sequence number of the oldest held message.
 */
oldest: number | null, };

export type MessageRow = { seq: number, 
/**
 * Unix milliseconds.
 */
at: number, side: MessageSide, label: string, tags: Array<[string, string]>, kind: PayloadKind, preview: string, 
/**
 * Bytes of the whole content.
 */
size: number, state: string, pair: number | null, };

export type MessageSide = "received" | "sent" | "other";

export type MessageText = { 
/**
 * Milliseconds since the previous message of the session.
 */
sincePrevious: number | null, kind: PayloadKind, text: string, 
/**
 * The text is only the start of the content.
 */
cut: boolean, 
/**
 * Number of bytes of the whole content.
 */
size: number, };

export type MetricsBin = { 
/**
 * Start of this bucket, in milliseconds.
 */
at: number, numbers: MetricsNumbers, };

/**
 * Statistics of the runs in one bucket.
 */
export type MetricsNumbers = { 
/**
 * Runs that really sent.
 */
runs: number, 
/**
 * Failed runs, blocked ones included.
 */
failed: number, 
/**
 * Scheduled runs that did not happen.
 */
missed: number, 
/**
 * Milliseconds waiting on servers, over all requests.
 */
average: number | null, p95: number | null, };

export type MetricsParams = { id: string, from: number, to: number, 
/**
 * Number of equal buckets, at most 120.
 */
bins: number, };

/**
 * A UI error nothing caught.
 */
export type Mishap = { 
/**
 * The broken part, such as `tab:item`.
 */
place: string, name: string, message: string, stack: string, };

/**
 * What to do with runs missed because the machine was off, asleep or the app closed.
 */
export type Missed = "once" | "skip";

export type Mixed = { 
/**
 * What the item will become, as YAML.
 */
text: string, };

export type Mixing = { question: string, 
/**
 * Keys of places taken from the other version.
 */
other: Array<string>, 
/**
 * Also shows typed secrets.
 */
reveal: boolean, };

export type MockAddress = { 
/**
 * ID of the environment holding the variables.
 */
environment: string, name: string, };

/**
 * What the mock answers with.
 */
export type MockAnswers = "examples" | "code";

/**
 * Quick counts of the calls of one run.
 */
export type MockCounts = { total: number, matched: number, unmatched: number, faulted: number, 
/**
 * Number of calls not recorded in time.
 */
dropped: number, 
/**
 * Number of calls of each request.
 */
requests: { [key in string]: number }, };

export type MockDoc = { name: string, description: string, 
/**
 * ID of the collection that provides the examples.
 */
collection: string | null, 
/**
 * ID of the environment that provides variable values for response templates.
 */
environment: string | null, port: number, 
/**
 * Send the headers that let a browser call from another page.
 */
cors: boolean, match: MockMatch, 
/**
 * The base URL variable the app points at this mock.
 */
address: MockAddress | null, answers?: MockAnswers, 
/**
 * A body larger than this is not preloaded into `req.body` for code, for example `5mb` or
 * `unlimited`.
 */
maxBody?: string, 
/**
 * Each session keeps its own state.
 */
sessions?: boolean, 
/**
 * The source the code was generated from.
 */
from?: MockFrom, scenarios: Array<MockScenario>, 
/**
 * The files in `lib/`. Present only when read from the mock's folder; a copy read from the
 * YAML alone has `null`, and writing it touches no files.
 */
helpers?: Array<MockHelper>, };

export type MockEndpoints = { endpoints: Array<EndpointView>, 
/**
 * The address declared by `// @endpoint` in code.
 */
code: Array<CodeEndpoint>, warnings: Array<string>, 
/**
 * Why the mock cannot run yet.
 */
problem: string | null, };

/**
 * Things done wrong on purpose to test an app.
 */
export type MockFaults = { 
/**
 * Milliseconds to wait before answering.
 */
delayMs?: number, 
/**
 * When set, the delay is random between `delay_ms` and this number.
 */
delayMaxMs?: number, 
/**
 * Beyond this many calls in one minute, answer 429.
 */
perMinute?: number, 
/**
 * This many first calls to each address fail.
 */
failFirst?: number, 
/**
 * Status for failures. Without `fail_first`, every call returns it.
 */
status?: number, 
/**
 * Percentage of calls that return a random 5xx error.
 */
chaosPercent?: number, end?: FaultEnd, 
/**
 * Apply only to these addresses, for example `POST /orders/*`. Empty means every address.
 */
only: Array<string>, };

export type MockFile = { 
/**
 * As the code's `require` writes it: `data/…` or `../_lib/…`.
 */
name: string, path: string, size: number, 
/**
 * `null` when not text.
 */
text: string | null, };

export type MockFrom = { kind: MockSourceKind, 
/**
 * Collection ID, path or link. Several data files are one path per line.
 */
ref: string, mode: MockMode, 
/**
 * Hash of the files from the last generation.
 */
hash: string, 
/**
 * Regenerate right away when the source changes and the code has not been edited by hand.
 */
sync: boolean, };

/**
 * A shared file in `lib/`.
 */
export type MockHelper = { 
/**
 * File name without `.js`.
 */
name: string, code: string, };

export type MockId = { mock: string, };

/**
 * How to pick an example beyond method and path.
 */
export type MockMatch = { 
/**
 * The incoming request body must equal the example's body.
 */
body: boolean, 
/**
 * Headers with these names must equal the example's headers.
 */
headers: Array<string>, 
/**
 * Accept a path segment with a small typo.
 */
loose: boolean, };

export type MockMode = "static" | "stateful";

export type MockNode = { collection: string | null, port: number, answers: MockAnswers, };

export type MockRunId = { run: number, };

export type MockRunIds = { ids: number[], };

export type MockRunView = { id: number, mock: string, name: string, 
/**
 * `app`, `cli` or `run`.
 */
source: string, at: number, endedAt: number | null, 
/**
 * `running`, `stopped` or `interrupted`.
 */
state: string, port: number, counts: MockCounts, };

export type MockRunning = { mock: string, 
/**
 * `null` when another program on the machine runs this mock, such as `apivo mock run`.
 */
run: number | null, port: number, url: string, 
/**
 * Address for other machines on the network, when this run allows it.
 */
lanUrl: string | null, scenario: string, 
/**
 * Faults set for this run only.
 */
faults: MockFaults | null, busy: PortBusy | null, counts: MockCounts, 
/**
 * Where the code is broken; the last working version still answers.
 */
problem: CodeProblem | null, };

export type MockRuns = { 
/**
 * Empty means every mock.
 */
mock?: string, };

export type MockScenario = { 
/**
 * Lowercase letters, digits, `-` and `_`, because the name travels in a header.
 */
name: string, default: boolean, 
/**
 * Request ID to the ID of the example always returned for that request.
 */
pins: { [key in string]: string }, faults: MockFaults, 
/**
 * Content of the `<name>.js` file. `null` when not read from the folder, or the scenario has
 * no code.
 */
code?: string, };

export type MockSettings = { 
/**
 * Runs kept per mock.
 */
keep: number, };

export type MockSourceKind = "collection" | "spec" | "rows" | "sample" | "dataset";

export type MockStateView = { 
/**
 * Sessions holding data. The empty session is the shared one.
 */
sessions: Array<string>, session: string, values: Record<string, unknown>, };

export type MockStates = { mock: string, session?: string, 
/**
 * The state when a past run ended.
 */
run?: number, };

export type MockTemplate = "users" | "products" | "orders" | "posts";

export type Mode = { id: string, name: string, description: string | null, };

export type Modes = { current: string, all: Array<Mode>, };

/**
 * How a collection differs from when the user fixed the request list.
 */
export type MonitorChanges = { 
/**
 * New requests the monitor has not run.
 */
added: Array<ChangedRequest>, 
/**
 * Requests that are gone.
 */
removed: Array<ChangedRequest>, };

/**
 * The schedule for running a collection, a folder or a few requests, in `monitors/<name>.yaml`.
 *
 * The file only says what to run and when. Whether it runs on a given machine is that machine's
 * own choice.
 */
export type MonitorDoc = { name: string, description: string, 
/**
 * ID of the collection, folder or request to run.
 */
targets: Array<string>, 
/**
 * IDs of every request present when the user picked requests or ordered them. Requests outside
 * this list do not run on their own. Empty always runs exactly what the collection has.
 */
known: Array<string>, schedule: Schedule, run: RunConfig, 
/**
 * Send settings of the monitor, overriding the app's general settings. Request settings still
 * win.
 */
send: SendSettings, alert: AlertDoc, };

export type MonitorFile = { summary: MonitorSummary, doc: MonitorDoc, 
/**
 * Passed back on save, so an outside change is not overwritten.
 */
revision: string, 
/**
 * Vault items the monitor may copy.
 */
vaultCopies: Array<string>, };

export type MonitorHealth = "unknown" | "healthy" | "unhealthy";

export type MonitorId = { id: string, };

export type MonitorMetrics = { total: MetricsNumbers, bins: Array<MetricsBin>, 
/**
 * Most failures first, then slowest.
 */
requests: Array<RequestMetrics>, };

export type MonitorPoint = { id: number, 
/**
 * The run whose details can be viewed. `null` when this one sent nothing.
 */
run: number | null, at: number, 
/**
 * The scheduled time this run serves.
 */
slot: number | null, trigger: RunTrigger, outcome: PointOutcome, 
/**
 * The main thing that happened, empty when everything passed.
 */
note: string, 
/**
 * Milliseconds.
 */
elapsed: number, requests: number, 
/**
 * Failed requests.
 */
bad: number, tests: number, testsFailed: number, 
/**
 * Average milliseconds waiting on the server.
 */
average: number | null, items: Array<PointItem>, };

/**
 * How much of each monitor's runs to keep.
 */
export type MonitorSettings = { 
/**
 * Recent runs whose details stay viewable.
 */
keepRuns: number, 
/**
 * Recent failed runs whose details stay viewable.
 */
keepBad: number, 
/**
 * Days to keep run results.
 */
keepDays: number, };

export type MonitorSummary = { id: string, name: string, description: string, 
/**
 * File path relative to the workspace. Empty when the monitor was deleted.
 */
path: string, targets: Array<string>, environment: string | null, schedule: Schedule, 
/**
 * Runs on schedule on this machine.
 */
enabled: boolean, health: MonitorHealth, 
/**
 * Consecutive failures up to the latest run.
 */
failures: number, last: MonitorPoint | null, 
/**
 * Next scheduled time, when on.
 */
nextAt: number | null, running: boolean, 
/**
 * Why the monitor cannot run on schedule: broken file or bad schedule.
 */
problem: string | null, removedAt: number | null, };

export type MoveItems = { ids: Array<string>, place: Spot, };

export type MoveParams = { 
/**
 * Directory of the workspace to fix; missing means the open one.
 */
root?: string, 
/**
 * Edited versions of every item that differ from the file.
 */
drafts: Array<ScanItem>, places: Array<ScanSpotRef>, target: MoveTarget, };

export type MoveTarget = { "kind": "variable" } | { "kind": "vault", name: string, domains: Array<string>, };

export type Moved = { 
/**
 * Old places of every moved item, to undo with `item.putBack`.
 */
undo: Array<Placed>, brought: Brought | null, };

/**
 * One item move, enough to revert.
 */
export type MovedItems = { created: Array<string>, trash: Array<string>, };

export type MovedSecret = { 
/**
 * Name of the variable or vault item holding the value.
 */
name: string, 
/**
 * Places replaced.
 */
places: number, };

/**
 * Signing in moves workspaces connected to the old server to this address.
 */
export type MovedServer = { 
/**
 * The remembered address of that server.
 */
from: string, workspaces: Array<string>, };

export type NameForFolder = { name: string, };

/**
 * An environment with variables the moving items use.
 */
export type NeededEnvironment = { id: string, name: string, color: string, 
/**
 * Names of the used variables.
 */
uses: Array<string>, 
/**
 * Names of secret variables with a value on this machine. Their values do not travel.
 */
secrets: Array<string>, 
/**
 * The destination already has this environment.
 */
exists: boolean, };

export type Needs = { environments: Array<NeededEnvironment>, secrets: Array<LeftVariables>, 
/**
 * Used variables living in collections that do not move.
 */
variables: Array<LeftVariables>, 
/**
 * Names of items with unsaved text. That text is not in the file and does not travel.
 */
unsaved: Array<string>, };

export type NeedsOf = { ids: Array<string>, from?: string, to?: string, 
/**
 * The receiving folder or collection, for moves within one workspace.
 */
into?: string, };

export type NewKey = { 
/**
 * Shown only this once.
 */
token: string, key: KeyInfo, };

export type NewLink = { name: string, place: string, };

export type NextRuns = { cron: string, 
/**
 * Empty means the machine's time zone.
 */
timezone: string, };

export type NoParams = Record<symbol, never>;

export type NodesParams = { ids: Array<string>, };

/**
 * Parameters of a method that needs none.
 */
export type Nothing = Record<symbol, never>;

export type OmissionNote = { "code": "itemNotWritten", kind: string, } | { "code": "broken", path: string, why: string, } | { "code": "inheritsFrom", base: string, } | { "code": "environmentLook" } | { "code": "environmentDescription" } | { "code": "status", status: string, } | { "code": "savedRuns", names: string, } | { "code": "attachedEnvironments" } | { "code": "sharedHeaders" } | { "code": "ownProxy" } | { "code": "headerPresets", names: string, } | { "code": "tags", names: string, } | { "code": "unknownKeys", names: string, } | { "code": "ownSyntax", names: string, } | { "code": "vaultInText", names: string, } | { "code": "vaultPointers", names: string, } | { "code": "postmanAuth", kind: string, reason: string, } | { "code": "link" } | { "code": "linkOutside" } | { "code": "savedBodies", count: number, } | { "code": "baseline" } | { "code": "oldUrlRules" } | { "code": "attachment", path: string, } | { "code": "authNotWritten", kind: string, } | { "code": "awsNeedsVsCode" } | { "code": "restClientSkipsEnvFiles" } | { "code": "requestScripts" } | { "code": "sharedScripts" } | { "code": "requestChecks" } | { "code": "sharedChecks" } | { "code": "readerMayNotKnow", names: string, } | { "code": "examplesNotWritten" } | { "code": "bodyMarks" } | { "code": "binaryPart", name: string, } | { "code": "loginOutside" } | { "code": "environmentsOutside" } | { "code": "protoFiles", names: string, };

export type OnTaken = "keep" | "replace";

export type OneCall = { run: number, seq: number, 
/**
 * The user just asked to reveal masked values.
 */
open?: boolean, };

export type OnePassword = { signIn: OnePasswordSignIn, 
/**
 * Account URL or ID, when the machine has several accounts.
 */
account: string, };

export type OnePasswordSignIn = "app" | "serviceAccount";

export type OneService = { server: string, service: string, };

export type OnlinePerson = { id: string, name: string, };

export type OpenWorkspace = { path: string, };

export type OpenedHistory = { request: SentRequest, 
/**
 * `false` when the response body was not stored, by setting or size.
 */
bodySaved: boolean, report: SendReport, };

export type OpenedRun = { entry: RunEntry, setup: RunSetup, items: Array<RunItemInfo>, 
/**
 * `null` while running.
 */
summary: RunSummary | null, };

/**
 * A choice the UI draws without knowing what it is for. The UI names it for the user
 * by `id`, because the UI has several languages.
 */
export type OptionSpec = { id: string, } & ({ "type": "toggle", default: boolean, } | { "type": "number", default: number, max: number, } | { "type": "choice", default: string, values: Array<string>, } | { "type": "text", default: string, });

export type Origin = "environment" | "collection" | "globals" | "vault" | "dataset";

export type OtherApp = "insomnia" | "thunderClient" | "bruno";

/**
 * An item being composed, of any type, for work done before sending or connecting.
 */
export type Outgoing = { doc: Doc, 
/**
 * A saved item whose document is being edited.
 */
item?: string, 
/**
 * Folder or collection holding the unsaved item.
 */
parent?: string, environment?: string, 
/**
 * Draft ID of an unsaved item, so history knows which sends share a tab.
 */
draft?: string, 
/**
 * Trial values for undeclared variables. For this send only; not saved.
 */
trials?: { [key in string]: string }, 
/**
 * Answers for `{{?One-time code}}` variables. Not saved.
 */
answers?: { [key in string]: string }, };

export type OutlineNode = { kind: Kind, name: string, 
/**
 * Requests only.
 */
method: string | null, children: Array<OutlineNode>, };

export type Overview = { version: string, 
/**
 * Milliseconds the server has been running.
 */
runningFor: number, people: number, invited: number, turnedOff: number, online: Array<OnlinePerson>, workspaces: Array<WorkspaceSize>, 
/**
 * Live API keys that stop working within seven days.
 */
keysExpiring: number, };

/**
 * The local value of a non-secret variable.
 */
export type OwnValue = { name: string, value: JsonValue, 
/**
 * The "script deleted this variable" state; `value` is then unused.
 */
removed: boolean, };

/**
 * The app's current colours, so the page does not look out of place.
 */
export type PageTheme = { dark: boolean, background: string, surface: string, text: string, border: string, accent: string, };

/**
 * The page text follows the app language.
 */
export type PageWords = { title: string, error: string, blocked: string, blockedWhy: string, broken: string, 
/**
 * Precedes the line number of a template error.
 */
line: string, };

export type Pair = { name: string, value: string, 
/**
 * The UI masks this until the user reveals it.
 */
secret: boolean, };

/**
 * A level containing a request, and what the request inherits from it.
 */
export type ParentLevel = { id: string, kind: Kind, name: string, headers: Array<Field>, auth: AuthDoc | null, scripts: Scripts, checks: Array<CheckDoc>, settings: SendSettings, };

export type ParseCurl = { text: string, };

export type ParsedCurl = { requests: Array<RequestDoc>, notes: Array<CurlNote>, };

export type PartChange = { 
/**
 * Key in the file, such as `headers` or `body`.
 */
part: string, kind: PartChangeKind, 
/**
 * The row or entry that changed: a header, variable or example name, a settings key.
 */
name: string | null, 
/**
 * Number of differing lines, for entries that are multi-line text.
 */
lines: number | null, };

export type PartChangeKind = "added" | "removed" | "changed";

/**
 * One part of a `multipart/form-data` body.
 */
export type PartDoc = { name: string, type: PartKind, value: string, files: Array<string>, 
/**
 * File content as base64, when the collection carries the content instead of a path. Ignored
 * once a file on this machine is chosen.
 */
content: string, contentType: string, fileName: string, description: string, enabled: boolean, };

export type PartKind = "text" | "file";

export type PartOf = "source" | "view";

export type PasswordKind = "userpass" | "ldap" | "okta";

export type PasteCookies = { 
/**
 * A `Cookie` header value, or one or more `Set-Cookie` lines.
 */
text: string, 
/**
 * For cookies that name no domain.
 */
domain: string, };

export type PastedCookies = { 
/**
 * With any fault nothing is added.
 */
problem: CookieProblem | null, done: AddedCookies | null, };

export type PathPart = string | number;

export type PatternId = { id: string, };

export type PatternTrial = { matches: Array<SampleMatch>, workspaces: Array<TriedWorkspace>, };

/**
 * How the content is written as text.
 */
export type PayloadKind = "text" | "json" | "xml" | "html" | "base64" | "hex";

export type Peek = { 
/**
 * Invite link or a typed address.
 */
text: string, };

/**
 * Which server this address is, before typing a password into it.
 */
export type Peeked = { 
/**
 * The ID the server gave. Pass it back to `remote.signIn`.
 */
server: string, address: string, 
/**
 * Fingerprint to pin, as hex. `null` when the operating system trusts the certificate.
 */
pin: string | null, 
/**
 * A fingerprint just seen that no invite link confirms: the user must compare.
 */
unconfirmed: boolean, 
/**
 * This server name was added before.
 */
known: string | null, 
/**
 * Set when this place claims to be a known server without any proof.
 */
moved: MovedServer | null, 
/**
 * The person can sign in on the server's own page: it offers that, and the certificate is one
 * the browser accepts too.
 */
browser: boolean, };

export type Phase = "off" | "idle" | "working" | "offline" | "signedOut" | "paused" | "stopped";

/**
 * Where the composed item takes variables, auth and scripts.
 */
export type Place = { 
/**
 * A saved item whose document is being edited.
 */
item?: string, 
/**
 * Folder or collection holding the unsaved item.
 */
parent?: string, environment?: string, 
/**
 * Draft ID of an unsaved item, so history knows which sends share a tab.
 */
draft?: string, 
/**
 * Trial values for undeclared variables. For this send only; not saved.
 */
trials?: { [key in string]: string }, 
/**
 * Answers for `{{?One-time code}}` variables. Not saved.
 */
answers?: { [key in string]: string }, };

export type PlaceWorkspace = { id: string, path: string, };

/**
 * Where an item used to be, to undo a move or reorder.
 */
export type Placed = { id: string, parent: string | null, 
/**
 * `null` when the file records no order, so the item sits last.
 */
order: number | null, };

/**
 * Places in a workspace that can hold items: collections and folders.
 */
export type Places = { collections: Array<string>, nodes: { [key in string]: TreeNode }, };

export type PlainPart = "header" | "param" | "auth" | "url" | "body" | "formField" | "scriptBefore" | "scriptAfter" | "check" | "example" | "variable" | "message" | "proxy" | "text";

export type PlainSecret = { item: string, 
/**
 * Path to the item.
 */
name: string, 
/**
 * JSON pointer of the field in the item.
 */
pointer: string, part: PlainPart, 
/**
 * Name of the header, parameter, variable, example or saved body; empty when the kind of field
 * says enough.
 */
field: string, 
/**
 * Where the secret starts in the field, so it can be moved with `scan.move`. Absent when it is
 * only recognized by the field name.
 */
from?: number, };

export type PlanEntry = { content: string, 
/**
 * `pending`, `in_progress` or `completed`.
 */
status: string, };

export type Point = { mock: string, 
/**
 * The base address variable requests use.
 */
variable: string, 
/**
 * The current environment, so a new one still has its other variables.
 */
base?: string, };

/**
 * Request ID, status, milliseconds, outcome.
 */
export type PointItem = [string, number | null, number, PointOutcome];

/**
 * How a monitor run ended.
 */
export type PointOutcome = "passed" | "failed" | "error" | "timedOut" | "blocked" | "stopped" | "missed" | "offline" | "slept";

export type Pointed = { environment: string, name: string, };

/**
 * The wanted port is held by another program.
 */
export type PortBusy = { port: number, 
/**
 * `null` when the program is unknown.
 */
holder: string | null, };

export type Presence = "ready" | "missing" | "broken" | "slow";

export type PresetHit = { preset: HeaderPreset, hits: Array<SearchHit>, };

export type Preview = { server: string, 
/**
 * An existing server workspace. Empty creates one.
 */
workspace?: string, };

export type PreviewHeader = { name: string, value: string, secret: boolean, 
/**
 * Added by the app, not typed.
 */
auto: boolean, 
/**
 * Replaces the same-named row the user typed.
 */
replaces: boolean, };

export type PreviewRunRows = { from: RunRows, 
/**
 * The unsaved version of the dataset. Without it the file is read.
 */
doc?: DatasetDoc, environment?: string, };

/**
 * The request that would be sent, before scripts.
 */
export type PreviewView = { method: string, url: string, headers: Array<PreviewHeader>, 
/**
 * Headers the app adds unless the user typed a same-named row.
 */
shadowed: Array<PreviewHeader>, body: BodyPreview, warnings: Array<string>, 
/**
 * Why this request cannot be sent yet.
 */
error: string | null, };

export type ProfileStatus = { 
/**
 * Keys are exchanged from a sign-in session, not written in the file.
 */
needsLogin: boolean, region: string | null, 
/**
 * How long the existing AWS CLI session lasts.
 */
cliUntil: number | null, };

export type ProviderView = { authUrl: string | null, tokenUrl: string | null, deviceUrl: string | null, scopes: Array<string>, wantsClientInBody: boolean, };

/**
 * A proxy for one collection or folder. User name and password should be `{{variable}}`.
 */
export type ProxyChoice = { "mode": "direct" } | { "mode": "custom", url: string, username?: string, password?: string, };

export type ProxyMode = "system" | "custom" | "off";

export type ProxySettings = { mode: ProxyMode, 
/**
 * `http`, `socks4`, `socks4a`, `socks5` or `socks5h`.
 */
kind: string, host: string, port: number, 
/**
 * The password is not here: it is encrypted and set with `settings.setSecret`.
 */
username: string, 
/**
 * Addresses that bypass the proxy.
 */
bypass: Array<string>, 
/**
 * Tunnel with `CONNECT` even for `http://`.
 */
tunnel: boolean, };

export type Pulled = { 
/**
 * New commits.
 */
commits: number, 
/**
 * Items both sides edited that the app merged itself.
 */
merged: number, 
/**
 * Places still waiting for the user.
 */
conflicts: number, };

export type PurgeItems = { ids: Array<string>, };

export type Pushed = { branch: string, remote: string, };

export type PutBack = { places: Array<Placed>, brought?: Brought, };

export type PutCookie = { cookie: CookieDraft, 
/**
 * The cookie being edited. Empty adds a new one.
 */
replaces?: CookieSlot, };

export type QuestionView = { id: string, item: string, kind: string, name: string, 
/**
 * Parts both sides edited differently.
 */
fields: Array<string>, 
/**
 * Who is on the other side of the conflict. Empty when unknown.
 */
by: string, 
/**
 * Who wrote the version in use and the other, as far as this machine knows.
 */
currentBy: Who, otherBy: Who, 
/**
 * When the file in use was last written on this machine, milliseconds.
 */
currentAt: number | null, 
/**
 * When this machine heard of the conflict.
 */
at: number, 
/**
 * The version in the file, as YAML.
 */
current: string, 
/**
 * The version in use with conflicting parts replaced by the other side's.
 */
other: string, 
/**
 * Values are masked unless asked to reveal. Stays right while revealing, so they can be masked
 * again.
 */
hidden: boolean, 
/**
 * Each place the versions differ, in file order.
 */
spots: Array<SpotView>, };

export type ReachId = { secret: string, origin: string, };

export type ReadAudit = { server: string, filter?: AuditFilter, 
/**
 * Only rows older than this one.
 */
before?: number, };

export type ReadBytes = { id: string, from: number, count: number, };

export type ReadData = { 
/**
 * Absolute, or relative to the workspace.
 */
path: string, };

export type ReadDatasetRow = { result: string, index: number, };

export type ReadDatasetRows = { result: string, 
/**
 * Index of the sort column.
 */
sort?: number, descending: boolean, 
/**
 * Only rows containing this text.
 */
filter: string, from: number, count: number, };

export type ReadDatasetShape = { id: string, doc?: DatasetDoc, };

export type ReadDatasetText = { id: string, };

export type ReadDatasetUsage = { id: string, doc?: DatasetDoc, 
/**
 * ID of a source or view; empty means the whole dataset.
 */
part?: string, };

export type ReadEvents = { view: ViewOf, 
/**
 * Only this type.
 */
kind?: string, 
/**
 * Only events containing this text in type, id or data.
 */
filter: string, from: number, count: number, };

export type ReadIncoming = { id: string, };

export type ReadLog = { log: string, filter?: MessageFilter, from: number, count: number, };

export type ReadMessage = { log: string, seq: number, limit?: number, };

/**
 * How to read the file; only what differs from what the app guesses on its own is recorded.
 */
export type ReadOptions = { csv?: CsvOptions, json?: JsonOptions, sheet?: string, 
/**
 * Number of rows at the top of the sheet to skip before the column names.
 */
skip?: number, 
/**
 * Column types that override the guessed ones.
 */
columns?: { [key in string]: ColumnKind }, };

export type ReadPart = { view: ViewOf, index: number, };

export type ReadPoints = { id: string, 
/**
 * Milliseconds, this moment included.
 */
from?: number, 
/**
 * Milliseconds, this moment excluded.
 */
to?: number, 
/**
 * Only runs older than the one with this ID.
 */
before?: number, limit?: number, outcomes?: Array<PointOutcome>, triggers?: Array<RunTrigger>, 
/**
 * Only runs that had this request.
 */
request?: string, };

export type ReadResponse = { id: string, 
/**
 * Indent per level. When set, returns the beautified version if the content can be read.
 */
indent?: string, };

export type ReadRow = { view: ViewOf, index: number, };

export type ReadRows = { run: number, 
/**
 * Starting from this `seq`.
 */
from: number, limit: number, };

export type ReadSettings = { 
/**
 * Current settings, with the entries in the file replaced. Nothing is saved yet.
 */
settings: AppSettings, 
/**
 * Entries in the file this app version does not understand.
 */
skipped: Array<string>, };

export type ReadSources = { 
/**
 * Set by the UI, to cancel while still reading.
 */
id: string, sources: Array<ImportSource>, };

export type ReadTable = { view: ViewOf, 
/**
 * Index of the sort column.
 */
sort?: number, descending: boolean, 
/**
 * Only rows containing this text.
 */
filter: string, from: number, count: number, };

export type ReadTail = { id: string, 
/**
 * First byte to read, from the previous `next`.
 */
from: number, };

export type ReadTemplate = { id: string, language: TemplateLanguage, };

export type ReadTerminals = { 
/**
 * The `next` last received per terminal. Terminals not listed are sent from the start.
 */
seen: { [key in string]: number }, };

export type ReadTrash = { id: string, 
/**
 * An item inside it.
 */
item: string, };

/**
 * A position in the view's text, as in the editor.
 */
export type ReadValue = { view: ViewOf, 
/**
 * From 1.
 */
line: number, 
/**
 * UTF-16 units before it on the line.
 */
column: number, };

export type ReadVaultFile = { path: string, password?: string, };

export type ReadView = { view: ViewOf, };

/**
 * What was moved. The UI keeps it to undo.
 */
export type Receipt = { 
/**
 * Directories of the scratch space and the receiving workspace.
 */
from: string, to: string, items: Array<MovedItems>, monitors: Array<string>, 
/**
 * Dataset data files copied over.
 */
data: Array<DataCopy>, 
/**
 * gRPC definitions and shared mock code copied over.
 */
files: Array<string>, history: Array<number>, runs: Array<number>, drafts: Array<string>, tokens: Array<string>, 
/**
 * Drafts that lost their target collection because it stayed: draft ID and collection ID.
 */
orphaned: Array<[string, string]>, environments: Array<string>, 
/**
 * Secret value owner names before and after the move.
 */
owners: Array<[string, string]>, 
/**
 * Mock IDs before and after the move.
 */
mocks: Array<[string, string]>, 
/**
 * Globals added to the receiving workspace.
 */
globals: Array<string>, 
/**
 * Header presets added to the receiving workspace.
 */
presets: Array<string>, cookies: Array<CookieSlot>, };

export type Reconcile = { id: string, 
/**
 * The file as it was when the user started editing.
 */
base: Doc, mine: Doc, };

export type Reconciled = { 
/**
 * All non-conflicting changes merged. Conflicts keep the user's side.
 */
doc: Doc, 
/**
 * Parts both sides changed differently. Empty means merged with nothing to ask.
 */
conflicts: Array<string>, 
/**
 * The version in the file.
 */
theirs: Doc, revision: string, };

export type RecoveryCode = { 
/**
 * Shown only this once; the app keeps no copy.
 */
code: string, };

export type RecoveryCodes = { codes: Array<string>, };

export type RefusedCookieView = { name: string, reason: string, };

export type Relink = { id: string, 
/**
 * The request that becomes the original.
 */
to: string, };

export type Relocate = { ids: Array<string>, place: Spot, 
/**
 * Copies along variables of the old collection the new place lacks.
 */
bring?: boolean, };

/**
 * A workspace on the server.
 */
export type RemoteSpace = { id: string, 
/**
 * `null` when only some items in it can be seen.
 */
name: string | null, items: number, canEdit: boolean, 
/**
 * May give and take roles on it.
 */
canShare: boolean, 
/**
 * The open workspace is connected to it, so its collections are the ones on screen.
 */
here: boolean, };

export type RemoteView = { name: string, url: string, };

/**
 * An item gone from this machine, waiting for the user's answer.
 */
export type Removal = { id: string, 
/**
 * Tree item type, or `monitor`, `file`.
 */
kind: string, name: string, };

export type RemovalPlan = { path: string, 
/**
 * Root entries the app creates.
 */
entries: Array<string>, 
/**
 * Attached files, only removed when the whole directory is.
 */
companions: Array<string>, 
/**
 * Other root entries. Present means they are kept by default.
 */
others: Array<string>, 
/**
 * Why the whole directory cannot be deleted, only `entries`.
 */
onlyEntries: string | null, 
/**
 * This directory is itself a Git repository, so commit history goes with it.
 */
hasHistory: boolean, 
/**
 * Uncommitted files.
 */
changes: number | null, data: LocalData, 
/**
 * This machine has a trash the app can use.
 */
canTrash: boolean, };

export type RemoveCookies = { slots: Array<CookieSlot>, };

export type RemoveDraft = { id: string, window?: string, };

export type RemoveItems = { ids: Array<string>, };

export type RemovePreset = { id: string, };

export type RemoveTokens = { ids: Array<string>, };

export type RemoveWorkspace = { id: string, 
/**
 * Delete the whole directory, or only what the app created.
 */
whole: boolean, };

export type RemovedItems = { 
/**
 * IDs in the trash, to undo.
 */
trash: Array<string>, 
/**
 * Linked copies elsewhere that became standalone requests.
 */
detached: number, };

export type RemovedPreset = { preset: HeaderPreset, at: number, };

export type RenameDatasetSource = { doc: DatasetDoc, source: string, name: string, };

export type RenameItem = { id: string, name: string, };

export type RenameScenario = { mock: string, from: string, to: string, };

export type RenameVariable = { 
/**
 * Where the variable is declared: environment, collection or `globals`.
 */
scope: string, name: string, 
/**
 * The new name. Without it only finds uses.
 */
to?: string, 
/**
 * Other places with a same-named variable the user chose to rename too.
 */
others: Array<string>, drafts: Array<EditedDoc>, };

export type Renamed = { items: Array<RenamedItem>, 
/**
 * Places changed, not counting declarations.
 */
total: number, 
/**
 * Send back with `variables.undoRename` to undo.
 */
undo: string, };

/**
 * A renamed item, for the UI to update the open tab.
 */
export type RenamedItem = { id: string, 
/**
 * The edited version after renaming. `null` when the item has nothing unsaved.
 */
draft: Doc | null, 
/**
 * The version written to the file. `null` when the item has no file.
 */
saved: SavedCopy | null, };

export type RenamedVariable = { scope: string, from: string, to: string, };

export type ReplaceParams = { scope: SearchScope, with: string, 
/**
 * Mark of the results the user saw.
 */
stamp: string, 
/**
 * Places the user unchecked.
 */
skip: Array<SkippedItem>, };

export type ReplacePlan = { hits: number, 
/**
 * Items written straight to files.
 */
saved: number, 
/**
 * Items with unsaved changes, changed only in the edited version.
 */
unsaved: number, warnings: Array<ReplaceWarning>, 
/**
 * Variables renamed where declared. Places using them do not change along.
 */
renamed: Array<RenamedVariable>, };

/**
 * What would break after replacing.
 */
export type ReplaceProblem = "brokenJson" | "emptyName" | "emptyAddress" | "emptyVariable" | "sameVariable";

/**
 * Content before replacing, with the written version to know whether someone edited since.
 */
export type ReplaceUndo = { id: string, doc: Doc, revision: string, };

export type ReplaceWarning = { id: string, name: string, problem: ReplaceProblem, };

export type Replaced = { hits: number, 
/**
 * The edited version after replacing, for the UI to update the open tab.
 */
drafts: Array<ReplacedItem>, undo: Array<ReplaceUndo>, };

export type ReplacedItem = { id: string, doc: Doc, };

/**
 * The part of a repository address the user may change before cloning.
 */
export type RepoAddress = { branch: string, folder: string, };

export type RepoBranches = { 
/**
 * The branch cloned when none is chosen.
 */
default: string | null, branches: Array<string>, };

/**
 * An HTTP request as the user wrote it, with `{{variable}}` still in place.
 */
export type RequestDoc = { name: string, 
/**
 * When set, the content here has already been assembled from the original.
 */
link?: LinkDoc | null, 
/**
 * Markdown.
 */
description: string, tags: Array<string>, method: string, 
/**
 * Without the part after `?`: that lives in `params`.
 */
url: string, params: Array<Field>, 
/**
 * Values for the `:name` segments in the URL.
 */
pathParams: Array<Field>, headers: Array<Field>, 
/**
 * `null` takes that of the folder or collection holding the request.
 */
auth: AuthDoc | null, body: BodyDoc, 
/**
 * Other named bodies, to switch between when trying several cases.
 */
savedBodies: Array<SavedBody>, scripts: Scripts, checks: Array<CheckDoc>, settings: SendSettings, examples: Array<ExampleDoc>, };

/**
 * Response below the request, to the right, or by the remaining width.
 */
export type RequestLayout = "rows" | "columns" | "auto";

export type RequestMetrics = { id: string, 
/**
 * Empty when the request is no longer in the workspace.
 */
name: string, runs: number, failed: number, median: number | null, p95: number | null, };

export type RequestPage = { url: string, 
/**
 * `false` when only the repository page is known and the user must open the merge request
 * there.
 */
isForm: boolean, };

export type ResetPassword = { server: string, address: string, pin: string | null, 
/**
 * The link from the mail, pasted.
 */
link: string, password: string, };

export type ResizeTerminal = { id: string, cols: number, rows: number, };

export type Resolve = { turn: number, step: number, 
/**
 * Take the value from before the agent, over what the user wrote since.
 */
goBack: boolean, };

export type ResolveConflict = { key: string, 
/**
 * The side chosen for each clashing field.
 */
choices: { [key in string]: ConflictSide }, 
/**
 * Takes a whole side, even when that side deleted.
 */
side?: ConflictSide, };

export type ResponseId = { 
/**
 * `SendReport.id`.
 */
id: string, };

export type ResponseSettings = { 
/**
 * Try reading bodies as JSON first, whatever the server declares.
 */
jsonFirst: boolean, 
/**
 * Links opened from a response carry the request's headers, only to the same host.
 */
keepLinkHeaders: boolean, };

export type ResponseText = { 
/**
 * `null` when the content is not text.
 */
text: string | null, kind: ContentKind, 
/**
 * `text` is the beautified version.
 */
pretty: boolean, };

export type ResponseView = { status: number, reason: string, version: string, headers: Array<Pair>, trailers: Array<Pair>, 
/**
 * Content type, lowercased without parameters.
 */
mime: string, language: ContentKind, 
/**
 * Body bytes after decompression.
 */
size: number, 
/**
 * Bytes that crossed the network.
 */
headerBytes: number, bodyBytes: number, 
/**
 * Why decompression failed. The body is then raw bytes.
 */
decodeError: string | null, 
/**
 * Set when the body is incomplete.
 */
cut: CutView | null, };

export type RestoreBranch = { name: string, head: string, upstream: string | null, 
/**
 * When set, the remote branch was deleted too and has to be pushed back at this commit.
 */
remoteHead: string | null, job: string, };

export type RestoreCookies = { 
/**
 * Removes these first, used to undo an add.
 */
remove: Array<CookieSlot>, cookies: Array<CookieView>, };

export type RestoreFile = { 
/**
 * Path from the workspace root.
 */
path: string, };

export type RestoreItem = { id: string, 
/**
 * Empty means the old place.
 */
place?: Spot, 
/**
 * Create a collection of this name at the destination and put it in, instead of `place`.
 */
newCollection?: string, 
/**
 * Directory of the receiving workspace. Empty means the old one.
 */
workspace?: string, };

export type RestoreParams = { items: Array<ReplaceUndo>, 
/**
 * Still restores the rest when some items were edited since.
 */
skipChanged: boolean, };

export type RestoreVersion = { item: string, reference: string, 
/**
 * Restore only these parts, such as `body`. Empty means the whole item.
 */
parts?: Array<string>, };

export type Restored = { id: string, 
/**
 * ID of the direct parent.
 */
parent: string | null, 
/**
 * ID of the workspace holding it.
 */
workspace: string, 
/**
 * Names of secret variables whose values do not go to another workspace.
 */
left: Array<string>, };

export type RestoredCollection = { changed: number, };

export type RetestParams = { 
/**
 * The request being composed, with the edited scripts.
 */
request: Compose, 
/**
 * The result of the send whose response is tested.
 */
report: SendReport, };

export type Reverted = { 
/**
 * Items restored.
 */
restored: number, 
/**
 * IDs of items edited or deleted after replacing, left alone.
 */
changed: Array<string>, };

export type RevokeCookies = { owner: string, host: string, };

export type RevokeGrant = { workspace: string, owner: string, };

export type RevokeKeys = { server: string, ids: Array<string>, all: boolean, 
/**
 * The word the person typed. Revoking all needs `revoke`.
 */
confirm: string, };

export type Revoked = { revoked: number, };

export type RotateKey = { server: string, key: string, 
/**
 * How long the old token keeps working.
 */
graceHours: number, };

export type RowOutcome = "passed" | "failed" | "error" | "skipped";

export type Rows = { rows: Array<CheckDoc>, 
/**
 * The request's examples, for the "matches a saved example" row.
 */
examples: Array<ExampleDoc>, };

/**
 * What later iterations use when there are more iterations than rows.
 */
export type RunBeyond = "last" | "loop" | "stop";

/**
 * Which response bodies are kept for viewing.
 */
export type RunBodies = "all" | "failed" | "none";

export type RunCertificate = { host: string, subject: string, 
/**
 * Unix milliseconds.
 */
validTo: number, expired: boolean, };

export type RunCommand = { 
/**
 * The command must run from this directory.
 */
folder: string, command: string, gaps: Array<RunCommandGap>, };

/**
 * What this command does differently from running in the app.
 */
export type RunCommandGap = { "kind": "secrets", variables: Array<string>, } | { "kind": "localValues", variables: Array<string>, } | { "kind": "questions", names: Array<string>, variables: Array<string>, } | { "kind": "presets", names: Array<string>, } | { "kind": "vault", names: Array<string>, 
/**
 * Scripts also read items whose names are only known at run time.
 */
unlisted: boolean, } | { "kind": "vaultScripts" } | { "kind": "aws", profiles: Array<string>, } | { "kind": "logins", requests: Array<string>, } | { "kind": "together" } | { "kind": "split" } | { "kind": "cookies" } | { "kind": "proxy" } | { "kind": "certificates" } | { "kind": "dataOutside" };

export type RunComparison = { 
/**
 * The run compared against.
 */
other: RunEntry, 
/**
 * Passed before, fails now. The `seq` in this run.
 */
broken: Array<number>, 
/**
 * Failed before, passes now. The `seq` in this run.
 */
fixed: Array<number>, 
/**
 * Largest slowdown first.
 */
slower: Array<SlowerItem>, };

/**
 * How to run a collection, a folder or a few requests.
 */
export type RunConfig = { name: string, 
/**
 * IDs of the folders and requests to run. Empty means the whole collection.
 */
items: Array<string>, 
/**
 * IDs of the requests that were unchecked.
 */
skip: Array<string>, 
/**
 * Request IDs in run order. Empty follows the order in the tree.
 */
order: Array<string>, 
/**
 * Only run requests carrying one of these tags, or inside a folder that does.
 */
tags: Array<string>, 
/**
 * Skip requests carrying one of these tags.
 */
skipTags: Array<string>, 
/**
 * `null` follows the active environment; an empty string uses none.
 */
environment: string | null, 
/**
 * `null` follows the number of rows in the data file.
 */
iterations: number | null, 
/**
 * A CSV or JSON file. Inside the workspace it is a path relative to the workspace folder.
 */
data: string, 
/**
 * Instead of `data`: one row of the view per iteration.
 */
rows: RunRows | null, beyond: RunBeyond, 
/**
 * Pause between two requests.
 */
delayMs: number, stop: RunStop, 
/**
 * How many times a failed request is resent.
 */
retryTimes: number, retryWaitMs: number, 
/**
 * Status 400 and above also counts as failed and is resent.
 */
retryOnErrorStatus: boolean, 
/**
 * Limit for the whole run, 0 is no limit.
 */
timeoutMs: number, 
/**
 * Number of iterations running at the same time.
 */
threads: number, 
/**
 * IDs of folders and requests that do not depend on each other, so they can run at the same
 * time within an iteration.
 */
together: Array<string>, 
/**
 * Like `together`, chosen by tag.
 */
togetherTags: Array<string>, cookies: RunCookies, 
/**
 * Iterations running at the same time share one cookie jar.
 */
threadsShareCookies: boolean, 
/**
 * Keep what scripts changed in variables after the run.
 */
keepVariables: boolean, bodies: RunBodies, 
/**
 * Which base URLs a mock answers instead during the run.
 */
mocks: Array<RunMock>, };

export type RunCookies = "shared" | "own";

export type RunCounts = { 
/**
 * Requests planned across all iterations. Scripts changing the path may make the done count
 * differ.
 */
planned: number, done: number, passed: number, failed: number, 
/**
 * No response received.
 */
errors: number, skipped: number, 
/**
 * Requests with engine notes.
 */
warned: number, tests: number, testsFailed: number, };

export type RunData = { 
/**
 * The path to remember: relative to the workspace when the file is inside it.
 */
path: string, columns: Array<string>, 
/**
 * First rows, one value per column of `columns`. `null` means this row lacks the cell.
 */
rows: Array<Array<JsonValue | null>>, total: number, 
/**
 * The first CSV row whose cell count differs, and how many such rows.
 */
uneven: UnevenLines | null, };

export type RunDatasetQuery = { id: string, doc?: DatasetDoc, what: DatasetWhat, params: Array<unknown>, environment?: string, job: string, };

export type RunDatum = { name: string, value: string, };

/**
 * One run in the list.
 */
export type RunEntry = { id: number, at: number, name: string, 
/**
 * IDs of the collections, folders and requests chosen.
 */
targets: Array<string>, environment: string | null, environmentName: string, source: RunSource, state: RunState, 
/**
 * Milliseconds.
 */
elapsed: number, counts: RunCounts, 
/**
 * ID of the monitor that ran it, `null` when the user did.
 */
monitor: string | null, 
/**
 * Why the monitor ran.
 */
trigger: RunTrigger | null, };

export type RunFormat = "json" | "junit" | "html" | "csv" | "har";

export type RunId = { run: number, };

export type RunIds = { runs: Array<number>, };

export type RunItemId = { run: number, seq: number, };

/**
 * One request in the run's list.
 */
export type RunItemInfo = { 
/**
 * `null` when the imported file does not say.
 */
id: string | null, name: string, method: string, 
/**
 * Collection name, then folders from the outside in.
 */
path: Array<string>, };

export type RunItemView = { report: SendReport, lines: Array<RunLine>, 
/**
 * `false` when the response had a body that was not kept, by configuration or size.
 */
bodySaved: boolean, 
/**
 * The iteration's data row, masked. Empty when the run had no data.
 */
data: Array<RunDatum>, };

/**
 * A console line of a request in the run.
 */
export type RunLine = { "type": "log", level: Level, values: Array<JsonValue>, } | { "type": "warning", text: string, } | { "type": "sent", source: TrafficSource, method: string, url: string, status: number | null, elapsed: number, error: string | null, } | { "type": "retried", attempt: number, problem: string, } | { "type": "more", count: number, };

/**
 * A base URL redirected to a mock.
 */
export type RunMock = { 
/**
 * The base URL as written in requests, for example `{{baseUrl}}`.
 */
url: string, 
/**
 * ID of the mock.
 */
mock: string, 
/**
 * Empty means the mock's default scenario.
 */
scenario: string, };

export type RunParams = { 
/**
 * To stop with `scan.stop` and recognise progress messages.
 */
job: string, 
/**
 * Directories of workspaces to scan. Missing means all on this machine.
 */
roots?: Array<string>, };

/**
 * One place to run: which request, in which iteration.
 */
export type RunPick = { item: string, iteration: number, };

export type RunProblem = { text: string, count: number, 
/**
 * `seq` of the first row with this error.
 */
first: number, };

/**
 * A request finished in one iteration, enough to draw a row.
 */
export type RunRow = { 
/**
 * Completion order, from 0 without gaps.
 */
seq: number, 
/**
 * From 0.
 */
iteration: number, 
/**
 * Position in the run's request list.
 */
item: number, outcome: RowOutcome, status: number | null, 
/**
 * Milliseconds waiting for the server, scripts excluded.
 */
elapsed: number, size: number, 
/**
 * Passed tests. Skipped tests count neither here nor in `tests`.
 */
passed: number, tests: number, 
/**
 * Above 1 when it had to be retried.
 */
attempt: number, warnings: number, 
/**
 * The first failure reason.
 */
problem: string | null, };

/**
 * Data rows taken from a view of a dataset in the workspace.
 */
export type RunRows = { 
/**
 * ID of the dataset.
 */
dataset: string, 
/**
 * ID or name of the view; for a source it is every row of the source.
 */
view: string, 
/**
 * Values for the `?` in the view, variables allowed.
 */
params: Array<string>, };

export type RunRowsPreview = { columns: Array<string>, rows: Array<Array<string>>, total: number, };

export type RunSettings = { 
/**
 * Collection runs kept.
 */
keep: number, };

/**
 * How a run was run, enough to repeat it exactly.
 */
export type RunSetup = { config: RunConfig, 
/**
 * Run only these. Empty runs everything.
 */
only: Array<RunPick>, iterations: number, };

export type RunSize = { 
/**
 * Expected number of sends.
 */
requests: number, iterations: number, };

/**
 * Where this run came from.
 */
export type RunSource = "app" | "cli" | "newman" | "postman";

export type RunState = "running" | "completed" | "stopped" | "stoppedOnFailure" | "timedOut" | "interrupted";

/**
 * When to stop running further.
 */
export type RunStop = "never" | "onFailure" | "onError";

export type RunSummary = { 
/**
 * `null` when no request got a response.
 */
times: RunTimes | null, buckets: Array<TimeBucket>, 
/**
 * `seq` of the slowest rows, slowest first.
 */
slowest: Array<number>, 
/**
 * Identical errors grouped, most frequent first.
 */
problems: Array<RunProblem>, 
/**
 * Server certificates expired or expiring soon.
 */
certificates: Array<RunCertificate>, 
/**
 * Total body bytes received.
 */
received: number, 
/**
 * Bodies not kept for being too large or too many already kept.
 */
bodiesDropped: number, 
/**
 * Why part of the results could not be written to disk.
 */
writeError: string | null, 
/**
 * Why the run stopped midway.
 */
stoppedBy: string | null, };

/**
 * Milliseconds.
 */
export type RunTimes = { min: number, average: number, median: number, p90: number, p95: number, p99: number, max: number, };

/**
 * Why a monitor ran.
 */
export type RunTrigger = "schedule" | "manual" | "cli";

export type SameName = { scope: string, name: string, kind: Kind, };

export type SampleField = { name: string, value: string, };

export type SampleMatch = { 
/**
 * Position in UTF-16 units.
 */
from: number, to: number, };

export type SampleOf = { request: string, environment?: string, };

export type SampleParams = { 
/**
 * The previous port. Reused when free, so saved requests still connect.
 */
port?: number, };

export type SampleServer = { 
/**
 * For example `http://127.0.0.1:52011`. `/hello` answers in English.
 */
url: string, };

export type SampleTable = { 
/**
 * `SendReport.id`.
 */
id: string, 
/**
 * The two column headers when the body is not a list.
 */
name: string, value: string, };

/**
 * Secret-looking values are masked, since choosing needs only names.
 */
export type SampleView = { 
/**
 * `null` when there was no response, see `error`.
 */
status: number | null, error: string | null, 
/**
 * `null` when the body is not JSON or too large.
 */
body: JsonValue | null, headers: Array<SampleField>, cookies: Array<SampleField>, };

export type SaveConsole = { path: string, 
/**
 * Shown lines, as text.
 */
text: string, };

export type SaveDatasetText = { id: string, text: string, revision: string, };

export type SaveDraft = { id: string, draft: JsonValue, window?: string, };

export type SaveEmbedded = { path: string, 
/**
 * Base64. Non-base64 is written as is, since sending does the same.
 */
content: string, };

export type SaveFile = { path: string, text: string, revision: string, };

export type SaveItem = { id: string, doc: Doc, 
/**
 * The version being edited. Empty overwrites even if the file changed.
 */
revision?: string, };

export type SaveLog = { log: string, 
/**
 * Empty means every message matching `filter`.
 */
seq?: number, filter?: MessageFilter, path: string, };

export type SaveMonitor = { 
/**
 * Empty creates.
 */
id?: string, doc: MonitorDoc, revision?: string, 
/**
 * Enable on this machine. A new monitor is enabled unless said otherwise.
 */
enable?: boolean, 
/**
 * `true` runs only the current requests, `false` always follows the collection. Unsaid fixes
 * the list only when the user ordered it.
 */
pin?: boolean, };

export type SavePattern = { pattern: CustomPattern, };

export type SavePreset = { 
/**
 * An empty ID is a new preset.
 */
preset: HeaderPreset, 
/**
 * Position of a new preset, to put a just deleted one back where it was.
 */
at?: number, };

export type SaveRecoveryCode = { path: string, 
/**
 * The whole file content, so its note is in the current language.
 */
text: string, };

/**
 * Without `view` and `text` writes the body byte for byte.
 */
export type SaveResponse = { id: string, path: string, 
/**
 * Writes this view's text as UTF-8.
 */
view?: ViewOf, 
/**
 * Writes this text instead of the body.
 */
text?: string, 
/**
 * What precedes the body: status line and headers.
 */
head?: string, };

export type SaveTemplate = { 
/**
 * The collection becoming the template.
 */
item: string, name: string, about: string, };

export type SaveVisualizer = { name: string, path: string, };

export type Saved = { revision: string, };

export type SavedBody = { name: string, body: BodyDoc, };

export type SavedCopy = { doc: Doc, revision: string, };

export type SavedFile = { revision: string, };

export type SavedMessage = { id: string, name: string, type: PayloadKind, text: string, };

export type SavedTemplate = { id: string, 
/**
 * Names of places blanked because they looked secret.
 */
blanked: Array<string>, };

/**
 * A changed item, for the UI to update the open tab.
 */
export type ScanChange = { id: string, draft: Doc | null, saved: ScanSavedDoc | null, };

export type ScanCheck = { findings: Array<ScanFinding>, 
/**
 * Why the workspace's ignore list cannot be read.
 */
problem: string | null, };

export type ScanCommit = { mode: ScanMode, findings: Array<ScanFinding>, 
/**
 * Names of items with flagged places. Item comments have no name, only a path.
 */
names: { [key in string]: string }, };

export type ScanCommitParams = { 
/**
 * Entries about to be committed, as for `git.commit`.
 */
keys: Array<string>, };

/**
 * How sure it is that this is a secret, the surest last.
 */
export type ScanConfidence = "low" | "medium" | "high" | "certain";

export type ScanExample = { name: string, pointer: string, field: string, };

/**
 * A suspected secret, without its value.
 */
export type ScanFinding = { 
/**
 * Item ID, or the path of a file examined as text.
 */
item: string, 
/**
 * Empty when the file is examined as text, and then the app cannot fix it.
 */
pointer: string, 
/**
 * Position in the field, in UTF-16 units.
 */
from: number, to: number, 
/**
 * Type code, such as `github-pat` or `field`.
 */
rule: string, 
/**
 * Provider or custom pattern name, empty for generic types.
 */
label: string, confidence: ScanConfidence, masked: string, 
/**
 * Header, param or variable name of the field.
 */
field: string, };

export type ScanHistory = { 
/**
 * Workspaces in Git examined.
 */
workspaces: number, 
/**
 * Distinct values seen in history.
 */
found: number, 
/**
 * Workspaces that could not be examined, with why.
 */
failed: Array<string>, stopped: boolean, };

/**
 * One item to examine.
 */
export type ScanItem = { id: string, 
/**
 * The version being edited, used instead of the file's.
 */
doc?: Doc, 
/**
 * Where it will be saved, when the item has no file yet.
 */
parent?: string, };

export type ScanLeft = { item: string, name: string, pointer: string, };

export type ScanMode = "auto" | "warn" | "block" | "off";

export type ScanMoved = { moved: Array<MovedSecret>, items: Array<ScanChange>, 
/**
 * Places still holding the value, for the user to fix by hand.
 */
left: Array<ScanLeft>, 
/**
 * Restore with `scan.undo`.
 */
undo: string, };

export type ScanPlace = { workspace: string, 
/**
 * The workspace directory, to open or work with it.
 */
root: string, workspaceName: string, item: string, name: string, pointer: string, from: number, to: number, field: string, ignored: boolean, };

export type ScanReport = { values: Array<ScanValue>, workspaces: Array<ScanWorkspace>, };

export type ScanSavedDoc = { doc: Doc, revision: string, };

export type ScanSettings = { mode: ScanMode, inGit: boolean, 
/**
 * Whether to check on every save.
 */
active: boolean, };

/**
 * Points at one finding without repeating the value.
 */
export type ScanSpotRef = { item: string, pointer: string, from: number, };

/**
 * What the user did about a value.
 */
export type ScanStatus = "new" | "stored" | "revoked" | "ignored" | "accepted";

export type ScanSummary = { 
/**
 * Workspaces scanned.
 */
workspaces: number, 
/**
 * Items scanned.
 */
items: number, 
/**
 * Suspect places, ignored ones excluded.
 */
places: number, 
/**
 * Workspaces that could not be fully scanned, with why.
 */
failed: Array<string>, stopped: boolean, };

export type ScanUndone = { items: Array<ScanChange>, 
/**
 * IDs of items edited since and left alone.
 */
changed: Array<string>, };

export type ScanValue = { key: string, status: ScanStatus, reason: string, rule: string, label: string, confidence: ScanConfidence, masked: string, 
/**
 * Once committed, so the key must still be revoked.
 */
committed: boolean, 
/**
 * The provider's key management page.
 */
manage: string | null, firstSeen: number, lastSeen: number, places: number, 
/**
 * IDs of workspaces holding this value.
 */
workspaces: Array<string>, 
/**
 * One of those places. Fully masked values are only told apart by place.
 */
example: ScanExample | null, };

export type ScanWorkspace = { id: string, root: string, name: string, 
/**
 * Scratch space: the UI names it by language.
 */
scratch: boolean, 
/**
 * Last scan of the whole workspace.
 */
at: number | null, items: number, places: number, };

/**
 * When to run.
 */
export type Schedule = { 
/**
 * Five cron-style fields. Empty runs only when called.
 */
cron: string, 
/**
 * Time zone name like `Asia/Ho_Chi_Minh`. Empty means the machine's time zone.
 */
timezone: string, missed: Missed, };

export type ScopeId = { scope: string, };

/**
 * What would go along when creating a workspace from the scratch space.
 */
export type ScratchContents = { 
/**
 * `null` when there is no scratch space.
 */
path: string | null, collections: number, mocks: number, 
/**
 * Including unsaved requests with something in them.
 */
requests: number, environments: number, datasets: number, headerPresets: number, sends: number, 
/**
 * Unsaved requests and unfinished text.
 */
drafts: number, 
/**
 * Something the user made, worth keeping.
 */
something: boolean, };

export type ScriptId = { hash: string, 
/**
 * `false` seals an approved script again.
 */
approved: boolean, };

export type ScriptPhase = "beforeRequest" | "afterResponse";

export type ScriptProblem = { phase: ScriptPhase, owner: string, ownerId: string | null, line: number | null, name: string, message: string, stack: string | null, };

export type Scripts = { beforeRequest: string, afterResponse: string, };

/**
 * An item's edited version, used instead of the file's.
 */
export type SearchDraft = { id: string, doc: Doc, 
/**
 * Where it will be saved, when it has no file yet.
 */
parent?: string, };

/**
 * An empty list filters nothing.
 */
export type SearchFilter = { places: Array<SearchPlace>, methods: Array<string>, tags: Array<string>, 
/**
 * Search only this collection or folder.
 */
within?: string, };

export type SearchHit = { place: SearchPlace, 
/**
 * JSON pointer of the field in the document, such as `/headers/0/value`.
 */
pointer: string, 
/**
 * Names of what contains the field, such as the saved example then the header.
 */
names: Array<string>, 
/**
 * Line in the field, from 1. `null` when the field has one line.
 */
line: number | null, 
/**
 * Position in the field, in UTF-16 units like JavaScript strings.
 */
from: number, to: number, before: string, text: string, after: string, 
/**
 * The text here after replacing.
 */
next: string | null, 
/**
 * In a secret field: only says it matched; text parts and positions are empty.
 */
secret: boolean, };

export type SearchItem = { id: string, kind: Kind, name: string, 
/**
 * Names of the containing levels, collection first.
 */
path: Array<string>, method: string | null, 
/**
 * There are unsaved changes, so replacing does not write the file.
 */
unsaved: boolean, hits: Array<SearchHit>, 
/**
 * Matches, including those not in `hits`.
 */
total: number, };

export type SearchParams = { 
/**
 * To cancel with `search.cancel` when the user keeps typing.
 */
search: string, scope: SearchScope, 
/**
 * When set, each match comes with the text after replacing.
 */
with?: string, };

/**
 * Kind of place, which is also what the user filters by.
 */
export type SearchPlace = "name" | "address" | "params" | "headers" | "body" | "scripts" | "docs" | "tags" | "examples" | "auth" | "variables" | "checks";

export type SearchQuery = { text: string, 
/**
 * Match case.
 */
case: boolean, 
/**
 * Match accents.
 */
marks: boolean, word: boolean, regex: boolean, };

export type SearchResult = { items: Array<SearchItem>, total: number, totalItems: number, 
/**
 * Replaceable matches. Secret fields only report a match and are not replaced.
 */
replaceable: number, 
/**
 * IDs of items with text the regular expression took too long on, so skipped.
 */
skipped: Array<string>, 
/**
 * IDs of items with broken files that could not be searched.
 */
unread: Array<string>, 
/**
 * Not included in the numbers above.
 */
presets: Array<PresetHit>, 
/**
 * Send back when replacing, to be sure it replaces exactly what the user saw.
 */
stamp: string, };

export type SearchScope = { query: SearchQuery, filter: SearchFilter, drafts: Array<SearchDraft>, };

/**
 * Secret variables of one collection, one environment or the globals.
 */
export type SecretsOf = { item: string, name: string, variables: Array<string>, };

export type SeenItem = { id: string, };

export type Selection = { 
/**
 * IDs of collections, folders, requests and environments (`globals` is the global variables).
 * Empty means the whole workspace.
 */
items?: Array<string>, format: string, options?: Record<string, JsonValue>, 
/**
 * Also writes secret variable values.
 */
secrets?: boolean, 
/**
 * Writes this machine's local values instead of the shared ones.
 */
localValues?: boolean, };

export type SendParams = { 
/**
 * A name the UI gives, to cancel this send.
 */
send: string, request: Compose, };

export type SendReport = { 
/**
 * Name of the response in memory, to read the body.
 */
id: string, 
/**
 * History entry of this send. `null` when history is off.
 */
history: number | null, at: number, state: SendState, error: Failure | null, response: ResponseView | null, 
/**
 * The part specific to a gRPC call.
 */
grpc: GrpcResult | null, 
/**
 * Every exchange, redirects and sign-in probes included.
 */
hops: Array<HopView>, tests: Array<TestView>, scriptErrors: Array<ScriptProblem>, warnings: Array<string>, 
/**
 * Variables in the request declared nowhere.
 */
missingVariables: Array<string>, visualizer: VisualizerView | null, 
/**
 * Times vault values were held back, script requests included.
 */
barred: Array<BarredView>, 
/**
 * A script could not read a vault item because the vault was locked. The request may still
 * have been sent.
 */
lockedScript: boolean, 
/**
 * A stale external store value the server rejected, dropped to fetch again next time.
 */
stale: Array<StaleSecret>, 
/**
 * Milliseconds from send to fully received, scripts excluded.
 */
elapsed: number, };

/**
 * How to send. An entry that is `null` takes the parent's, then the app's general settings.
 */
export type SendSettings = { httpVersion: HttpChoice | null, verifyTls: boolean | null, followRedirects: boolean | null, maxRedirects: number | null, 
/**
 * Keep the original method instead of switching to GET on a redirect.
 */
keepMethod: boolean | null, 
/**
 * Still send `Authorization` when redirected to another host.
 */
keepAuthorization: boolean | null, sendReferer: boolean | null, urlRules: UrlRules | null, encodeUrl: boolean | null, useCookies: boolean | null, 
/**
 * Send the body even with GET, HEAD and methods that usually have none.
 */
alwaysSendBody: boolean | null, 
/**
 * Accept responses that break the HTTP standard.
 */
lenientParsing: boolean | null, serverCipherOrder: boolean | null, timeoutMs: number | null, 
/**
 * `None` follows the level above, then the app's proxy.
 */
proxy?: ProxyChoice, 
/**
 * `TLSv1`, `TLSv1_1`, `TLSv1_2`, `TLSv1_3`.
 */
disabledTls: Array<string>, ciphers: Array<string>, 
/**
 * Lowercase names of headers the app must not add on its own.
 */
hiddenHeaders: Array<string>, };

export type SendSocket = { session: string, message: SocketMessage, place: Place, };

export type SendState = "answered" | "failed" | "notSent" | "skipped" | "cancelled";

export type SentAlong = { requests: Array<Companion>, 
/**
 * A script also picks requests while it runs, which `requests` cannot list.
 */
chosenLater: boolean, };

export type SentMessage = { 
/**
 * The message's row in the list. Empty when the message was held back.
 */
seq: number | null, 
/**
 * Variables that could not be replaced, sent as `{{name}}`.
 */
missing: Array<string>, 
/**
 * A vault item may not go to this host, so the message was not sent.
 */
barred: BarredView | null, };

/**
 * The request of one send, enough to resend or save into a collection.
 */
export type SentRequest = { entry: HistoryEntry, 
/**
 * As when sent, with `{{variables}}`.
 */
doc: RequestDoc, 
/**
 * The folder or collection holding the request when sent.
 */
parent: string | null, 
/**
 * `false` when the encrypted part could not be opened, so passwords typed in `doc` are only
 * `****`.
 */
exact: boolean, };

export type ServerAccount = { login: string, name: string, 
/**
 * `owner`, `teamManager`, `admin`, `developer` or empty.
 */
role: string, 
/**
 * Looks after people, keys and the audit log. The server refuses the rest anyway.
 */
manages: boolean, twoFactor: boolean, 
/**
 * Recovery codes not used yet.
 */
recoveryLeft: number, 
/**
 * Where a link goes when the password is forgotten.
 */
email: string | null, 
/**
 * The server has a mail server to send it through.
 */
sendsMail: boolean, 
/**
 * The server's disk is running out of room.
 */
lowDisk: boolean, };

export type ServerId = { server: string, };

export type ServerMember = { server: string, member: string, };

export type ServerProblem = { at: number, message: string, 
/**
 * The ID the caller was told, when a call caused it.
 */
request: string | null, };

export type ServerRef = { id: string, name: string, address: string, };

export type ServerSettings = { 
/**
 * How long earlier versions and deleted items are kept.
 */
history: Days, audit: Days, 
/**
 * A "stay signed in" session ends after this long without use.
 */
sessionIdle: Days, 
/**
 * And never lives longer than this.
 */
sessionMax: Days, 
/**
 * With `dryRun`: what the next cleanup would remove with this history.
 */
wouldForget: WouldForget | null, };

export type ServerStatus = { version: string, 
/**
 * Milliseconds since it started. `null` when no server is running.
 */
runningFor: number | null, address: string, 
/**
 * Bytes of memory the server holds. `null` where the system does not say.
 */
memory: number | null, diskFree: number | null, diskTotal: number | null, 
/**
 * Bytes of the databases and attached files.
 */
dataBytes: number, 
/**
 * People with an account that can sign in.
 */
people: number, workspaces: number, backups: BackupState, 
/**
 * The latest errors, newest first.
 */
errors: Array<ServerProblem>, checks: Array<HealthCheck>, };

export type ServerView = { id: string, name: string, address: string, 
/**
 * The pinned certificate fingerprint as hex, to sign in again without an invite link.
 */
pin: string | null, 
/**
 * `null` when signed out.
 */
account: Account | null, 
/**
 * Names of workspaces on this machine connected to the server.
 */
workspaces: Array<string>, };

export type ServerWorkspace = { server: string, workspace: string, };

/**
 * An account for a pipeline: it has no password, only API keys, and belongs to the team rather
 * than to whoever made it.
 */
export type ServiceAccount = { id: string, name: string, 
/**
 * `developer` on the team, or `viewer`, `editor` or `admin` on one workspace.
 */
role: string, workspace: string | null, workspaceName: string | null, 
/**
 * The one collection of that workspace the role is kept to.
 */
root: string | null, rootName: string | null, active: boolean, createdAt: number, 
/**
 * Keys that still work.
 */
keys: number, usedAt: number | null, };

export type SessionInfo = { id: string, client: ClientKind, name: string, createdAt: number, usedAt: number | null, usedIp: string | null, expiresAt: number | null, current: boolean, };

export type SetAccess = { workspace: string, name: string, access: string, };

export type SetEmail = { server: string, 
/**
 * Empty to remove it.
 */
email: string, };

export type SetKeyPolicy = { server: string, maxDays: number | null, };

export type SetLook = { 
/**
 * `null` unsets the colour there.
 */
look: Look | null, 
/**
 * Writes to `apivo.yaml` for everyone. This machine's own colour is dropped so the shared one
 * shows at once.
 */
shared: boolean, };

export type SetMockState = { mock: string, session: string, key: string, 
/**
 * Empty deletes this key.
 */
value?: unknown, };

export type SetMode = { mode: SyncMode, };

export type SetPassword = { password: string, 
/**
 * The current password or recovery code, when the vault has a password.
 */
current?: string, };

export type SetPerson = { server: string, workspace: string, member: string, 
/**
 * Empty takes the role away.
 */
role: string, };

export type SetScanMode = { mode: ScanMode, };

export type SetSecret = { name: string, 
/**
 * `null` deletes.
 */
value: string | null, };

export type SetSettings = { settings: AppSettings, };

export type SetState = { key: string, 
/**
 * Omitting it deletes.
 */
value?: JsonValue, 
/**
 * App-wide state instead of the open workspace's.
 */
app?: boolean, };

export type SetValue = { scope: string, name: string, value: JsonValue, secret: boolean, };

export type SetValues = { scope: string, values: Array<OwnValue>, };

export type SetVaultValue = { id: string, value: string, };

/**
 * A choice the agent offers, such as the model.
 */
export type Setting = { id: string, name: string, category: string | null, current: string, choices: Array<SettingChoice>, };

export type SettingChoice = { value: string, name: string, };

export type SettingFrom = "default" | "file" | "app";

export type SettingsChange = { 
/**
 * Only what the user just changed, so changes from another window are not overwritten.
 */
change: Partial<AppSettings>, };

export type SettingsPath = { path: string, };

export type Shared = { access: Sharing, canChange: boolean, };

export type Sharing = "teamEdit" | "teamView" | "private";

export type ShowChange = { key: string, 
/**
 * Also shows secrets typed directly into the request.
 */
reveal: boolean, };

export type ShowCommand = { targets: Array<string>, config: RunConfig, environment?: string, 
/**
 * Also write a JUnit report for CI.
 */
junit: boolean, };

export type ShowExample = { example: ExampleDoc, };

export type ShowInConsole = { on: boolean, };

export type ShowVersion = { item: string, reference: string, 
/**
 * Also shows secrets typed directly into the request.
 */
reveal: boolean, };

export type Shown = { 
/**
 * Also shows typed secrets.
 */
reveal: boolean, };

export type ShownChange = { change: FileChange, old: string, new: string, yaml: boolean, hidden: boolean, };

/**
 * One version of an item, next to the previous one and the current one.
 */
export type ShownVersion = { 
/**
 * As YAML. `null` when it did not exist then, or was deleted.
 */
before: string | null, after: string | null, current: string | null, 
/**
 * Difference between this version and the current one.
 */
since: Array<PartChange>, hidden: boolean, };

export type SignIn = { 
/**
 * The server ID the user was shown, from `remote.peek` or `remote.list`.
 */
server: string, address: string, pin: string | null, login: string, password: string, 
/**
 * Keeps the sign-in on this machine.
 */
stay: boolean, 
/**
 * From the authenticator app, or a recovery code, when the server asks for one.
 */
code?: string, };

export type SignInPlace = { server: string, address: string, pin: string | null, };

export type SkippedItem = { id: string, 
/**
 * Missing skips the whole item.
 */
hits?: Array<HitPlace>, };

/**
 * An unusable line.
 */
export type SkippedLine = { line: number, reason: string, };

export type SkippedSecret = { name: string, reason: string, };

export type SlowerItem = { 
/**
 * Position in this run's request list.
 */
item: number, 
/**
 * Average, in milliseconds.
 */
before: number, now: number, };

/**
 * Where the code differs from the request, or still lacks something to run.
 */
export type SnippetNote = { "kind": "problem", text: string, } | { "kind": "missing", names: Array<string>, } | { "kind": "secrets", names: Array<string>, } | { "kind": "masked" } | { "kind": "loginMasked", login: string, } | { "kind": "loginUnfilled", login: string, } | { "kind": "loginUnsupported", login: string, } | { "kind": "loginFetched", login: string, } | { "kind": "loginExpires", login: string, } | { "kind": "scripts" } | { "kind": "cookies", names: Array<string>, } | { "kind": "embedded", names: Array<string>, } | { "kind": "unchosen", names: Array<string>, } | { "kind": "files", folder: string, } | { "kind": "gap", gap: Gap, };

export type SnippetParams = { request: Compose, target: string, options?: { [key in string]: JsonValue }, 
/**
 * Replace variables with values. Off leaves every `{{variable}}`.
 */
resolve: boolean, 
/**
 * Allow secret values in the code.
 */
secrets: boolean, };

/**
 * A language with its library.
 */
export type SnippetTarget = { id: string, language: string, library: string, 
/**
 * The editor's highlighter name.
 */
highlight: string, options: Array<OptionSpec>, };

export type SnippetView = { code: string, notes: Array<SnippetNote>, 
/**
 * The request has no address so `code` is empty.
 */
blank: boolean, };

export type SocketClosed = { code: number | null, reason: string, by: SocketEnd, };

/**
 * How to keep the connection. Empty entries use the app's defaults: no subprotocol, no reconnect,
 * 5 seconds between reconnects and a largest message of 64 MB.
 */
export type SocketConnection = { protocols: Array<string>, reconnectAttempts: number | null, reconnectIntervalMs: number | null, maxMessageMb: number | null, };

export type SocketEnd = "app" | "server" | "lost" | "fault" | "tooBig";

/**
 * Pings from the server. They are not message rows.
 */
export type SocketHeartbeat = { pings: number, 
/**
 * The latest one, Unix milliseconds.
 */
last: number | null, };

export type SocketMessage = { type: PayloadKind, text: string, };

export type SocketName = { session: string, };

/**
 * The pending reconnect.
 */
export type SocketRetry = { attempt: number, of: number, 
/**
 * When it will connect, Unix milliseconds.
 */
at: number, };

export type SocketState = "connecting" | "open" | "waiting" | "closed";

/**
 * A session as the UI sees it.
 */
export type SocketView = { session: string, 
/**
 * The document used to connect.
 */
doc: WebSocketDoc, state: SocketState, 
/**
 * The subprotocol the server chose.
 */
protocol: string | null, 
/**
 * When connected, Unix milliseconds.
 */
since: number | null, 
/**
 * The address being connected to, with vault secrets masked.
 */
url: string | null, 
/**
 * The latest handshake.
 */
report: SendReport | null, retry: SocketRetry | null, closed: SocketClosed | null, heartbeat: SocketHeartbeat, 
/**
 * Increases with each report. Answers and events travel separately and may arrive out of
 * order: a lower number is older.
 */
step: number, };

export type SourceDoc = { id: string, 
/**
 * Table name in SQL.
 */
name: string, kind: SourceKind, 
/**
 * Relative to the workspace folder; a file outside the workspace has its full path.
 */
path: string, csv?: CsvOptions, json?: JsonOptions, sheet?: string, 
/**
 * Number of rows at the top of the sheet to skip before the column names.
 */
skip?: number, 
/**
 * Column types that override the guessed ones.
 */
columns?: { [key in string]: ColumnKind }, };

export type SourceKind = "file";

export type SourceShape = { id: string, status: SourceStatus, message: string | null, columns: Array<DatasetColumn>, 
/**
 * `null` when not loaded.
 */
rows: number | null, 
/**
 * Rows with a mismatched cell count.
 */
ragged: number, size: number, 
/**
 * The file is inside the workspace, so other machines have it too.
 */
inside: boolean, 
/**
 * Full path on this machine.
 */
file: string, 
/**
 * When loaded, in Unix milliseconds.
 */
loadedAt: number | null, };

export type SourceStatus = "ready" | "notLoaded" | "missing" | "broken" | "untrusted";

export type SpecApplied = { 
/**
 * What `spec.undo` takes.
 */
undo: string, updated: number, added: number, 
/**
 * Requests edited since the comparison, which were not touched.
 */
stale: Array<string>, };

export type SpecApplyParams = { comparison: string, 
/**
 * Changes to take; for a decision, the specification's version.
 */
changes: Array<number>, 
/**
 * Decisions settled by keeping what the collection has.
 */
keep?: Array<number>, 
/**
 * New operations not to be offered again.
 */
leaveOut?: Array<number>, };

export type SpecArea = "name" | "description" | "url" | "auth" | "param" | "pathParam" | "header" | "body" | "bodyKey" | "savedBodies" | "example";

export type SpecCandidate = { id: string, name: string, url: string, };

export type SpecChange = { n: number, kind: SpecChangeKind, id: string, at: string, name: string, method: string, parts: Array<SpecPart>, 
/**
 * Folders a new request goes into.
 */
folders: Array<string>, 
/**
 * Only sample data or documentation differs.
 */
sample: boolean, candidates: Array<SpecCandidate>, };

export type SpecChangeKind = "update" | "decision" | "new" | "gone" | "match";

export type SpecCollection = { collection: string, };

export type SpecCompareParams = { collection: string, 
/**
 * A file or address the user chose. Defaults to the linked one.
 */
source?: string, matches?: Array<SpecMatch>, 
/**
 * The user agreed to download from a host they had not chosen themselves.
 */
allow?: boolean, };

export type SpecComparison = { 
/**
 * The host to ask about before anything is downloaded. Nothing else is filled in then.
 */
consent: string | null, id: string, changes: Array<SpecChange>, 
/**
 * Requests that are already as the specification says.
 */
unchanged: number, serversChanged: boolean, source: string, 
/**
 * An account or token was in the address and is not saved.
 */
stripped: boolean, };

export type SpecLinkParams = { collection: string, source: string, 
/**
 * Import options, when they differ from how the collection was made.
 */
options?: { [key in string]: JsonValue }, };

export type SpecLinked = { source: string, 
/**
 * An account or token was in the address and is not saved.
 */
stripped: boolean, };

export type SpecMatch = { 
/**
 * The operation, as a comparison named it.
 */
at: string, 
/**
 * The request ID.
 */
request: string, };

export type SpecPart = { area: SpecArea, name: string, what: SpecWhat, 
/**
 * `None` when there is nothing there.
 */
mine: string | null, theirs: string | null, };

export type SpecPreview = { 
/**
 * The request as it is, empty for a new one.
 */
before: string, 
/**
 * The request with this change taken, empty when there is nothing to take.
 */
after: string, };

export type SpecPreviewParams = { comparison: string, change: number, };

export type SpecState = { 
/**
 * Empty when the collection is not linked.
 */
source: string, 
/**
 * When something was last taken from the specification.
 */
applied: number | null, 
/**
 * The file differs from the one last taken from. An address is only read when asked.
 */
changed: boolean, 
/**
 * Why the file cannot be read now.
 */
problem: string | null, };

export type SpecUndoParams = { id: string, };

export type SpecWhat = "added" | "removed" | "changed" | "required";

/**
 * Where to put the item. Without `index` at the end, without `parent` at the top level.
 */
export type Spot = { parent?: string, index?: number, };

export type SpotDetail = { key: string, text: string, };

export type SpotSide = { text: string, syntax: SpotSyntax, 
/**
 * The row is disabled.
 */
off: boolean, 
/**
 * Other cells of the row where the versions differ.
 */
more: Array<SpotDetail>, };

export type SpotSyntax = "text" | "json" | "xml" | "html" | "javascript" | "graphql" | "yaml";

export type SpotView = { 
/**
 * Pass back to `sync.answer` and `sync.mixed`.
 */
key: string, 
/**
 * Part of the document, such as `headers` or `body`.
 */
part: string, 
/**
 * Sub-part, such as `beforeRequest` of `scripts`.
 */
inner: string | null, 
/**
 * The list row, by the name the user gave.
 */
row: string | null, 
/**
 * `null` means that version lacks this place.
 */
current: SpotSide | null, other: SpotSide | null, };

/**
 * A value dropped from the cache because the server rejected the request carrying it.
 */
export type StaleSecret = { 
/**
 * Vault item name.
 */
name: string, 
/**
 * How long it was kept, in milliseconds.
 */
age: number, };

export type StarWorkspace = { id: string, starred: boolean, };

export type Start = { mock: string, 
/**
 * Lets other machines on the network call, for this run only.
 */
lan?: boolean, };

export type StartRun = { 
/**
 * IDs of the collections, folders and requests to run.
 */
targets: Array<string>, config: RunConfig, 
/**
 * The active environment, used when `config` chooses none.
 */
environment?: string, 
/**
 * Run only these, such as the previous run's failures.
 */
only?: Array<RunPick>, 
/**
 * Answers to the questions of `run.questions`. Not saved.
 */
answers?: { [key in string]: string }, };

export type StartTerminal = { cols: number, rows: number, };

export type States = { app: { [key in string]: JsonValue }, 
/**
 * Empty when no workspace is open.
 */
workspace: { [key in string]: JsonValue }, };

/**
 * What the user has to do to sign a connection in.
 */
export type Step = "browser" | "device" | "code" | "password" | "token" | "secretId";

export type StepId = { turn: number, step: number, };

export type Stop = { send: string, };

export type StopAgents = { 
/**
 * Empty stops every agent working here.
 */
session?: string, };

export type StopParams = { job: string, };

export type StopReason = "removals" | "gone" | "failed";

export type StopRun = { run: number, };

export type StoppedCopies = { 
/**
 * `false`: the server could not be told, so the key is still listed there.
 */
revoked: boolean, };

export type StreamEvent = { 
/**
 * Which one in the response, from 0.
 */
index: number, kind: string, id: string, data: string, 
/**
 * `data` is only the head.
 */
cut: boolean, 
/**
 * Milliseconds the server asked to wait before reconnecting.
 */
retry: number | null, 
/**
 * The connection closed before this event was complete.
 */
unfinished: boolean, 
/**
 * Milliseconds after headers. `null` when unknown.
 */
at: number | null, };

export type SuggestUrls = { text: string, limit: number, 
/**
 * Type of the open item: HTTP addresses do not work for WebSocket. Empty means an HTTP
 * request.
 */
kind?: Kind, 
/**
 * ID of the open item, so it is not suggested to itself.
 */
except?: string, };

export type SuggestedRequest = { 
/**
 * Still has `{{variables}}`, even when the suggestion comes from history.
 */
doc: RequestDoc, 
/**
 * Where that request takes variables and auth. `null` when standalone or that place is gone.
 */
parent: string | null, };

export type Switch = { mock: string, scenario: string, 
/**
 * For this run only; not written to the file.
 */
faults?: MockFaults, };

export type SwitchBranch = { name: string, 
/**
 * Creates a branch from the current point.
 */
create: boolean, };

export type SyncChoice = { "type": "keep" } | { "type": "take", main: string, rest: string, };

/**
 * A generated file that differs from the current one.
 */
export type SyncFile = { 
/**
 * Path relative to the mock directory.
 */
name: string, current: string, generated: string, };

export type SyncListen = "auto" | "poll";

export type SyncMock = { mock: string, 
/**
 * Empty regenerates on its own when allowed.
 */
how?: SyncChoice, };

export type SyncMode = "auto" | "manual";

/**
 * Mock code compared with its source.
 */
export type SyncState = { "state": "current" } | { "state": "updated" } | { "state": "edited" } | { "state": "failed", message: string, };

export type TableCell = { kind: TableCellKind, text: string, 
/**
 * `text` is only the head.
 */
cut: boolean, };

export type TableCellKind = "missing" | "word" | "text" | "nested";

export type TablePage = { columns: Array<string>, 
/**
 * Rows before filtering.
 */
rows: number, 
/**
 * Rows left after filtering.
 */
found: number, page: Array<TableRow>, };

export type TableRow = { 
/**
 * Which row of the original, from 0.
 */
index: number, cells: Array<TableCell>, };

export type Tail = { turn: number, text: string, next: number, 
/**
 * Unread text remains.
 */
more: boolean, };

export type Take = "skip" | "add" | "replace";

export type TakeDataFile = { path: string, 
/**
 * File name in the workspace, the current one by default.
 */
name?: string, };

export type TakeGlobals = "skip" | "missing" | "overwrite";

export type TakeSuggestion = { source: UrlSource, };

export type Targets = { targets: Array<string>, };

export type Template = "project" | "testing" | "playground";

export type TemplateId = { id: string, };

export type TemplateInfo = { id: string, name: string, about: string, 
/**
 * Saved by the user, so deletable.
 */
mine: boolean, 
/**
 * Requests inside.
 */
requests: number, 
/**
 * Why this template cannot be used.
 */
problem: string | null, };

/**
 * Language of a built-in template. Only the UI knows which it shows, since users may follow the
 * operating system.
 */
export type TemplateLanguage = "vi" | "en";

export type TemplateUsed = { id: string, 
/**
 * Definition files the workspace already had with other content, so kept.
 */
kept: Array<string>, };

export type TemplateView = { name: string, about: string, ask: Array<Blank>, tree: ItemTree, };

export type TerminalInfo = { id: string, 
/**
 * Shell name, numbered when several are alike.
 */
name: string, 
/**
 * A command is running, so typing goes to it.
 */
busy: boolean, };

export type TerminalNews = { parts: Array<TerminalPart>, 
/**
 * Terminals in `seen` that are gone.
 */
gone: Array<string>, };

export type TerminalPart = { id: string, name: string, 
/**
 * Base64, since a part may end inside a multibyte character.
 */
data: string, next: number, 
/**
 * A piece before was lost; clear the screen before drawing on.
 */
lost: boolean, 
/**
 * Exit code once the shell ended.
 */
exit: number | null, };

export type TestState = "passed" | "failed" | "skipped";

export type TestView = { name: string, state: TestState, message: string | null, phase: ScriptPhase, 
/**
 * Name of the collection, folder or request holding the script.
 */
owner: string, 
/**
 * `null` when the place is unclear, for example two share a name.
 */
ownerId: string | null, 
/**
 * The line that failed the test, from 1.
 */
line: number | null, 
/**
 * Generated by a Tests table row, not written by the user.
 */
check: boolean, 
/**
 * `CheckLine.key` of that row.
 */
row: string | null, };

export type ThemeChoice = "system" | "light" | "dark";

export type TimeBucket = { 
/**
 * Slowest in this column, inclusive. `null` means no limit.
 */
to: number | null, count: number, };

/**
 * Milliseconds per phase. `null` when a phase did not happen, such as on a reused connection.
 */
export type TimingsView = { startedAt: number, dns: number | null, tcp: number | null, tls: number | null, send: number, wait: number, download: number, total: number, };

/**
 * How much the background leans to the accent colour.
 */
export type Tint = "none" | "soft" | "strong";

export type TlsView = { version: string, cipher: string, alpn: string | null, verifyError: string | null, 
/**
 * The server's certificate comes first.
 */
certificates: Array<CertificateView>, 
/**
 * Set when the server asked for a client certificate.
 */
client: ClientAuthView | null, };

export type ToCode = { 
/**
 * What the code does differently from the old mock.
 */
warnings: Array<string>, };

export type TokenDetails = { token: TokenView, 
/**
 * The readable part when the token is a JWT.
 */
access: JwtView | null, idToken: JwtView | null, };

export type TokenFor = { 
/**
 * Only its auth, location and environment are used.
 */
request: Compose, };

export type TokenFrom = { "type": "provider", 
/**
 * The method name as in the file.
 */
grant: string, host: string, } | { "type": "request", request: string, } | { "type": "aws", host: string, } | { "type": "unknown" };

export type TokenOf = { id: string, };

/**
 * Whether this request has a token to send. No network.
 */
export type TokenStatus = { 
/**
 * Same method; the one in use has `active`.
 */
tokens: Array<TokenView>, 
/**
 * Why a token cannot be fetched yet.
 */
problem: string | null, 
/**
 * Variables without a value.
 */
missing: Array<string>, 
/**
 * The app can receive the answer at the callback address entered.
 */
listens: boolean, 
/**
 * Set when AWS keys come from a local profile.
 */
profile: ProfileStatus | null, };

/**
 * The real value, asked only when the user reveals or copies.
 */
export type TokenValues = { access: string, idToken: string | null, refresh: string | null, };

/**
 * One token in the list, without its value.
 */
export type TokenView = { id: string, 
/**
 * Used for every request obtained the same way.
 */
active: boolean, name: string, from: TokenFrom, 
/**
 * Whose token, when the token says.
 */
account: string | null, scope: string | null, 
/**
 * Unix milliseconds.
 */
obtainedAt: number, 
/**
 * `null` when unknown.
 */
expiresAt: number | null, 
/**
 * A new one can be fetched without anyone signing in.
 */
canRefresh: boolean, hasIdToken: boolean, hasRefreshToken: boolean, };

/**
 * A tool call as far as it has been told. Later messages fill in or replace single fields.
 */
export type ToolLine = { id: string, title?: string, 
/**
 * The tool's own name, when the agent gives one.
 */
name?: string, 
/**
 * `read`, `edit`, `delete`, `move`, `search`, `execute`, `think`, `fetch` or `other`.
 */
kind?: string, 
/**
 * `pending`, `in_progress`, `completed` or `failed`.
 */
status?: string, input?: unknown, output?: unknown, content?: Array<Content>, 
/**
 * Files it says it touches.
 */
locations?: Array<string>, };

/**
 * What caused the exchange.
 */
export type TrafficSource = "request" | "login" | "script" | "nested" | "token";

export type Transfer = { ids: Array<string>, 
/**
 * Directory of the workspace holding them. Empty means the open one.
 */
from?: string, 
/**
 * Directory of the receiving workspace. Empty means the open one.
 */
to?: string, place: Spot, 
/**
 * Create a collection of this name at the destination and put them in it, instead of `place`.
 */
newCollection?: string, 
/**
 * Environments to copy. Ones the destination has stay as they are there. Empty means those the
 * environments in `ids` take variables from.
 */
environments?: Array<string>, 
/**
 * Versions being edited in the open workspace: the copy takes what the user sees. Not used for
 * moves, since the UI asks to save first.
 */
drafts?: Array<EditedDoc>, };

export type Transferred = { 
/**
 * IDs at the destination, in the order of the `ids` sent.
 */
ids: Array<string>, 
/**
 * Everything added to the destination, environments included.
 */
created: Array<string>, 
/**
 * Trash IDs of what left the old workspace.
 */
trash: Array<string>, 
/**
 * Linked copies that stayed and became standalone requests.
 */
detached: number, secrets: Array<LeftVariables>, 
/**
 * gRPC definitions and shared mock code just copied, so undo drops exactly them.
 */
files: Array<string>, 
/**
 * Such files the destination already had with other content, so its copy is kept.
 */
kept: Array<string>, };

/**
 * What is inside a deleted thing, to preview before restoring.
 */
export type TrashContent = { 
/**
 * ID of the outermost item.
 */
root: string, nodes: Array<TreeNode>, };

export type TrashId = { id: string, };

/**
 * One deleted thing.
 */
export type TrashItem = { id: string, 
/**
 * The item's ID when in the tree.
 */
item: string, kind: Kind, name: string, 
/**
 * Requests only.
 */
method: string | null, removedAt: number, 
/**
 * When it is purged. `null` when kept forever.
 */
expiresAt: number | null, 
/**
 * Items inside.
 */
inside: number, 
/**
 * Names of the levels that held it, collection first.
 */
trail: Array<string>, 
/**
 * ID of its direct parent.
 */
parent: string | null, workspace: string, workspaceName: string, 
/**
 * `null` when the workspace directory is gone.
 */
workspacePath: string | null, 
/**
 * `null` when the user deleted it on this machine.
 */
reason: TrashReason | null, };

/**
 * Why sync put something away.
 */
export type TrashReason = { "why": "remote", by: string, } | { "why": "unseen" };

/**
 * A tree item, only what the sidebar needs.
 */
export type TreeNode = { id: string, kind: Kind, name: string, parent: string | null, children: Array<string>, revision: string, 
/**
 * Requests only.
 */
method: string | null, url: string | null, tags: Array<string>, status: string | null, color: string | null, examples: Array<ExampleNode>, 
/**
 * The original this request follows.
 */
link?: LinkNode | null, 
/**
 * Collections only: IDs of environments pinned to it, the first is the default.
 */
environments?: Array<string>, 
/**
 * Environments only: ID of the environment it takes more variables from.
 */
extends?: string, 
/**
 * Datasets only: sources and views, so suggestions and pickers need not ask again.
 */
parts?: Array<DatasetPart>, 
/**
 * Mocks only.
 */
mock?: MockNode, 
/**
 * Why the file cannot be read. Broken items still show for the user to fix.
 */
problem: FileProblem | null, };

export type TreeStep = { item: string, name: string, kind: Kind, method: string | null, step: TreeStepKind, 
/**
 * Parts that will change in what is restored.
 */
parts: Array<PartChange>, };

export type TreeStepKind = "bringBack" | "revert" | "remove";

export type TreeView = { 
/**
 * IDs in sidebar order.
 */
collections: Array<string>, environments: Array<string>, datasets?: Array<string>, mocks: Array<string>, nodes: { [key in string]: TreeNode }, };

export type TriedPlace = { 
/**
 * Length of the value; the value is not returned. `null` while a field still has to be chosen.
 */
length: number | null, 
/**
 * Field names of the document here.
 */
fields: Array<string>, 
/**
 * The location in full form.
 */
place: string, };

export type TriedWorkspace = { name: string, 
/**
 * Number of matches.
 */
count: number, 
/**
 * Some matches, masked.
 */
examples: Array<string>, 
/**
 * Why it could not be tried.
 */
problem: string | null, };

export type TroubleKind = "missing" | "file" | "sql" | "refused" | "connect" | "login" | "tls" | "tunnel" | "timeout" | "stopped" | "tooBig" | "other";

export type TrustDataFile = { path: string, };

export type TryPattern = { pattern: CustomPattern, 
/**
 * Text the user pasted to try.
 */
sample?: string, 
/**
 * Directories of workspaces to try scanning.
 */
roots?: Array<string>, };

export type TryPlace = { store: string, place: string, };

export type TurnId = { turn: number, };

export type TurnLimits = { 
/**
 * Requests the turn may send, counting those scripts send.
 */
sends: number, 
/**
 * The tools of the app it may call.
 */
tools: Array<string>, 
/**
 * Only methods that change nothing, even where another was allowed before.
 */
safeOnly?: boolean, };

export type TwoFactorCode = { server: string, code: string, };

export type TwoFactorProof = { server: string, password: string, code: string, };

export type TwoFactorSetup = { 
/**
 * To type into an authenticator that can't read the picture.
 */
secret: string, 
/**
 * The QR code, a string per row with `1` for a dark square. The app draws it itself: nothing
 * that came from the server is put on the page as markup.
 */
qr: Array<string>, };

export type Unabsorb = { receipt: Receipt, };

export type UndoId = { undo: string, };

export type UndoParams = { 
/**
 * Directory of the workspace moved from; missing means the open one.
 */
root?: string, token: string, 
/**
 * Edited versions of every item that differ from the file.
 */
drafts: Array<ScanItem>, };

export type UndoRename = { undo: string, drafts: Array<EditedDoc>, };

export type UndoReport = { undone: number, needsChoice: Array<AgentConflict>, 
/**
 * What cannot be taken back because it is no longer there.
 */
kept: Array<string>, 
/**
 * Requests already sent, which cannot be taken back.
 */
sent: Array<string>, };

export type UndoTransfer = { from?: string, to?: string, created: Array<string>, trash: Array<string>, files?: Array<string>, };

/**
 * The edited version after undoing.
 */
export type UndoneItem = { id: string, draft: Doc | null, doc: Doc | null, revision: string | null, };

export type UnevenLines = { first: number, count: number, };

export type UnlockVault = { 
/**
 * The password, or the recovery code when `recovery`.
 */
words: string, recovery: boolean, };

export type UpdateWorkspace = { 
/**
 * Empty means the open workspace.
 */
id?: string, name?: string, description?: string, 
/**
 * An empty string preselects no environment.
 */
environment?: string, };

export type UploadDataFile = { 
/**
 * The same ID for every piece of one file.
 */
id: string, name: string, offset: number, 
/**
 * The content of this piece, as base64.
 */
data: string, };

/**
 * Which URL handling the request is sent with.
 */
export type UrlRules = "new" | "old";

/**
 * Where to take the whole request from when chosen.
 */
export type UrlSource = { "type": "history", id: number, at: number, } | { "type": "item", id: string, 
/**
 * Names from the collection down to the request.
 */
path: Array<string>, };

export type UrlSuggestion = { 
/**
 * Empty when the item has no method.
 */
method: string, 
/**
 * The address shown, with secret-looking values masked.
 */
url: string, source: UrlSource, };

/**
 * How full the model's context is.
 */
export type Usage = { used: number, size: number, };

export type UseTemplate = { id: string, 
/**
 * Name of the new collection.
 */
name: string, 
/**
 * Values for the variables the template asks.
 */
values: { [key in string]: string }, language: TemplateLanguage, };

export type UsedItem = { id: string, kind: Kind, name: string, path: Array<string>, method: string | null, 
/**
 * There are unsaved changes; the edited version is renamed too.
 */
unsaved: boolean, uses: Array<VariableUse>, };

export type ValueKey = { key: string, };

export type ValuePlace = { 
/**
 * `null` when a filter expression produced the value, or the response is several concatenated
 * values.
 */
path: Array<PathPart> | null, };

export type VariableColumns = "one" | "two";

export type VariableDoc = { name: string, 
/**
 * Shared value, stored in the file. This machine's private value lives elsewhere.
 */
value: JsonValue | null, description: string, 
/**
 * The value of a secret variable is never written to file.
 */
secret: boolean, enabled: boolean, };

/**
 * A function used after `|` in `{{name | base64}}`.
 */
export type VariableFunction = { name: string, 
/**
 * What goes in the parentheses, empty when it takes nothing. The part with `?` is optional.
 */
args: string, about: string, };

export type VariableName = { scope: string, name: string, };

export type VariableNames = { scope: string, names: Array<string>, };

/**
 * One use of a variable, enough for the user to recognise it.
 */
export type VariableUse = { place: SearchPlace, 
/**
 * JSON pointer of the field in the document, such as `/headers/0/value`.
 */
pointer: string, 
/**
 * Position of the name in the field, in UTF-16 units. Empty when the field is secret.
 */
from: number, to: number, 
/**
 * Name of the row holding it, such as a header or example name.
 */
names: Array<string>, 
/**
 * Line in the field, from 1. `null` when the field has one line.
 */
line: number | null, before: string, after: string, };

export type VariableUses = { items: Array<UsedItem>, total: number, 
/**
 * Local values mentioning the variable. They are not in files.
 */
local: number, 
/**
 * Other places with a same-named variable sharing uses. They do not rename on their own.
 */
others: Array<SameName>, 
/**
 * Names of places being renamed that already have the new name. Then it cannot be renamed.
 */
taken: Array<string>, 
/**
 * Names of other places that already have the new name.
 */
clashes: Array<string>, 
/**
 * Names of items with scripts naming variables only at run time.
 */
unsure: Array<string>, 
/**
 * Names of items with broken files that could not be searched.
 */
unread: Array<string>, };

export type VaultAction = "read" | "write" | "remove";

/**
 * An empty box means Vault's default.
 */
export type VaultAuth = { "method": "oidc", mount: string, role: string, redirect: string, } | { "method": "token", fromFile: boolean, } | { "method": "appRole", mount: string, roleId: string, } | { "method": "password", engine: PasswordKind, mount: string, username: string, } | { "method": "jwt", issuer: string, clientId: string, scope: string, mount: string, role: string, redirect: string, };

export type VaultGrantView = { workspace: string, 
/**
 * `null` when the app no longer knows that workspace.
 */
workspaceName: string | null, owner: string, name: string, at: number, };

export type VaultImport = { 
/**
 * The file is encrypted; a password is needed to see inside.
 */
needsPassword: boolean, items: Array<ImportedSecret>, 
/**
 * Lines that were not accepted, with why.
 */
skipped: Array<SkippedSecret>, };

export type VaultImported = { added: number, replaced: number, kept: number, };

export type VaultItemId = { id: string, };

export type VaultItemIds = { ids: Array<string>, };

export type VaultItemView = { id: string, name: string, note: string, 
/**
 * Empty means any host.
 */
domains: Array<string>, enabled: boolean, hasValue: boolean, usedAt: number | null, updatedAt: number, 
/**
 * ID of the external store the item takes its value from. `null` when it holds its own.
 */
store: string | null, 
/**
 * Where in that store.
 */
place: string | null, 
/**
 * `null` when the store was deleted.
 */
storeName: string | null, 
/**
 * When the value held in memory was fetched, Unix milliseconds.
 */
fetchedAt: number | null, };

export type VaultScript = { 
/**
 * Collection ID, or a standalone request ID: permission is granted per this place.
 */
owner: string, owner_name: string, 
/**
 * Name of the collection, folder or request holding the script.
 */
place: string, 
/**
 * Vault items the script mentions. Empty when names are built at run time.
 */
names: Array<string>, 
/**
 * The whole script, for the user to read before deciding.
 */
source: string, allowed: boolean, };

export type VaultScripts = "ask" | "never";

export type VaultSettings = { 
/**
 * Minutes of no use before auto-lock, 0 never. Only meaningful with a password.
 */
lockAfterMin: number, lockOnSleep: boolean, scripts: VaultScripts, 
/**
 * Minutes to keep external store values in memory, at most 60. 0 fetches per request.
 */
storeCacheMin: number, };

export type VaultState = { 
/**
 * A password is needed to unlock.
 */
password: boolean, 
/**
 * There is a recovery code for a forgotten password.
 */
recovery: boolean, locked: boolean, inConsole: boolean, };

export type VaultUse = { 
/**
 * Vault item name.
 */
name: string, item: string, kind: Kind, 
/**
 * Name of the collection, folder, request or environment.
 */
label: string, 
/**
 * The field holding it, such as `headers`.
 */
place: string, };

export type VersionItem = { item: string, name: string, kind: Kind | null, action: HistoryAction, 
/**
 * Difference from the previous version.
 */
parts: Array<PartChange>, };

/**
 * One save by the app, or one commit.
 */
export type VersionView = { 
/**
 * To open or restore this version: `local:<number>` or `git:<commit hash>`.
 */
reference: string, 
/**
 * Unix milliseconds.
 */
at: number, 
/**
 * The committer. `null` for changes made on this machine.
 */
author: string | null, 
/**
 * The commit message.
 */
title: string | null, items: Array<VersionItem>, };

export type ViewDoc = { id: string, name: string, description: string, query: string, 
/**
 * ID of the database source when this is that database's native SQL.
 */
source?: string, };

export type ViewInfo = { kind: ContentKind, 
/**
 * The type the app detects, whatever the user chose.
 */
detected: ContentKind, 
/**
 * Standard name, such as `windows-1258`.
 */
charset: string, charsetSource: CharsetSource, 
/**
 * The text is beautified.
 */
pretty: boolean, problem: ViewProblem | null, 
/**
 * Some bytes did not fit the charset and were replaced with `�`.
 */
broken: boolean, 
/**
 * Number of text parts, asked with `response.part`. 0 when empty or not text.
 */
parts: number, 
/**
 * UTF-16 units, JavaScript's `length`.
 */
length: number, lines: number, 
/**
 * Filter results. `null` without a filter.
 */
results: number | null, 
/**
 * Can be shown as an SVG image.
 */
svg: boolean, 
/**
 * Values in this text have paths in the response.
 */
hasPaths: boolean, 
/**
 * This audio or video is only a segment and cannot play alone.
 */
piece: MediaPiece | null, };

export type ViewOf = { 
/**
 * Name of the response in memory.
 */
id: string, 
/**
 * The `Content-Type` header value as is.
 */
contentType: string, 
/**
 * The type the user chose. Missing lets the app detect.
 */
kind?: ContentKind, 
/**
 * The charset the user chose. Missing lets the app detect.
 */
charset?: string, 
/**
 * Indent per level. When set, the text is beautified if the app can for this type.
 */
indent?: string, filter?: Filter, 
/**
 * Try reading as JSON first, whatever the server declares.
 */
jsonFirst: boolean, 
/**
 * The text is the body bytes in base64, neither decoded nor beautified.
 */
base64?: boolean, };

/**
 * The first place that could not be beautified.
 */
export type ViewProblem = { message: string, line: number, column: number, };

export type VisibleParams = { 
/**
 * The request, folder or collection being composed.
 */
item?: string, environment?: string, };

/**
 * A variable usable where you are composing.
 */
export type VisibleVariable = { name: string, 
/**
 * `null` for a secret variable.
 */
value: JsonValue | null, secret: boolean, origin: Origin, 
/**
 * The scope holding the variable, and its display name.
 */
scope: string, scopeName: string, 
/**
 * Name of the vault item this secret variable takes its value from.
 */
fromVault: string | null, 
/**
 * A higher-priority place has the same name, so this one is unused.
 */
shadowed: boolean, 
/**
 * No value on this machine, for example a secret of a just downloaded workspace.
 */
empty: boolean, };

export type VisualizerParams = { template: string, data: JsonValue, options: JsonValue, theme: PageTheme, 
/**
 * For formatting numbers and dates.
 */
language: string, words: PageWords, };

export type VisualizerView = { template: string, data: JsonValue, options: JsonValue, };

export type WatchedEnvFile = { environment: string, path: string, state: EnvFileState, };

/**
 * A WebSocket connection as the user wrote it, with `{{variable}}` still in place.
 */
export type WebSocketDoc = { name: string, description: string, tags: Array<string>, 
/**
 * Like `RequestDoc::url`.
 */
url: string, params: Array<Field>, pathParams: Array<Field>, headers: Array<Field>, auth: AuthDoc | null, 
/**
 * The message being written.
 */
message: SocketMessage, 
/**
 * Named messages to send again.
 */
messages: Array<SavedMessage>, 
/**
 * `timeoutMs` is the limit for the handshake.
 */
settings: SendSettings, connection: SocketConnection, };

export type Who = { "who": "you" } | { "who": "person", name: string, } | { "who": "had" } | { "who": "unknown" };

export type WorkspaceAt = { 
/**
 * The workspace directory.
 */
path: string, };

export type WorkspaceDetails = { collections: number, environments: number, requests: number, 
/**
 * Uncommitted files. `null` when not in Git or Git cannot be asked.
 */
changes: number | null, 
/**
 * Bytes of the files the app created.
 */
size: number, };

export type WorkspaceId = { id: string, };

export type WorkspaceInfo = { 
/**
 * Key on this machine. Two copies of a directory have different keys.
 */
id: string, name: string, path: string, 
/**
 * The name of the file at the root that marks the workspace.
 */
manifest: string, description: string, 
/**
 * The preselected environment, in `apivo.yaml`.
 */
environment: string | null, 
/**
 * The colour in `apivo.yaml`, seen by everyone.
 */
sharedLook: Look | null, 
/**
 * The colour used only on this machine, over the shared one.
 */
ownLook: Look | null, 
/**
 * Scratch space: the UI names it by language and offers to move to a real workspace.
 */
scratch: boolean, };

export type WorkspacePeople = { 
/**
 * `invited` or `team`.
 */
audience: string, 
/**
 * What the whole team gets when the audience is the team.
 */
teamRole: string, people: Array<WorkspacePerson>, };

export type WorkspacePerson = { id: string, login: string, name: string, 
/**
 * A service account rather than a person.
 */
service: boolean, 
/**
 * The role given on this workspace: `viewer`, `editor`, `admin` or empty.
 */
role: string, 
/**
 * Opens it without a role on it, as a team manager or an owner of the server.
 */
everything: boolean, 
/**
 * Single collections of it they have a role on.
 */
collections: number, };

export type WorkspaceSize = { id: string, name: string, items: number, 
/**
 * Current contents, without earlier versions.
 */
bytes: number, changedAt: number | null, };

export type WouldForget = { 
/**
 * Earlier versions, those of the items below included.
 */
versions: number, 
/**
 * Deleted items that could still be brought back.
 */
items: number, workspaces: number, };

export type WriteExport = { 
/**
 * The file to write. For several uncompressed files, the directory holding them.
 */
path: string, asZip?: boolean, 
/**
 * The user agreed to replace existing files.
 */
overwrite?: boolean, 
/**
 * IDs of collections, folders, requests and environments (`globals` is the global variables).
 * Empty means the whole workspace.
 */
items?: Array<string>, format: string, options?: Record<string, JsonValue>, 
/**
 * Also writes secret variable values.
 */
secrets?: boolean, 
/**
 * Writes this machine's local values instead of the shared ones.
 */
localValues?: boolean, };

export type WriteTerminal = { id: string, data: string, };

export type Written = { 
/**
 * Existing files that would be replaced. Nothing is written while non-empty.
 */
clashes: Array<string>, };

/** Parameters and result of each method. */
export interface Api {
  'agent.activity': { params: Nothing; result: AgentActivity };
  'agent.change': { params: StepId; result: AgentDiff };
  'agent.connections': { params: Nothing; result: Array<AgentConnectionView> };
  'agent.lastSend': { params: LastSendParams; result: SendReport | null };
  'agent.reaches': { params: Nothing; result: Array<AgentReachView> };
  'agent.removeReach': { params: ReachId; result: null };
  'agent.resolve': { params: Resolve; result: null };
  'agent.review': { params: ScriptId; result: null };
  'agent.revoke': { params: ConnectionId; result: null };
  'agent.scripts': { params: Nothing; result: Array<AgentScriptView> };
  'agent.seen': { params: SeenItem; result: null };
  'agent.setAccess': { params: SetAccess; result: null };
  'agent.status': { params: Nothing; result: AgentStatus };
  'agent.stop': { params: StopAgents; result: null };
  'agent.touched': { params: Nothing; result: Array<string> };
  'agent.undo': { params: TurnId; result: UndoReport };
  'app.diagnostics': { params: Nothing; result: Diagnostics };
  'app.info': { params: Nothing; result: AppInfo };
  'app.report': { params: Mishap; result: null };
  'asks.answer': { params: AnswerAsk; result: null };
  'asks.list': { params: Nothing; result: Array<Ask> };
  'background.off': { params: Nothing; result: BackgroundStatus };
  'background.on': { params: Nothing; result: BackgroundStatus };
  'background.status': { params: Nothing; result: BackgroundStatus };
  'change.activity': { params: Nothing; result: Array<VersionView> };
  'change.list': { params: ItemHistory; result: Array<VersionView> };
  'change.preview': { params: CollectionPoint; result: Array<TreeStep> };
  'change.restore': { params: RestoreVersion; result: null };
  'change.restoreTree': { params: CollectionPoint; result: RestoredCollection };
  'change.show': { params: ShowVersion; result: ShownVersion };
  'chat.agents': { params: ChatAgentsParams; result: Array<ChatAgent> };
  'chat.answer': { params: ChatAnswerParams; result: null };
  'chat.check': { params: ChatCheckParams; result: Array<string> };
  'chat.configure': { params: ChatConfigureParams; result: null };
  'chat.install': { params: ChatInstallParams; result: Array<ChatAgent> };
  'chat.list': { params: Nothing; result: Array<ChatSummary> };
  'chat.read': { params: ChatReadParams; result: ChatView };
  'chat.remove': { params: ChatIdParams; result: null };
  'chat.rename': { params: ChatRenameParams; result: null };
  'chat.restore': { params: ChatIdParams; result: null };
  'chat.send': { params: ChatSendParams; result: null };
  'chat.start': { params: ChatStartParams; result: ChatStarted };
  'chat.stop': { params: ChatStopParams; result: Array<ChatQueued> };
  'chat.unqueue': { params: ChatUnqueueParams; result: null };
  'check.describe': { params: Rows; result: Array<CheckLine> };
  'check.fromResponse': { params: FromResponse; result: Array<CheckDoc> };
  'check.paths': { params: ResponseId; result: Array<JsonPlace> };
  'check.script': { params: Rows; result: string };
  'commandLine.info': { params: Nothing; result: CommandLineInfo | null };
  'commandLine.install': { params: Nothing; result: CommandLineInfo | null };
  'commandLine.remove': { params: Nothing; result: CommandLineInfo | null };
  'console.clear': { params: Nothing; result: null };
  'console.list': { params: Nothing; result: Array<ConsoleEntry> };
  'console.save': { params: SaveConsole; result: null };
  'cookies.export': { params: ExportCookies; result: number };
  'cookies.grants': { params: Nothing; result: Array<CookieGrantView> };
  'cookies.import': { params: CookieFile; result: AddedCookies };
  'cookies.list': { params: Nothing; result: Array<CookieView> };
  'cookies.paste': { params: PasteCookies; result: PastedCookies };
  'cookies.put': { params: PutCookie; result: CookieProblem | null };
  'cookies.remove': { params: RemoveCookies; result: Array<CookieView> };
  'cookies.restore': { params: RestoreCookies; result: null };
  'cookies.revoke': { params: RevokeCookies; result: null };
  'curl.parse': { params: ParseCurl; result: ParsedCurl };
  'dataset.broken': { params: Nothing; result: Array<DatasetBroken> };
  'dataset.cancel': { params: CancelDatasetJob; result: null };
  'dataset.check': { params: CheckDatasetSql; result: DatasetTrouble | null };
  'dataset.close': { params: CloseDataset; result: null };
  'dataset.format': { params: DatasetSql; result: DatasetSql };
  'dataset.generate': { params: GenerateData; result: GeneratedData };
  'dataset.load': { params: LoadDatasetSource; result: SourceShape };
  'dataset.look': { params: LookAtFile; result: DatasetLook };
  'dataset.preview': { params: PreviewRunRows; result: RunRowsPreview };
  'dataset.query': { params: RunDatasetQuery; result: DatasetAnswer };
  'dataset.renameSource': { params: RenameDatasetSource; result: DatasetDoc };
  'dataset.row': { params: ReadDatasetRow; result: Array<JsonValue> };
  'dataset.rows': { params: ReadDatasetRows; result: DatasetRowPage };
  'dataset.sample': { params: Nothing; result: DatasetSampled };
  'dataset.save': { params: ExportDataset; result: DatasetExported };
  'dataset.saveText': { params: SaveDatasetText; result: DatasetTextSaved };
  'dataset.shape': { params: ReadDatasetShape; result: DatasetShape };
  'dataset.take': { params: TakeDataFile; result: DatasetTaken };
  'dataset.text': { params: ReadDatasetText; result: DatasetText };
  'dataset.trust': { params: TrustDataFile; result: null };
  'dataset.upload': { params: UploadDataFile; result: DatasetTaken };
  'dataset.usage': { params: ReadDatasetUsage; result: DatasetUsage };
  'draft.list': { params: Nothing; result: { [key in string]: JsonValue } };
  'draft.read': { params: DraftId; result: JsonValue | null };
  'draft.remove': { params: RemoveDraft; result: null };
  'draft.save': { params: SaveDraft; result: null };
  'envFile.diff': { params: EnvironmentId; result: Array<EnvChange> };
  'envFile.forget': { params: EnvironmentId; result: null };
  'envFile.list': { params: Nothing; result: Array<WatchedEnvFile> };
  'envFile.update': { params: EnvironmentId; result: EnvFileUpdated };
  'example.compare': { params: CompareAnswers; result: ComparedAnswers };
  'example.make': { params: MakeExample; result: MadeExample };
  'example.show': { params: ShowExample; result: SendReport };
  'export.formats': { params: Nothing; result: Array<ExportFormat> };
  'export.plan': { params: Selection; result: ExportPlan };
  'export.text': { params: Selection; result: string };
  'export.write': { params: WriteExport; result: Written };
  'file.check': { params: CheckFile; result: Array<Finding> };
  'file.create': { params: FilePath; result: FilePath };
  'file.list': { params: Nothing; result: Array<string> };
  'file.locate': { params: LocateFile; result: LocatedFile };
  'file.read': { params: FilePath; result: FileText };
  'file.save': { params: SaveFile; result: SavedFile };
  'git.abort': { params: Nothing; result: null };
  'git.addRemote': { params: AddRemote; result: null };
  'git.author': { params: Nothing; result: GitIdentity };
  'git.branchLoss': { params: BranchName; result: BranchLoss };
  'git.branches': { params: Nothing; result: Array<BranchView> };
  'git.commit': { params: CommitChanges; result: Committed };
  'git.conflicts': { params: Nothing; result: Array<GitConflict> };
  'git.deleteBranch': { params: DeleteBranch; result: DeletedBranch };
  'git.diff': { params: ShowChange; result: ShownChange };
  'git.discard': { params: DiscardChanges; result: DiscardedChanges };
  'git.fetch': { params: GitJob; result: null };
  'git.finish': { params: Nothing; result: ConflictsLeft };
  'git.identity': { params: GitIdentity; result: null };
  'git.init': { params: Nothing; result: null };
  'git.markResolved': { params: MarkResolved; result: ConflictsLeft };
  'git.pull': { params: GitJob; result: Pulled };
  'git.push': { params: GitJob; result: Pushed };
  'git.requestPage': { params: Nothing; result: RequestPage | null };
  'git.resolve': { params: ResolveConflict; result: ConflictsLeft };
  'git.restoreBranch': { params: RestoreBranch; result: null };
  'git.status': { params: Nothing; result: GitStatus };
  'git.stop': { params: GitJob; result: null };
  'git.switch': { params: SwitchBranch; result: null };
  'grpc.add': { params: GrpcAddParams; result: GrpcAdded };
  'grpc.call': { params: GrpcCallParams; result: SendReport };
  'grpc.definition': { params: GrpcDefinitionParams; result: GrpcDefinitionView };
  'grpc.finish': { params: GrpcFinishParams; result: null };
  'grpc.sample': { params: GrpcTypeParams; result: string };
  'grpc.say': { params: GrpcSayParams; result: null };
  'grpc.shape': { params: GrpcTypeParams; result: GrpcShape };
  'history.adopt': { params: AdoptHistory; result: null };
  'history.clear': { params: Nothing; result: null };
  'history.keep': { params: KeepHistory; result: null };
  'history.list': { params: HistoryFilter; result: Array<HistoryEntry> };
  'history.open': { params: HistoryId; result: OpenedHistory };
  'history.remove': { params: HistoryIds; result: null };
  'history.request': { params: HistoryId; result: SentRequest };
  'history.restore': { params: HistoryIds; result: null };
  'history.usage': { params: Nothing; result: HistoryUsage };
  'import.address': { params: AddressText; result: RepoAddress | null };
  'import.apply': { params: ApplyImport; result: ImportDone };
  'import.branches': { params: AddressText; result: RepoBranches };
  'import.close': { params: ImportId; result: null };
  'import.find': { params: FindData; result: FoundData };
  'import.formats': { params: Nothing; result: Array<FormatInfo> };
  'import.options': { params: ChooseOptions; result: ImportFile };
  'import.probe': { params: AddressText; result: RepoBranches | null };
  'import.read': { params: ReadSources; result: ImportPlan };
  'import.undo': { params: ImportId; result: null };
  'intro.sample': { params: SampleParams; result: SampleServer };
  'item.compare': { params: Compare; result: Compared };
  'item.copyTo': { params: Transfer; result: Transferred };
  'item.create': { params: CreateItem; result: Created };
  'item.duplicate': { params: DuplicateItem; result: Duplicated };
  'item.edit': { params: FileOf; result: null };
  'item.facts': { params: FileOf; result: ItemFacts };
  'item.insert': { params: InsertTree; result: Created };
  'item.lineage': { params: ItemId; result: Array<ParentLevel> };
  'item.link': { params: MoveItems; result: CreatedItems };
  'item.move': { params: Relocate; result: Moved };
  'item.moveTo': { params: Transfer; result: Transferred };
  'item.needs': { params: NeedsOf; result: Needs };
  'item.places': { params: WorkspaceAt; result: Places };
  'item.putBack': { params: PutBack; result: null };
  'item.read': { params: ItemId; result: ItemView };
  'item.reconcile': { params: Reconcile; result: Reconciled };
  'item.relink': { params: Relink; result: null };
  'item.remove': { params: RemoveItems; result: RemovedItems };
  'item.rename': { params: RenameItem; result: Saved };
  'item.save': { params: SaveItem; result: Saved };
  'item.tree': { params: ItemId; result: ItemTree };
  'item.undoTransfer': { params: UndoTransfer; result: null };
  'keystore.add': { params: AddKeystore; result: AddedKeystore };
  'keystore.answer': { params: AnswerKeystore; result: null };
  'keystore.browse': { params: BrowseKeystore; result: KeystorePage };
  'keystore.cancel': { params: KeystoreId; result: null };
  'keystore.change': { params: ChangeKeystore; result: ChangedKeystore };
  'keystore.check': { params: KeystoreId; result: KeystoreReach };
  'keystore.forget': { params: ForgetValues; result: null };
  'keystore.list': { params: Nothing; result: KeystoreList };
  'keystore.remove': { params: KeystoreId; result: null };
  'keystore.restore': { params: KeystoreId; result: null };
  'keystore.signIn': { params: KeystoreId; result: KeystoreSignInView };
  'keystore.signOut': { params: KeystoreId; result: null };
  'keystore.tools': { params: LookForTools; result: KeystoreTools };
  'live.clear': { params: LogName; result: null };
  'live.message': { params: ReadMessage; result: MessageText };
  'live.page': { params: ReadLog; result: MessagePage };
  'live.restore': { params: LogName; result: boolean };
  'live.save': { params: SaveLog; result: null };
  'login.answer': { params: LoginAnswer; result: null };
  'login.begin': { params: BeginLogin; result: LoginView };
  'login.cancel': { params: LoginOf; result: boolean };
  'login.profiles': { params: Nothing; result: Array<AwsProfileView> };
  'login.sample': { params: SampleOf; result: SampleView };
  'mock.addresses': { params: MockId; result: Array<BaseAddress> };
  'mock.call': { params: OneCall; result: CallView };
  'mock.calls': { params: Calls; result: CallPage };
  'mock.clear': { params: MockRunId; result: null };
  'mock.clearState': { params: ClearMockState; result: null };
  'mock.endpoints': { params: MockId; result: MockEndpoints };
  'mock.example': { params: ForRequest; result: MadeFromCall };
  'mock.exampleFrom': { params: FromCall; result: MadeFromCall };
  'mock.files': { params: MockId; result: Array<MockFile> };
  'mock.make': { params: MakeMock; result: MadeMock };
  'mock.point': { params: Point; result: Pointed };
  'mock.removeRuns': { params: MockRunIds; result: null };
  'mock.renameScenario': { params: RenameScenario; result: null };
  'mock.restoreRuns': { params: MockRunIds; result: null };
  'mock.runs': { params: MockRuns; result: Array<MockRunView> };
  'mock.setState': { params: SetMockState; result: null };
  'mock.start': { params: Start; result: MockRunning };
  'mock.state': { params: Nothing; result: Array<MockRunning> };
  'mock.states': { params: MockStates; result: MockStateView };
  'mock.stop': { params: MockId; result: null };
  'mock.sync': { params: SyncMock; result: SyncState };
  'mock.syncPreview': { params: MockId; result: Array<SyncFile> };
  'mock.toCode': { params: MockId; result: ToCode };
  'mock.use': { params: Switch; result: MockRunning };
  'monitor.allowScripts': { params: AllowScripts; result: null };
  'monitor.allowVault': { params: AllowVault; result: null };
  'monitor.changes': { params: MonitorId; result: MonitorChanges };
  'monitor.check': { params: CheckMonitor; result: Array<CheckProblem> };
  'monitor.enable': { params: EnableMonitor; result: MonitorSummary };
  'monitor.forgetVault': { params: MonitorId; result: null };
  'monitor.list': { params: Nothing; result: Array<MonitorSummary> };
  'monitor.metrics': { params: MetricsParams; result: MonitorMetrics };
  'monitor.next': { params: NextRuns; result: Array<number> };
  'monitor.points': { params: ReadPoints; result: Array<MonitorPoint> };
  'monitor.read': { params: MonitorId; result: MonitorFile };
  'monitor.remove': { params: MonitorId; result: null };
  'monitor.restore': { params: MonitorId; result: MonitorSummary };
  'monitor.run': { params: MonitorId; result: RunEntry };
  'monitor.save': { params: SaveMonitor; result: MonitorSummary };
  'monitor.vaultScripts': { params: MonitorId; result: Array<VaultScript> };
  'presets.list': { params: Nothing; result: Array<HeaderPreset> };
  'presets.remove': { params: RemovePreset; result: RemovedPreset | null };
  'presets.save': { params: SavePreset; result: Array<HeaderPreset> };
  'problem.fix': { params: FixProblem; result: null };
  'problem.list': { params: Nothing; result: Array<Finding> };
  'remote.account': { params: ServerId; result: ServerAccount };
  'remote.addMember': { params: AddMember; result: Invitation };
  'remote.addService': { params: AddService; result: ServiceAccount };
  'remote.audit': { params: ReadAudit; result: AuditPage };
  'remote.backUp': { params: ServerId; result: BackupFile };
  'remote.backupCopies': { params: ServerId; result: BackupCopies | null };
  'remote.browserCancel': { params: BrowserId; result: null };
  'remote.browserStart': { params: BrowserStart; result: BrowserPage };
  'remote.browserWait': { params: BrowserId; result: ServerView };
  'remote.changeKey': { params: ChangeKey; result: KeyInfo };
  'remote.changeMember': { params: ChangeMember; result: null };
  'remote.changePassword': { params: ChangePassword; result: null };
  'remote.changeService': { params: ChangeService; result: ServiceAccount };
  'remote.choosePassword': { params: ChoosePassword; result: null };
  'remote.collections': { params: ServerWorkspace; result: Array<CollectionName> };
  'remote.confirm': { params: ConfirmPassword; result: null };
  'remote.confirmTwoFactor': { params: TwoFactorCode; result: RecoveryCodes };
  'remote.copyBackupNow': { params: ServerId; result: BackupCopies | null };
  'remote.disableTwoFactor': { params: TwoFactorProof; result: null };
  'remote.downloadBackup': { params: DownloadBackup; result: Downloaded };
  'remote.endOtherSessions': { params: ServerId; result: Ended };
  'remote.endSession': { params: EndSession; result: null };
  'remote.exportAudit': { params: ExportAudit; result: Exported };
  'remote.forget': { params: ServerId; result: null };
  'remote.forgotPassword': { params: ForgotPassword; result: null };
  'remote.keepBackupCopies': { params: KeepCopies; result: BackupCopies };
  'remote.keyPolicy': { params: ServerId; result: KeyPolicy };
  'remote.keys': { params: ListKeys; result: Array<KeyInfo> };
  'remote.list': { params: Nothing; result: Array<ServerView> };
  'remote.memberCode': { params: ServerMember; result: Invitation };
  'remote.members': { params: ServerId; result: Members };
  'remote.newKey': { params: CreateKey; result: NewKey };
  'remote.newRecoveryCodes': { params: TwoFactorProof; result: RecoveryCodes };
  'remote.overview': { params: ServerId; result: Overview | null };
  'remote.peek': { params: Peek; result: Peeked };
  'remote.people': { params: ServerWorkspace; result: WorkspacePeople };
  'remote.removeService': { params: OneService; result: null };
  'remote.resetPassword': { params: ResetPassword; result: null };
  'remote.revokeKeys': { params: RevokeKeys; result: Revoked };
  'remote.rotateKey': { params: RotateKey; result: NewKey };
  'remote.sendsMail': { params: SignInPlace; result: boolean };
  'remote.serviceKeys': { params: OneService; result: Array<KeyInfo> };
  'remote.services': { params: ServerId; result: Array<ServiceAccount> };
  'remote.sessions': { params: ServerId; result: Array<SessionInfo> };
  'remote.setEmail': { params: SetEmail; result: null };
  'remote.setKeyPolicy': { params: SetKeyPolicy; result: KeyPolicy };
  'remote.setPerson': { params: SetPerson; result: null };
  'remote.setUpkeepSettings': { params: ChangeUpkeep; result: ServerSettings };
  'remote.signIn': { params: SignIn; result: ServerView };
  'remote.signOut': { params: ServerId; result: null };
  'remote.startTwoFactor': { params: ServerId; result: TwoFactorSetup };
  'remote.stopBackupCopies': { params: ServerId; result: StoppedCopies };
  'remote.upkeep': { params: ServerId; result: ServerStatus | null };
  'remote.upkeepSettings': { params: ServerId; result: ServerSettings };
  'remote.workspaces': { params: ServerId; result: Array<RemoteSpace> };
  'request.cancel': { params: CancelSend; result: boolean };
  'request.preview': { params: Outgoing; result: PreviewView };
  'request.questions': { params: Outgoing; result: Array<Asked> };
  'request.retest': { params: RetestParams; result: SendReport };
  'request.saveFile': { params: SaveEmbedded; result: null };
  'request.send': { params: SendParams; result: SendReport };
  'request.sentAlong': { params: Outgoing; result: SentAlong };
  'request.stop': { params: Stop; result: boolean };
  'response.at': { params: ReadValue; result: ValuePlace | null };
  'response.bytes': { params: ReadBytes; result: string };
  'response.event': { params: ReadRow; result: string };
  'response.events': { params: ReadEvents; result: EventPage };
  'response.incoming': { params: ReadIncoming; result: IncomingView | null };
  'response.part': { params: ReadPart; result: string };
  'response.row': { params: ReadRow; result: Array<string> };
  'response.save': { params: SaveResponse; result: null };
  'response.shape': { params: ReadView; result: { [key in string]: Array<string> } };
  'response.table': { params: ReadTable; result: TablePage | null };
  'response.tail': { params: ReadTail; result: Tail | null };
  'response.text': { params: ReadResponse; result: ResponseText };
  'response.value': { params: ReadValue; result: string | null };
  'response.view': { params: ReadView; result: ViewInfo };
  'run.bases': { params: Targets; result: Array<BaseAddress> };
  'run.command': { params: ShowCommand; result: RunCommand };
  'run.compare': { params: CompareRuns; result: RunComparison | null };
  'run.data': { params: ReadData; result: RunData };
  'run.export': { params: ExportRun; result: null };
  'run.import': { params: ImportRun; result: RunEntry };
  'run.item': { params: RunItemId; result: RunItemView };
  'run.list': { params: Nothing; result: Array<RunEntry> };
  'run.open': { params: RunId; result: OpenedRun };
  'run.questions': { params: StartRun; result: Array<Asked> };
  'run.remove': { params: RunIds; result: null };
  'run.restore': { params: RunIds; result: null };
  'run.rows': { params: ReadRows; result: Array<RunRow> };
  'run.size': { params: StartRun; result: RunSize };
  'run.start': { params: StartRun; result: RunEntry };
  'run.stop': { params: StopRun; result: boolean };
  'scan.check': { params: CheckParams; result: ScanCheck };
  'scan.commit': { params: ScanCommitParams; result: ScanCommit };
  'scan.history': { params: RunParams; result: ScanHistory };
  'scan.ignore': { params: IgnoreParams; result: null };
  'scan.kinds': { params: Nothing; result: Array<string> };
  'scan.list': { params: Nothing; result: ScanReport };
  'scan.mark': { params: MarkParams; result: null };
  'scan.move': { params: MoveParams; result: ScanMoved };
  'scan.patterns': { params: Nothing; result: Array<CustomPattern> };
  'scan.places': { params: ValueKey; result: Array<ScanPlace> };
  'scan.removePattern': { params: PatternId; result: Array<CustomPattern> };
  'scan.run': { params: RunParams; result: ScanSummary };
  'scan.savePattern': { params: SavePattern; result: Array<CustomPattern> };
  'scan.setMode': { params: SetScanMode; result: ScanSettings };
  'scan.settings': { params: Nothing; result: ScanSettings };
  'scan.stop': { params: StopParams; result: boolean };
  'scan.tryPattern': { params: TryPattern; result: PatternTrial };
  'scan.undo': { params: UndoParams; result: ScanUndone };
  'search.cancel': { params: CancelSearch; result: boolean };
  'search.find': { params: SearchParams; result: SearchResult };
  'search.plan': { params: ReplaceParams; result: ReplacePlan };
  'search.replace': { params: ReplaceParams; result: Replaced };
  'search.restore': { params: RestoreParams; result: Reverted };
  'settings.change': { params: SettingsChange; result: null };
  'settings.defaults': { params: Nothing; result: AppSettings };
  'settings.export': { params: SettingsPath; result: null };
  'settings.get': { params: Nothing; result: AppSettings };
  'settings.read': { params: SettingsPath; result: ReadSettings };
  'settings.secrets': { params: Nothing; result: Array<string> };
  'settings.set': { params: SetSettings; result: null };
  'settings.setSecret': { params: SetSecret; result: null };
  'snippet.create': { params: SnippetParams; result: SnippetView };
  'snippet.targets': { params: Nothing; result: Array<SnippetTarget> };
  'socket.connect': { params: ConnectSocket; result: SocketView };
  'socket.disconnect': { params: DisconnectSocket; result: null };
  'socket.ping': { params: SocketName; result: null };
  'socket.retry': { params: SocketName; result: null };
  'socket.send': { params: SendSocket; result: SentMessage };
  'socket.sessions': { params: NoParams; result: Array<SocketView> };
  'spec.apply': { params: SpecApplyParams; result: SpecApplied };
  'spec.compare': { params: SpecCompareParams; result: SpecComparison };
  'spec.link': { params: SpecLinkParams; result: SpecLinked };
  'spec.preview': { params: SpecPreviewParams; result: SpecPreview };
  'spec.state': { params: SpecCollection; result: SpecState };
  'spec.undo': { params: SpecUndoParams; result: null };
  'spec.unlink': { params: SpecCollection; result: null };
  'state.all': { params: Nothing; result: States };
  'state.set': { params: SetState; result: null };
  'suggest.request': { params: TakeSuggestion; result: SuggestedRequest };
  'suggest.urls': { params: SuggestUrls; result: Array<UrlSuggestion> };
  'sync.access': { params: Nothing; result: Shared | null };
  'sync.allowRemoval': { params: AllowRemoval; result: LinkState };
  'sync.answer': { params: Answering; result: Answered };
  'sync.checkout': { params: Checkout; result: CheckedOut };
  'sync.connect': { params: Join; result: LinkState };
  'sync.disconnect': { params: Nothing; result: null };
  'sync.held': { params: Nothing; result: Array<HeldItem> };
  'sync.log': { params: LogPage; result: Array<LogEntry> };
  'sync.mixed': { params: Mixing; result: Mixed };
  'sync.now': { params: Nothing; result: LinkState };
  'sync.pause': { params: Nothing; result: LinkState };
  'sync.preview': { params: Preview; result: Comparison };
  'sync.questions': { params: Shown; result: Array<QuestionView> };
  'sync.removedBeside': { params: Nothing; result: Array<string> };
  'sync.restoreFile': { params: RestoreFile; result: null };
  'sync.resume': { params: Nothing; result: LinkState };
  'sync.setAccess': { params: ChangeSharing; result: Shared };
  'sync.setMode': { params: SetMode; result: LinkState };
  'sync.state': { params: Nothing; result: LinkState };
  'sync.undoAnswer': { params: UndoId; result: null };
  'template.list': { params: ListTemplates; result: Array<TemplateInfo> };
  'template.read': { params: ReadTemplate; result: TemplateView };
  'template.remove': { params: TemplateId; result: null };
  'template.save': { params: SaveTemplate; result: SavedTemplate };
  'template.use': { params: UseTemplate; result: TemplateUsed };
  'terminal.close': { params: CloseTerminal; result: boolean };
  'terminal.list': { params: Nothing; result: Array<TerminalInfo> };
  'terminal.read': { params: ReadTerminals; result: TerminalNews };
  'terminal.resize': { params: ResizeTerminal; result: null };
  'terminal.start': { params: StartTerminal; result: TerminalInfo };
  'terminal.write': { params: WriteTerminal; result: null };
  'text.encode': { params: EncodeText; result: number };
  'text.format': { params: FormatText; result: string };
  'token.details': { params: TokenOf; result: TokenDetails };
  'token.discover': { params: Discover; result: ProviderView };
  'token.list': { params: Nothing; result: Array<TokenView> };
  'token.refresh': { params: TokenOf; result: TokenView };
  'token.remove': { params: RemoveTokens; result: null };
  'token.reveal': { params: TokenOf; result: TokenValues };
  'token.status': { params: TokenFor; result: TokenStatus };
  'token.use': { params: TokenOf; result: null };
  'trash.list': { params: Nothing; result: Array<TrashItem> };
  'trash.peek': { params: TrashId; result: TrashContent };
  'trash.purge': { params: PurgeItems; result: null };
  'trash.read': { params: ReadTrash; result: Doc };
  'trash.restore': { params: RestoreItem; result: Restored };
  'variables.dynamic': { params: Nothing; result: Array<DynamicVariable> };
  'variables.forget': { params: VariableName; result: null };
  'variables.forgetAll': { params: VariableNames; result: null };
  'variables.functions': { params: Nothing; result: Array<VariableFunction> };
  'variables.keep': { params: SetValue; result: null };
  'variables.local': { params: ScopeId; result: Array<LocalValue> };
  'variables.rename': { params: RenameVariable; result: Renamed };
  'variables.reveal': { params: VariableName; result: string | null };
  'variables.set': { params: SetValue; result: null };
  'variables.setAll': { params: SetValues; result: null };
  'variables.undoRename': { params: UndoRename; result: Array<UndoneItem> };
  'variables.uses': { params: RenameVariable; result: VariableUses };
  'variables.visible': { params: VisibleParams; result: Array<VisibleVariable> };
  'vault.add': { params: AddVaultItem; result: AddedVaultItem };
  'vault.allow': { params: AllowHost; result: null };
  'vault.change': { params: ChangeVaultItem; result: null };
  'vault.clearPassword': { params: CurrentPassword; result: null };
  'vault.export': { params: ExportVault; result: ExportedVault };
  'vault.grants': { params: Nothing; result: Array<VaultGrantView> };
  'vault.import': { params: ImportVault; result: VaultImported };
  'vault.link': { params: LinkVaultItem; result: LinkedVaultItem };
  'vault.linkMany': { params: LinkMany; result: null };
  'vault.list': { params: Nothing; result: Array<VaultItemView> };
  'vault.lock': { params: Nothing; result: null };
  'vault.newCode': { params: CurrentPassword; result: RecoveryCode };
  'vault.readImport': { params: ReadVaultFile; result: VaultImport };
  'vault.remove': { params: VaultItemIds; result: null };
  'vault.reset': { params: Nothing; result: null };
  'vault.restore': { params: VaultItemIds; result: null };
  'vault.reveal': { params: VaultItemId; result: string | null };
  'vault.revoke': { params: RevokeGrant; result: null };
  'vault.saveCode': { params: SaveRecoveryCode; result: null };
  'vault.setPassword': { params: SetPassword; result: RecoveryCode };
  'vault.setValue': { params: SetVaultValue; result: null };
  'vault.showInConsole': { params: ShowInConsole; result: null };
  'vault.state': { params: Nothing; result: VaultState };
  'vault.tryPlace': { params: TryPlace; result: TriedPlace };
  'vault.unlock': { params: UnlockVault; result: null };
  'vault.uses': { params: Nothing; result: Array<VaultUse> };
  'visualizer.page': { params: VisualizerParams; result: BuiltPage };
  'visualizer.sample': { params: SampleTable; result: string };
  'visualizer.save': { params: SaveVisualizer; result: null };
  'workspace.absorb': { params: Absorb; result: Absorbed };
  'workspace.adopt': { params: AdoptScratch; result: WorkspaceInfo };
  'workspace.archive': { params: ArchiveWorkspace; result: null };
  'workspace.clone': { params: CloneWorkspace; result: Cloned };
  'workspace.close': { params: Nothing; result: null };
  'workspace.create': { params: CreateWorkspace; result: WorkspaceInfo };
  'workspace.details': { params: WorkspaceId; result: WorkspaceDetails };
  'workspace.forget': { params: ForgetWorkspace; result: null };
  'workspace.info': { params: Nothing; result: WorkspaceInfo };
  'workspace.inspect': { params: FolderPath; result: FolderInfo };
  'workspace.list': { params: Nothing; result: Array<KnownWorkspace> };
  'workspace.locate': { params: PlaceWorkspace; result: string };
  'workspace.move': { params: PlaceWorkspace; result: string };
  'workspace.nodes': { params: NodesParams; result: Array<TreeNode> };
  'workspace.open': { params: OpenWorkspace; result: WorkspaceInfo };
  'workspace.peek': { params: FolderPath; result: TreeView };
  'workspace.reload': { params: Nothing; result: null };
  'workspace.removal': { params: WorkspaceId; result: RemovalPlan };
  'workspace.remove': { params: RemoveWorkspace; result: null };
  'workspace.renameManifest': { params: WorkspaceId; result: WorkspaceInfo };
  'workspace.scratch': { params: Nothing; result: WorkspaceInfo };
  'workspace.scratchContents': { params: Nothing; result: ScratchContents };
  'workspace.setLook': { params: SetLook; result: WorkspaceInfo };
  'workspace.star': { params: StarWorkspace; result: null };
  'workspace.stopClone': { params: CloneJob; result: null };
  'workspace.suggest': { params: NameForFolder; result: string };
  'workspace.tree': { params: Nothing; result: TreeView };
  'workspace.unabsorb': { params: Unabsorb; result: null };
  'workspace.update': { params: UpdateWorkspace; result: WorkspaceInfo };
}

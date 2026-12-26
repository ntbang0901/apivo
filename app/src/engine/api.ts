// Sinh tự động từ crates/service. Đừng sửa tay: chạy `pnpm bindings`.

/**
 * Lỗi hiện thẳng cho người dùng.
 */
export type ApiError = { code: ErrorCode, message: string, detail: JsonValue | null, };

/**
 * Tin báo cho mọi cửa sổ khi có gì đổi mà không phải do chính cửa sổ đó vừa làm.
 */
export type AppEvent = { "type": "itemsChanged", added: Array<string>, changed: Array<string>, removed: Array<string>, 
/**
 * Thứ tự hoặc chỗ đứng trong cây đã đổi.
 */
moved: boolean, } | { "type": "trashChanged" } | { "type": "draftChanged", id: string, 
/**
 * Cửa sổ vừa ghi, để nó khỏi nghe lại chính mình.
 */
window: string | null, } | { "type": "workspaceChanged" } | { "type": "workspacesChanged" } | { "type": "workspaceMoved", path: string, } | { "type": "workspaceLost" } | { "type": "workspaceRemoved" } | { "type": "cloneProgress", job: string, stage: CloneStage, 
/**
 * Phần trăm của chặng này.
 */
percent: number, } | { "type": "valuesChanged", scopes: Array<string>, } | { "type": "cookiesChanged" } | { "type": "settingsChanged" } | { "type": "historyAdded", entry: HistoryEntry, } | { "type": "historyChanged" } | { "type": "console", entries: Array<ConsoleEntry>, } | { "type": "resync" };

export type AppInfo = { version: string, 
/**
 * `macos`, `windows` hoặc `linux`.
 */
platform: string, dataDir: string, 
/**
 * Thư mục gợi ý để tạo workspace mới.
 */
workspacesDir: string, };

/**
 * Cài đặt của cả app. Mục nào thiếu trong bản đã lưu thì lấy giá trị mặc định.
 */
export type AppSettings = { theme: ThemeChoice, language: Language, 
/**
 * Cỡ của cả giao diện, tính bằng phần trăm.
 */
zoom: number, requestLayout: RequestLayout, 
/**
 * Bấm một lần vào request chỉ mở tạm; tab đó bị thay khi mở request khác mà chưa sửa gì.
 */
previewTabs: boolean, confirmClose: boolean, autoSave: boolean, editor: EditorSettings, 
/**
 * Cách gửi mặc định. Collection, folder và request đặt khác đi được.
 */
send: SendSettings, 
/**
 * Mili giây, 0 là không giới hạn.
 */
scriptTimeoutMs: number, 
/**
 * MB, 0 là không giới hạn.
 */
maxResponseMb: number, 
/**
 * Tự thêm header `Cache-Control: no-cache`.
 */
sendNoCache: boolean, 
/**
 * Tên header mang mã riêng của mỗi lần gửi. Trống là không gửi.
 */
requestIdHeader: string, files: FileSettings, proxy: ProxySettings, certificates: Array<ClientCertificate>, 
/**
 * File PEM chứa CA tin thêm.
 */
caFiles: Array<string>, 
/**
 * Ghi khóa phiên TLS ra file này để Wireshark giải mã được.
 */
tlsKeyLog: string, history: HistorySettings, 
/**
 * Phím tắt người dùng đổi: tên lệnh sang tổ hợp phím. Chuỗi trống là tắt phím tắt đó.
 */
shortcuts: { [key in string]: string }, };

export type ArchiveWorkspace = { id: string, archived: boolean, };

/**
 * Kiểu xác thực và các tham số của kiểu đó, đặt tên như Postman.
 */
export type AuthDoc = { 
/**
 * `none` là cố ý không xác thực. Muốn lấy của cấp cha thì để cả mục này trống.
 */
type: string, } & ({ [key in string]: number | string | boolean | Array<JsonValue> | { [key in string]: JsonValue } | null });

/**
 * Body của request. Chỉ phần ứng với `type` được gửi đi; các phần khác được giữ để người dùng
 * đổi kiểu qua lại mà không mất chữ đã gõ.
 */
export type BodyDoc = { type: BodyKind, text: string, form: Array<Field>, parts: Array<PartDoc>, 
/**
 * Đường dẫn, tính từ thư mục của workspace nếu là đường dẫn tương đối.
 */
file: string, query: string, 
/**
 * JSON người dùng gõ, có thể còn `{{biến}}`.
 */
variables: string, operationName: string, };

export type BodyKind = "none" | "json" | "xml" | "html" | "javascript" | "text" | "form" | "multipart" | "file" | "graphql";

export type BodyPreview = { 
/**
 * `null` khi nội dung không phải là chữ.
 */
text: string | null, bytes: number, 
/**
 * `text` chỉ là phần đầu.
 */
truncated: boolean, };

export type CancelSend = { send: string, };

export type CertificateView = { subject: string, issuer: string, serial: string, 
/**
 * Mili giây từ 1970.
 */
validFrom: number, validTo: number, altNames: Array<string>, sha256: string, };

/**
 * Chứng chỉ client cho những địa chỉ khớp mẫu.
 */
export type ClientCertificate = { id: string, 
/**
 * Ví dụ `https://*.example.com`.
 */
host: string, cert: string, 
/**
 * Trống khi khóa nằm chung file với chứng chỉ, hoặc khi dùng file PFX.
 */
key: string, enabled: boolean, };

export type CloneJob = { job: string, };

export type CloneStage = "receiving" | "unpacking";

export type CloneWorkspace = { url: string, path: string, 
/**
 * Tên do nơi gọi đặt, để nhận tiến độ và để dừng.
 */
job: string, };

export type Cloned = { path: string, 
/**
 * Đường dẫn các workspace tìm thấy bên trong. Trống là repo chưa có workspace nào.
 */
workspaces: Array<string>, };

/**
 * Phần của collection không nằm trong các file con.
 */
export type CollectionDoc = { name: string, 
/**
 * Markdown.
 */
description: string, tags: Array<string>, 
/**
 * Trạng thái vòng đời do người dùng tự đặt, ví dụ "Đang làm".
 */
status: string, 
/**
 * Mọi request bên trong đều gửi các header này, trừ khi request tự ghi header trùng tên.
 */
headers: Array<Field>, auth: AuthDoc | null, scripts: Scripts, variables: Array<VariableDoc>, settings: SendSettings, 
/**
 * ID các environment nên dùng với collection này. Cái đầu tiên tự bật khi mở collection.
 */
environments: Array<string>, };

/**
 * Request đang soạn và nơi nó lấy biến, xác thực, script.
 */
export type Compose = { doc: RequestDoc, 
/**
 * Request đã lưu mà `doc` là bản đang sửa.
 */
item?: string, 
/**
 * Folder hoặc collection mà request chưa lưu nằm trong đó.
 */
parent?: string, environment?: string, };

export type ConnectionView = { local: string | null, remote: string | null, reused: boolean, proxy: string | null, tls: TlsView | null, };

export type ConsoleBody = { "type": "log", level: Level, values: Array<JsonValue>, } | { "type": "warning", text: string, } | { "type": "scriptError", problem: ScriptProblem, } | { "type": "testFailed", test: TestView, } | { "type": "traffic", source: TrafficSource, hops: Array<HopView>, error: Failure | null, };

export type ConsoleEntry = { id: number, at: number, 
/**
 * Lần gửi hoặc lần chạy sinh ra dòng này.
 */
send: string, item: string | null, name: string | null, body: ConsoleBody, };

/**
 * Cách hiện một nội dung.
 */
export type ContentKind = "json" | "xml" | "html" | "javascript" | "css" | "text" | "image" | "audio" | "video" | "pdf" | "binary";

export type CreateItem = { doc: Doc, place: Spot, };

export type CreateWorkspace = { path: string, name: string, 
/**
 * Bỏ trống là workspace trống.
 */
template?: Template, };

export type Created = { id: string, };

/**
 * Một phần tử của workspace.
 */
export type Doc = { "kind": "collection" } & CollectionDoc | { "kind": "folder" } & FolderDoc | { "kind": "request" } & RequestDoc | { "kind": "environment" } & EnvironmentDoc;

export type DraftId = { id: string, };

export type DuplicateItem = { id: string, name?: string, };

/**
 * Biến có sẵn, mỗi lần dùng là một giá trị mới, ví dụ `$guid`.
 */
export type DynamicVariable = { name: string, about: string, };

export type EditorSettings = { 
/**
 * Trống là font chữ đều nét của hệ điều hành.
 */
fontFamily: string, fontSize: number, indent: number, useTabs: boolean, wordWrap: boolean, lineNumbers: boolean, closeBrackets: boolean, vim: boolean, };

export type Envelope = { 
/**
 * `null` là chuyện của cả app.
 */
workspace: string | null, event: AppEvent, };

export type EnvironmentDoc = { name: string, description: string, 
/**
 * Màu để nhận ra môi trường đang dùng, ví dụ đỏ cho production.
 */
color: string, 
/**
 * ID environment mà environment này lấy biến từ đó trước khi thêm biến của mình.
 */
extends: string | null, variables: Array<VariableDoc>, };

export type ErrorCode = "notFound" | "conflict" | "invalid" | "refused" | "noWorkspace" | "locked" | "internal";

/**
 * Một cặp request và response đã lưu làm mẫu.
 */
export type ExampleDoc = { id: string, name: string, request: ExampleRequest | null, response: ExampleResponse, };

export type ExampleNode = { id: string, name: string, status: number, };

export type ExampleRequest = { method: string, url: string, params: Array<Field>, pathParams: Array<Field>, headers: Array<Field>, body: BodyDoc, };

export type ExampleResponse = { 
/**
 * 0 khi người dùng chưa ghi mã trạng thái.
 */
status: number, reason: string, headers: Array<Field>, body: string, 
/**
 * `json`, `xml`, `html`, `text`. Trống là tự đoán theo header.
 */
language: string, };

export type Failure = { 
/**
 * Mã kiểu Node, ví dụ `ECONNREFUSED`.
 */
code: string, message: string, 
/**
 * Người dùng nên thử gì.
 */
hint: string | null, };

/**
 * Một dòng trong bảng: param, header hoặc trường của form.
 */
export type Field = { name: string, 
/**
 * `null` là chỉ có tên, như `?debug` không có dấu `=`.
 */
value: string | null, description: string, enabled: boolean, };

export type FileProblem = { message: string, line: number | null, column: number | null, path: string, };

export type FileSettings = { 
/**
 * Cho request gửi cả file nằm ngoài thư mục workspace. Tắt theo mặc định, vì collection của
 * người khác có thể gửi file riêng của bạn đi.
 */
allowOutside: boolean, };

export type FolderDoc = { name: string, description: string, tags: Array<string>, headers: Array<Field>, auth: AuthDoc | null, scripts: Scripts, settings: SendSettings, };

export type FolderInfo = { 
/**
 * Đường dẫn đầy đủ của thứ vừa hỏi.
 */
path: string, exists: boolean, isWorkspace: boolean, 
/**
 * Có file khác bên trong. Vẫn tạo workspace được, ví dụ trong một repo code.
 */
hasFiles: boolean, 
/**
 * Workspace gần nhất chứa thư mục này.
 */
inside: string | null, };

export type FolderPath = { path: string, };

export type ForgetWorkspace = { id: string, 
/**
 * `false` là đưa lại vào danh sách.
 */
forgotten: boolean, };

/**
 * Một định dạng nhập được, và những gì người dùng chọn được khi nhập nó.
 */
export type FormatInfo = { id: string, name: string, options: Array<OptionSpec>, };

export type FormatText = { text: string, kind: ContentKind, 
/**
 * Phần thụt vào của mỗi cấp, ví dụ hai dấu cách.
 */
indent: string, };

/**
 * Một lần gửi, đủ để hiện một dòng trong lịch sử.
 */
export type HistoryEntry = { id: number, at: number, 
/**
 * ID của request đã lưu. `null` khi gửi từ tab chưa lưu.
 */
item: string | null, name: string, method: string, url: string, status: number | null, 
/**
 * Mili giây.
 */
elapsed: number | null, 
/**
 * Số byte của body sau khi giải nén.
 */
size: number | null, error: string | null, 
/**
 * `send` khi người dùng bấm gửi, `run` khi chạy cả collection.
 */
source: string, 
/**
 * Người dùng đã ghim, nên không bị dọn theo thời gian.
 */
kept: boolean, };

export type HistoryFilter = { 
/**
 * Tìm trong tên và URL, không phân biệt hoa thường.
 */
text?: string, method?: string, item?: string, 
/**
 * Chỉ lấy những dòng cũ hơn dòng này, để tải dần khi cuộn.
 */
before?: number, limit?: number, };

export type HistoryId = { id: number, };

export type HistorySettings = { enabled: boolean, saveResponses: boolean, 
/**
 * Số lần gửi được giữ, chưa tính những lần đã ghim.
 */
keep: number, };

export type HopResponse = { status: number, reason: string, version: string, headers: Array<Pair>, headerBytes: number, bodyBytes: number, body: BodyPreview, };

export type HopView = { method: string, url: string, version: string, headers: Array<Pair>, headerBytes: number, body: BodyPreview, 
/**
 * `null` khi lỗi xảy ra trước khi có response.
 */
response: HopResponse | null, timings: TimingsView, connection: ConnectionView | null, refusedCookies: Array<RefusedCookieView>, };

export type HttpChoice = "1.1" | "2" | "auto";

export type InsertTree = { tree: ItemTree, place: Spot, };

export type ItemId = { id: string, };

/**
 * Một phần tử cùng mọi thứ bên trong.
 */
export type ItemTree = { id: string, doc: Doc, children: Array<ItemTree>, };

export type ItemView = { id: string, kind: Kind, doc: Doc, 
/**
 * Gửi lại khi lưu, để biết file có bị sửa từ bên ngoài không.
 */
revision: string, path: string, 
/**
 * ID các cấp chứa phần tử, collection đứng đầu.
 */
ancestors: Array<string>, };

export type JsonValue = number | string | boolean | Array<JsonValue> | { [key in string]: JsonValue } | null;

export type KeepHistory = { id: number, kept: boolean, };

export type Kind = "collection" | "folder" | "request" | "environment";

export type KnownWorkspace = { id: string, path: string, name: string, openedAt: number, starred: boolean, archivedAt: number | null, presence: Presence, 
/**
 * Vì sao không đọc được `s1post.yaml`.
 */
problem: string | null, 
/**
 * Nhánh Git đang đứng, hoặc mã commit rút gọn khi không đứng ở nhánh nào.
 */
branch: string | null, look: Look | null, };

export type Language = "vi" | "en";

export type Level = "log" | "info" | "warn" | "error" | "debug";

/**
 * Những gì máy này giữ cho một workspace mà thư mục của nó không có.
 */
export type LocalData = { secrets: number, drafts: number, history: number, trash: number, };

/**
 * Giá trị riêng của máy này cho một biến.
 */
export type LocalValue = { name: string, 
/**
 * `null` khi là bí mật, hoặc khi script đã xóa biến.
 */
value: JsonValue | null, secret: boolean, removed: boolean, };

export type Look = { 
/**
 * Dạng `#rrggbb`. Trống là dùng màu của app.
 */
accent: string, tint: Tint, };

export type MoveItems = { ids: Array<string>, place: Spot, };

export type NameForFolder = { name: string, };

export type NodesParams = { ids: Array<string>, };

/**
 * Tham số của phương thức không cần tham số.
 */
export type Nothing = Record<symbol, never>;

export type OpenWorkspace = { path: string, };

export type OpenedHistory = { entry: HistoryEntry, 
/**
 * Request như lúc bấm gửi, còn nguyên `{{biến}}`.
 */
doc: RequestDoc, report: SendReport, };

/**
 * Một lựa chọn để giao diện vẽ ra mà không cần biết nó dùng làm gì. Tên hiện cho người dùng do giao
 * diện đặt theo `id`, vì giao diện có nhiều ngôn ngữ.
 */
export type OptionSpec = { id: string, } & ({ "type": "toggle", default: boolean, } | { "type": "number", default: number, max: number, } | { "type": "choice", default: string, values: Array<string>, } | { "type": "text", default: string, });

export type Origin = "environment" | "collection" | "globals";

export type Pair = { name: string, value: string, 
/**
 * Giao diện che giá trị này tới khi người dùng bấm xem.
 */
secret: boolean, };

/**
 * Một cấp chứa request, và những gì request được hưởng từ cấp đó.
 */
export type ParentLevel = { id: string, kind: Kind, name: string, headers: Array<Field>, auth: AuthDoc | null, scripts: Scripts, settings: SendSettings, };

/**
 * Một phần của body `multipart/form-data`.
 */
export type PartDoc = { name: string, type: PartKind, value: string, files: Array<string>, contentType: string, fileName: string, description: string, enabled: boolean, };

export type PartKind = "text" | "file";

export type PlaceWorkspace = { id: string, path: string, };

export type Presence = "ready" | "missing" | "broken" | "slow";

export type PreviewHeader = { name: string, value: string, secret: boolean, 
/**
 * App tự thêm, người dùng không gõ.
 */
auto: boolean, };

/**
 * Request sẽ được gửi, chưa chạy script.
 */
export type PreviewView = { method: string, url: string, headers: Array<PreviewHeader>, body: BodyPreview, warnings: Array<string>, 
/**
 * Vì sao request này chưa gửi được.
 */
error: string | null, };

export type ProxyMode = "system" | "custom" | "off";

export type ProxySettings = { mode: ProxyMode, 
/**
 * `http`, `socks4`, `socks4a`, `socks5` hoặc `socks5h`.
 */
kind: string, host: string, port: number, 
/**
 * Mật khẩu không nằm ở đây: nó được mã hóa và đặt bằng `settings.setSecret`.
 */
username: string, 
/**
 * Địa chỉ đi thẳng, không qua proxy.
 */
bypass: Array<string>, 
/**
 * Đi qua đường hầm `CONNECT` cả với `http://`.
 */
tunnel: boolean, };

export type PurgeItems = { ids: Array<string>, };

export type ReadResponse = { id: string, 
/**
 * Phần thụt vào của mỗi cấp. Có thì trả về bản đã làm đẹp, nếu đọc được nội dung.
 */
indent?: string, };

export type RefusedCookieView = { name: string, reason: string, };

export type RemovalPlan = { path: string, 
/**
 * Những thứ ở gốc do app tạo ra.
 */
entries: Array<string>, 
/**
 * File kèm theo, chỉ đi cùng khi xóa cả thư mục.
 */
companions: Array<string>, 
/**
 * Những thứ khác ở gốc. Có thì mặc định phải giữ lại.
 */
others: Array<string>, 
/**
 * Vì sao không được xóa cả thư mục, chỉ được xóa `entries`.
 */
onlyEntries: string | null, 
/**
 * Chính thư mục này là một repo Git, nên lịch sử commit cũng đi theo nó.
 */
hasHistory: boolean, 
/**
 * Số file chưa commit.
 */
changes: number | null, data: LocalData, 
/**
 * Máy này có thùng rác mà app dùng được.
 */
canTrash: boolean, };

export type RemoveDraft = { id: string, window?: string, };

export type RemoveHistory = { ids: Array<number>, };

export type RemoveItems = { ids: Array<string>, };

export type RemoveWorkspace = { id: string, 
/**
 * Xóa cả thư mục, hay chỉ những thứ do app tạo ra.
 */
whole: boolean, };

export type RemovedItems = { 
/**
 * ID trong thùng rác, để hoàn tác.
 */
trash: Array<string>, };

export type RenameItem = { id: string, name: string, };

/**
 * Một HTTP request như người dùng soạn, còn nguyên `{{biến}}`.
 */
export type RequestDoc = { name: string, 
/**
 * Markdown.
 */
description: string, tags: Array<string>, method: string, 
/**
 * Không gồm phần sau dấu `?`: phần đó nằm ở `params`.
 */
url: string, params: Array<Field>, 
/**
 * Giá trị cho các đoạn `:ten` trong URL.
 */
pathParams: Array<Field>, headers: Array<Field>, 
/**
 * `null` là lấy của folder hoặc collection chứa request.
 */
auth: AuthDoc | null, body: BodyDoc, 
/**
 * Các body khác đã đặt tên, để đổi qua lại khi thử nhiều trường hợp.
 */
savedBodies: Array<SavedBody>, scripts: Scripts, settings: SendSettings, examples: Array<ExampleDoc>, };

/**
 * Response nằm dưới request, hay nằm bên phải.
 */
export type RequestLayout = "rows" | "columns";

export type ResponseText = { 
/**
 * `null` khi nội dung không phải là chữ.
 */
text: string | null, kind: ContentKind, 
/**
 * `text` là bản đã làm đẹp.
 */
pretty: boolean, };

export type ResponseView = { status: number, reason: string, version: string, headers: Array<Pair>, trailers: Array<Pair>, 
/**
 * Loại nội dung, viết thường và không kèm tham số.
 */
mime: string, language: ContentKind, 
/**
 * Số byte của body sau khi giải nén.
 */
size: number, 
/**
 * Số byte thật sự đi qua mạng.
 */
headerBytes: number, bodyBytes: number, 
/**
 * Vì sao không giải nén được. Lúc đó body là byte thô.
 */
decodeError: string | null, };

export type RestoreItem = { id: string, 
/**
 * Bỏ trống là về chỗ cũ.
 */
place?: Spot, };

export type SaveDraft = { id: string, draft: JsonValue, window?: string, };

export type SaveItem = { id: string, doc: Doc, 
/**
 * Bản đang sửa. Bỏ trống là ghi đè dù file đã đổi.
 */
revision?: string, };

export type SaveResponse = { id: string, path: string, };

export type Saved = { revision: string, };

export type SavedBody = { name: string, body: BodyDoc, };

export type ScopeId = { scope: string, };

export type ScriptPhase = "beforeRequest" | "afterResponse";

export type ScriptProblem = { phase: ScriptPhase, owner: string, name: string, message: string, stack: string | null, };

export type Scripts = { beforeRequest: string, afterResponse: string, };

export type SendParams = { 
/**
 * Tên do giao diện đặt, để hủy được lần gửi này.
 */
send: string, request: Compose, };

export type SendReport = { 
/**
 * Tên của response trong bộ nhớ, dùng để đọc body.
 */
id: string, 
/**
 * Dòng lịch sử của lần gửi này. `null` khi lịch sử đang tắt.
 */
history: number | null, at: number, state: SendState, error: Failure | null, response: ResponseView | null, 
/**
 * Mọi lượt đi về, kể cả chuyển hướng và lượt hỏi đường để đăng nhập.
 */
hops: Array<HopView>, tests: Array<TestView>, scriptErrors: Array<ScriptProblem>, warnings: Array<string>, visualizer: VisualizerView | null, 
/**
 * Mili giây từ lúc gửi tới lúc nhận xong, không tính thời gian chạy script.
 */
elapsed: number, };

/**
 * Cách gửi. Mục nào `null` thì lấy của cấp cha, rồi tới cài đặt chung của app.
 */
export type SendSettings = { httpVersion: HttpChoice | null, verifyTls: boolean | null, followRedirects: boolean | null, maxRedirects: number | null, 
/**
 * Giữ method cũ thay vì đổi thành GET khi được chuyển hướng.
 */
keepMethod: boolean | null, 
/**
 * Vẫn gửi `Authorization` khi được chuyển sang máy chủ khác.
 */
keepAuthorization: boolean | null, sendReferer: boolean | null, encodeUrl: boolean | null, useCookies: boolean | null, 
/**
 * Gửi body cả với GET, HEAD và các method thường không có body.
 */
alwaysSendBody: boolean | null, 
/**
 * Chấp nhận response viết sai chuẩn HTTP.
 */
lenientParsing: boolean | null, serverCipherOrder: boolean | null, timeoutMs: number | null, 
/**
 * `TLSv1`, `TLSv1_1`, `TLSv1_2`, `TLSv1_3`.
 */
disabledTls: Array<string>, ciphers: Array<string>, 
/**
 * Tên viết thường của các header app không được tự thêm.
 */
hiddenHeaders: Array<string>, };

export type SendState = "answered" | "failed" | "notSent" | "skipped" | "cancelled";

export type SetLook = { 
/**
 * `null` là thôi đặt màu ở nơi đó.
 */
look: Look | null, 
/**
 * Ghi vào `s1post.yaml` cho mọi người cùng dùng. Màu riêng của máy này được bỏ đi để thấy ngay
 * màu chung.
 */
shared: boolean, };

export type SetSecret = { name: string, 
/**
 * `null` là xóa.
 */
value: string | null, };

export type SetSettings = { settings: AppSettings, };

export type SetState = { key: string, 
/**
 * Bỏ trống là xóa.
 */
value?: JsonValue, 
/**
 * Trạng thái của cả app thay vì của workspace đang mở.
 */
app?: boolean, };

export type SetValue = { scope: string, name: string, value: JsonValue, secret: boolean, };

/**
 * Chỗ đặt phần tử. Thiếu `index` là cuối danh sách, thiếu `parent` là cấp ngoài cùng.
 */
export type Spot = { parent?: string, index?: number, };

export type StarWorkspace = { id: string, starred: boolean, };

export type States = { app: { [key in string]: JsonValue }, 
/**
 * Trống khi chưa mở workspace nào.
 */
workspace: { [key in string]: JsonValue }, };

export type TakeItems = { 
/**
 * Thư mục của workspace kia.
 */
path: string, 
/**
 * Collection và môi trường muốn lấy.
 */
ids: Array<string>, };

export type TakenItems = { 
/**
 * ID các bản chép, để hoàn tác.
 */
ids: Array<string>, };

export type Template = "project" | "testing" | "playground";

export type TestState = "passed" | "failed" | "skipped";

export type TestView = { name: string, state: TestState, message: string | null, 
/**
 * Tên collection, folder hoặc request chứa script.
 */
owner: string, };

export type ThemeChoice = "system" | "light" | "dark";

/**
 * Mili giây của từng chặng. `null` khi chặng đó không xảy ra, ví dụ dùng lại kết nối.
 */
export type TimingsView = { startedAt: number, dns: number | null, tcp: number | null, tls: number | null, send: number, wait: number, download: number, total: number, };

/**
 * Nền ngả theo màu nhấn tới mức nào.
 */
export type Tint = "none" | "soft" | "strong";

export type TlsView = { version: string, cipher: string, alpn: string | null, verifyError: string | null, 
/**
 * Chứng chỉ của server đứng đầu.
 */
certificates: Array<CertificateView>, };

/**
 * Ai gây ra lượt gửi.
 */
export type TrafficSource = "request" | "login" | "script" | "nested";

/**
 * Một phần tử đang nằm trong thùng rác.
 */
export type TrashEntry = { id: string, removedAt: number, kind: string, name: string, };

/**
 * Một phần tử trong cây, chỉ gồm những gì sidebar cần hiện.
 */
export type TreeNode = { id: string, kind: Kind, name: string, parent: string | null, children: Array<string>, revision: string, 
/**
 * Chỉ có ở request.
 */
method: string | null, url: string | null, tags: Array<string>, status: string | null, color: string | null, examples: Array<ExampleNode>, 
/**
 * Vì sao không đọc được file. Phần tử hỏng vẫn hiện để người dùng sửa.
 */
problem: FileProblem | null, };

export type TreeView = { 
/**
 * ID theo thứ tự hiện trong sidebar.
 */
collections: Array<string>, environments: Array<string>, nodes: { [key in string]: TreeNode }, };

export type UpdateWorkspace = { 
/**
 * Bỏ trống là workspace đang mở.
 */
id?: string, name?: string, description?: string, 
/**
 * Chuỗi trống là không chọn sẵn môi trường nào.
 */
environment?: string, };

export type VariableDoc = { name: string, 
/**
 * Giá trị chung, nằm trong file. Giá trị riêng của máy này để ở nơi khác.
 */
value: JsonValue | null, description: string, 
/**
 * Giá trị của biến bí mật không bao giờ được ghi vào file.
 */
secret: boolean, enabled: boolean, };

export type VariableName = { scope: string, name: string, };

export type VisibleParams = { 
/**
 * Request, folder hoặc collection đang soạn.
 */
item?: string, environment?: string, };

/**
 * Một biến dùng được ở chỗ đang soạn.
 */
export type VisibleVariable = { name: string, 
/**
 * `null` khi là biến bí mật.
 */
value: JsonValue | null, secret: boolean, origin: Origin, 
/**
 * Scope chứa biến, và tên để hiện cho người dùng.
 */
scope: string, scopeName: string, 
/**
 * Có biến cùng tên ở nơi được ưu tiên hơn, nên biến này không được dùng.
 */
shadowed: boolean, };

export type VisualizerView = { template: string, data: JsonValue, options: JsonValue, };

export type WorkspaceDetails = { collections: number, environments: number, requests: number, 
/**
 * Số file chưa commit. `null` khi không nằm trong Git hoặc không hỏi được Git.
 */
changes: number | null, 
/**
 * Số byte của những file do app tạo ra.
 */
size: number, };

export type WorkspaceId = { id: string, };

export type WorkspaceInfo = { 
/**
 * Khóa trên máy này. Hai bản chép của một thư mục có khóa khác nhau.
 */
id: string, name: string, path: string, description: string, 
/**
 * Môi trường được chọn sẵn, nằm trong `s1post.yaml`.
 */
environment: string | null, 
/**
 * Màu nằm trong `s1post.yaml`, ai mở workspace cũng thấy.
 */
sharedLook: Look | null, 
/**
 * Màu chỉ dùng trên máy này, thắng màu chung.
 */
ownLook: Look | null, };

/** Tham số và kết quả của từng phương thức. */
export interface Api {
  'app.info': { params: Nothing; result: AppInfo };
  'console.clear': { params: Nothing; result: null };
  'console.list': { params: Nothing; result: Array<ConsoleEntry> };
  'draft.list': { params: Nothing; result: { [key in string]: JsonValue } };
  'draft.read': { params: DraftId; result: JsonValue | null };
  'draft.remove': { params: RemoveDraft; result: null };
  'draft.save': { params: SaveDraft; result: null };
  'history.clear': { params: Nothing; result: null };
  'history.keep': { params: KeepHistory; result: null };
  'history.list': { params: HistoryFilter; result: Array<HistoryEntry> };
  'history.open': { params: HistoryId; result: OpenedHistory };
  'history.remove': { params: RemoveHistory; result: null };
  'import.formats': { params: Nothing; result: Array<FormatInfo> };
  'item.create': { params: CreateItem; result: Created };
  'item.duplicate': { params: DuplicateItem; result: Created };
  'item.insert': { params: InsertTree; result: Created };
  'item.lineage': { params: ItemId; result: Array<ParentLevel> };
  'item.move': { params: MoveItems; result: null };
  'item.read': { params: ItemId; result: ItemView };
  'item.remove': { params: RemoveItems; result: RemovedItems };
  'item.rename': { params: RenameItem; result: Saved };
  'item.save': { params: SaveItem; result: Saved };
  'item.tree': { params: ItemId; result: ItemTree };
  'request.cancel': { params: CancelSend; result: boolean };
  'request.preview': { params: Compose; result: PreviewView };
  'request.send': { params: SendParams; result: SendReport };
  'response.save': { params: SaveResponse; result: null };
  'response.text': { params: ReadResponse; result: ResponseText };
  'settings.get': { params: Nothing; result: AppSettings };
  'settings.secrets': { params: Nothing; result: Array<string> };
  'settings.set': { params: SetSettings; result: null };
  'settings.setSecret': { params: SetSecret; result: null };
  'state.all': { params: Nothing; result: States };
  'state.set': { params: SetState; result: null };
  'text.format': { params: FormatText; result: string };
  'trash.empty': { params: Nothing; result: null };
  'trash.list': { params: Nothing; result: Array<TrashEntry> };
  'trash.purge': { params: PurgeItems; result: null };
  'trash.restore': { params: RestoreItem; result: Created };
  'variables.dynamic': { params: Nothing; result: Array<DynamicVariable> };
  'variables.forget': { params: VariableName; result: null };
  'variables.local': { params: ScopeId; result: Array<LocalValue> };
  'variables.reveal': { params: VariableName; result: string | null };
  'variables.set': { params: SetValue; result: null };
  'variables.visible': { params: VisibleParams; result: Array<VisibleVariable> };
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
  'workspace.setLook': { params: SetLook; result: WorkspaceInfo };
  'workspace.star': { params: StarWorkspace; result: null };
  'workspace.stopClone': { params: CloneJob; result: null };
  'workspace.suggest': { params: NameForFolder; result: string };
  'workspace.take': { params: TakeItems; result: TakenItems };
  'workspace.tree': { params: Nothing; result: TreeView };
  'workspace.update': { params: UpdateWorkspace; result: WorkspaceInfo };
}

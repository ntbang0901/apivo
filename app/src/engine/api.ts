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
moved: boolean, } | { "type": "trashChanged" } | { "type": "valuesChanged", scopes: Array<string>, } | { "type": "cookiesChanged" } | { "type": "settingsChanged" } | { "type": "historyAdded", entry: HistoryEntry, } | { "type": "historyChanged" } | { "type": "console", entries: Array<ConsoleEntry>, } | { "type": "resync" };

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
 * Số ngày giữ thứ đã xóa trong thùng rác, 0 là giữ mãi.
 */
trashDays: number, 
/**
 * Phím tắt người dùng đổi: tên lệnh sang tổ hợp phím. Chuỗi trống là tắt phím tắt đó.
 */
shortcuts: { [key in string]: string }, };

/**
 * Kiểu xác thực và các tham số của kiểu đó, đặt tên như Postman.
 */
export type AuthDoc = { 
/**
 * `none` là cố ý không xác thực. Muốn lấy của cấp cha thì để cả mục này trống.
 */
type: string, } & ({ [key in string]: number | string | boolean | Array<JsonValue> | { [key in string]: JsonValue } | null });

/**
 * Một chỗ người dùng điền trước khi tạo collection.
 */
export type Blank = { name: string, label: string, value: string, secret: boolean, };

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

export type CreateWorkspace = { path: string, name: string, };

export type Created = { id: string, };

export type CreatedItems = { ids: Array<string>, };

/**
 * Một phần tử của workspace.
 */
export type Doc = { "kind": "collection" } & CollectionDoc | { "kind": "folder" } & FolderDoc | { "kind": "request" } & RequestDoc | { "kind": "environment" } & EnvironmentDoc;

export type DuplicateItem = { id: string, name?: string, };

export type Duplicated = { id: string, 
/**
 * Những bí mật mà bản sao chưa có giá trị.
 */
secrets: Array<LeftVariables>, };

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

export type FolderInfo = { exists: boolean, isWorkspace: boolean, 
/**
 * Có file khác bên trong. Vẫn tạo workspace được, ví dụ trong một repo code.
 */
hasFiles: boolean, };

export type ForgetWorkspace = { id: string, };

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

export type InspectFolder = { path: string, };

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

export type Language = "vi" | "en";

/**
 * Các biến không đi theo, hoặc đi theo mà không có giá trị.
 */
export type LeftVariables = { 
/**
 * Tên collection hoặc environment chứa chúng.
 */
name: string, variables: Array<string>, };

export type Level = "log" | "info" | "warn" | "error" | "debug";

/**
 * Cho biết request này lấy nội dung từ một request khác.
 */
export type LinkDoc = { 
/**
 * ID của bản gốc.
 */
to: string, 
/**
 * Những phần viết riêng. Phần không có ở đây thì đọc từ bản gốc, và không nằm trong file này.
 */
own: Array<LinkPart>, };

export type LinkNode = { to: string, 
/**
 * Không còn thấy bản gốc trong workspace.
 */
lost: boolean, };

/**
 * Một phần của request theo bản gốc hoặc viết riêng được. Mỗi phần ứng với một mục người dùng
 * thấy trong khung soạn.
 */
export type LinkPart = "name" | "address" | "params" | "auth" | "headers" | "body" | "scripts" | "settings" | "docs" | "examples";

/**
 * Giá trị riêng của máy này cho một biến.
 */
export type LocalValue = { name: string, 
/**
 * `null` khi là bí mật, hoặc khi script đã xóa biến.
 */
value: JsonValue | null, secret: boolean, removed: boolean, };

export type MoveItems = { ids: Array<string>, place: Spot, };

export type Moved = { 
/**
 * Chỗ cũ của mọi phần tử đã đổi chỗ, để hoàn tác bằng `item.putBack`.
 */
undo: Array<Placed>, };

/**
 * Một environment có biến mà các phần tử sắp chuyển đang dùng.
 */
export type NeededEnvironment = { id: string, name: string, color: string, 
/**
 * Tên các biến được dùng tới.
 */
uses: Array<string>, 
/**
 * Tên các biến bí mật có giá trị trên máy này. Giá trị của chúng sẽ không đi theo.
 */
secrets: Array<string>, 
/**
 * Nơi nhận đã có environment này.
 */
exists: boolean, };

export type Needs = { environments: Array<NeededEnvironment>, secrets: Array<LeftVariables>, 
/**
 * Các biến được dùng tới nhưng nằm ở collection không chuyển theo.
 */
variables: Array<LeftVariables>, 
/**
 * Tên những phần tử còn chữ chưa lưu. Chữ đó không nằm trong file nên không đi theo.
 */
unsaved: Array<string>, };

export type NeedsOf = { ids: Array<string>, from?: string, to?: string, };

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

/**
 * Chỗ đứng cũ của một phần tử, để hoàn tác một lần chuyển hay sắp xếp.
 */
export type Placed = { id: string, parent: string | null, 
/**
 * `null` khi file không ghi thứ tự, nên phần tử đứng cuối.
 */
order: number | null, };

/**
 * Những chỗ đặt được phần tử trong một workspace: collection và folder.
 */
export type Places = { collections: Array<string>, nodes: { [key in string]: TreeNode }, };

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

export type PutBack = { places: Array<Placed>, };

export type ReadResponse = { id: string, 
/**
 * Phần thụt vào của mỗi cấp. Có thì trả về bản đã làm đẹp, nếu đọc được nội dung.
 */
indent?: string, };

export type ReadTrash = { id: string, 
/**
 * Phần tử nằm trong đó.
 */
item: string, };

/**
 * Một workspace đã từng mở trên máy này.
 */
export type RecentWorkspace = { id: string, path: string, name: string, openedAt: number, };

export type RefusedCookieView = { name: string, reason: string, };

export type Relink = { id: string, 
/**
 * Request sẽ làm bản gốc.
 */
to: string, };

export type RemoveDraft = { id: string, };

export type RemoveHistory = { ids: Array<number>, };

export type RemoveItems = { ids: Array<string>, };

export type RemovedItems = { 
/**
 * ID trong thùng rác, để hoàn tác.
 */
trash: Array<string>, 
/**
 * Số bản liên kết ở nơi khác đã được tách ra thành request riêng.
 */
detached: number, };

export type RenameItem = { id: string, name: string, };

/**
 * Một HTTP request như người dùng soạn, còn nguyên `{{biến}}`.
 */
export type RequestDoc = { name: string, 
/**
 * Có thì nội dung ở đây đã được ghép từ bản gốc.
 */
link?: LinkDoc | null, 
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
place?: Spot, 
/**
 * Tạo một collection tên này ở nơi nhận rồi đặt vào đó, thay cho `place`.
 */
newCollection?: string, 
/**
 * Thư mục của workspace nhận. Bỏ trống là workspace cũ.
 */
workspace?: string, };

export type Restored = { id: string, 
/**
 * ID của cấp trực tiếp chứa nó.
 */
parent: string | null, 
/**
 * ID của workspace đang chứa nó.
 */
workspace: string, 
/**
 * Tên các biến bí mật có giá trị không đi theo sang workspace khác.
 */
left: Array<string>, };

export type SaveDraft = { id: string, draft: JsonValue, };

export type SaveItem = { id: string, doc: Doc, 
/**
 * Bản đang sửa. Bỏ trống là ghi đè dù file đã đổi.
 */
revision?: string, };

export type SaveResponse = { id: string, path: string, };

export type SaveTemplate = { 
/**
 * Collection sẽ thành mẫu.
 */
item: string, name: string, about: string, };

export type Saved = { revision: string, };

export type SavedBody = { name: string, body: BodyDoc, };

export type SavedTemplate = { id: string, 
/**
 * Tên những chỗ đã được bỏ trống vì trông như bí mật.
 */
blanked: Array<string>, };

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

export type States = { app: { [key in string]: JsonValue }, 
/**
 * Trống khi chưa mở workspace nào.
 */
workspace: { [key in string]: JsonValue }, };

export type TemplateId = { id: string, };

export type TemplateInfo = { id: string, name: string, about: string, 
/**
 * Do người dùng lưu, nên xóa được.
 */
mine: boolean, 
/**
 * Số request bên trong.
 */
requests: number, 
/**
 * Vì sao không dùng được mẫu này.
 */
problem: string | null, };

export type TemplateView = { name: string, about: string, ask: Array<Blank>, tree: ItemTree, };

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

export type TlsView = { version: string, cipher: string, alpn: string | null, verifyError: string | null, 
/**
 * Chứng chỉ của server đứng đầu.
 */
certificates: Array<CertificateView>, };

/**
 * Ai gây ra lượt gửi.
 */
export type TrafficSource = "request" | "login" | "script" | "nested";

export type Transfer = { ids: Array<string>, 
/**
 * Thư mục của workspace đang chứa chúng. Bỏ trống là workspace đang mở.
 */
from?: string, 
/**
 * Thư mục của workspace nhận. Bỏ trống là workspace đang mở.
 */
to?: string, place: Spot, 
/**
 * Tạo collection mang tên này ở nơi nhận rồi đặt vào đó, thay cho `place`.
 */
newCollection?: string, 
/**
 * Environment chép theo. Cái nào nơi nhận đã có thì để nguyên cái của nơi nhận.
 */
environments: Array<string>, };

export type Transferred = { 
/**
 * ID ở nơi nhận, cùng thứ tự với `ids` đã gửi.
 */
ids: Array<string>, 
/**
 * Mọi thứ đã thêm vào nơi nhận, gồm cả environment.
 */
created: Array<string>, 
/**
 * ID trong thùng rác của những gì đã rời workspace cũ.
 */
trash: Array<string>, 
/**
 * Số bản liên kết ở lại, đã được tách ra thành request riêng.
 */
detached: number, secrets: Array<LeftVariables>, };

/**
 * Những gì nằm trong một thứ đã xóa, để xem trước khi đưa về.
 */
export type TrashContent = { 
/**
 * ID của phần tử ngoài cùng.
 */
root: string, nodes: Array<TreeNode>, };

export type TrashId = { id: string, };

/**
 * Một thứ đã xóa.
 */
export type TrashItem = { id: string, kind: Kind, name: string, 
/**
 * Chỉ có ở request.
 */
method: string | null, removedAt: number, 
/**
 * Lúc tự xóa hẳn. `null` khi được giữ mãi.
 */
expiresAt: number | null, 
/**
 * Số phần tử nằm bên trong.
 */
inside: number, 
/**
 * Tên các cấp từng chứa nó, collection đứng đầu.
 */
trail: Array<string>, 
/**
 * ID của cấp trực tiếp chứa nó.
 */
parent: string | null, workspace: string, workspaceName: string, 
/**
 * `null` khi không còn thấy thư mục của workspace đó.
 */
workspacePath: string | null, };

/**
 * Một phần tử trong cây, chỉ gồm những gì sidebar cần hiện.
 */
export type TreeNode = { id: string, kind: Kind, name: string, parent: string | null, children: Array<string>, revision: string, 
/**
 * Chỉ có ở request.
 */
method: string | null, url: string | null, tags: Array<string>, status: string | null, color: string | null, examples: Array<ExampleNode>, 
/**
 * Bản gốc mà request này theo.
 */
link?: LinkNode | null, 
/**
 * Vì sao không đọc được file. Phần tử hỏng vẫn hiện để người dùng sửa.
 */
problem: FileProblem | null, };

export type TreeView = { 
/**
 * ID theo thứ tự hiện trong sidebar.
 */
collections: Array<string>, environments: Array<string>, nodes: { [key in string]: TreeNode }, };

export type UndoTransfer = { from?: string, to?: string, created: Array<string>, trash: Array<string>, };

export type UpdateWorkspace = { name: string, description: string, };

export type UseTemplate = { id: string, 
/**
 * Tên của collection mới.
 */
name: string, 
/**
 * Giá trị cho các biến mà mẫu hỏi.
 */
values: { [key in string]: string }, };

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

export type WorkspaceAt = { 
/**
 * Thư mục của workspace.
 */
path: string, };

export type WorkspaceInfo = { id: string, name: string, path: string, description: string, };

/** Tham số và kết quả của từng phương thức. */
export interface Api {
  'app.info': { params: Nothing; result: AppInfo };
  'console.clear': { params: Nothing; result: null };
  'console.list': { params: Nothing; result: Array<ConsoleEntry> };
  'draft.list': { params: Nothing; result: { [key in string]: JsonValue } };
  'draft.remove': { params: RemoveDraft; result: null };
  'draft.save': { params: SaveDraft; result: null };
  'history.clear': { params: Nothing; result: null };
  'history.keep': { params: KeepHistory; result: null };
  'history.list': { params: HistoryFilter; result: Array<HistoryEntry> };
  'history.open': { params: HistoryId; result: OpenedHistory };
  'history.remove': { params: RemoveHistory; result: null };
  'import.formats': { params: Nothing; result: Array<FormatInfo> };
  'item.copyTo': { params: Transfer; result: Transferred };
  'item.create': { params: CreateItem; result: Created };
  'item.duplicate': { params: DuplicateItem; result: Duplicated };
  'item.insert': { params: InsertTree; result: Created };
  'item.lineage': { params: ItemId; result: Array<ParentLevel> };
  'item.link': { params: MoveItems; result: CreatedItems };
  'item.move': { params: MoveItems; result: Moved };
  'item.moveTo': { params: Transfer; result: Transferred };
  'item.needs': { params: NeedsOf; result: Needs };
  'item.places': { params: WorkspaceAt; result: Places };
  'item.putBack': { params: PutBack; result: null };
  'item.read': { params: ItemId; result: ItemView };
  'item.relink': { params: Relink; result: null };
  'item.remove': { params: RemoveItems; result: RemovedItems };
  'item.rename': { params: RenameItem; result: Saved };
  'item.save': { params: SaveItem; result: Saved };
  'item.tree': { params: ItemId; result: ItemTree };
  'item.undoTransfer': { params: UndoTransfer; result: null };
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
  'template.list': { params: Nothing; result: Array<TemplateInfo> };
  'template.read': { params: TemplateId; result: TemplateView };
  'template.remove': { params: TemplateId; result: null };
  'template.save': { params: SaveTemplate; result: SavedTemplate };
  'template.use': { params: UseTemplate; result: Created };
  'text.format': { params: FormatText; result: string };
  'trash.list': { params: Nothing; result: Array<TrashItem> };
  'trash.peek': { params: TrashId; result: TrashContent };
  'trash.purge': { params: PurgeItems; result: null };
  'trash.read': { params: ReadTrash; result: Doc };
  'trash.restore': { params: RestoreItem; result: Restored };
  'variables.dynamic': { params: Nothing; result: Array<DynamicVariable> };
  'variables.forget': { params: VariableName; result: null };
  'variables.local': { params: ScopeId; result: Array<LocalValue> };
  'variables.reveal': { params: VariableName; result: string | null };
  'variables.set': { params: SetValue; result: null };
  'variables.visible': { params: VisibleParams; result: Array<VisibleVariable> };
  'workspace.close': { params: Nothing; result: null };
  'workspace.create': { params: CreateWorkspace; result: WorkspaceInfo };
  'workspace.forget': { params: ForgetWorkspace; result: null };
  'workspace.info': { params: Nothing; result: WorkspaceInfo };
  'workspace.inspect': { params: InspectFolder; result: FolderInfo };
  'workspace.nodes': { params: NodesParams; result: Array<TreeNode> };
  'workspace.open': { params: OpenWorkspace; result: WorkspaceInfo };
  'workspace.recent': { params: Nothing; result: Array<RecentWorkspace> };
  'workspace.reload': { params: Nothing; result: null };
  'workspace.tree': { params: Nothing; result: TreeView };
  'workspace.update': { params: UpdateWorkspace; result: WorkspaceInfo };
}

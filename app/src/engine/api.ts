// Sinh tự động từ crates/service. Đừng sửa tay: chạy `pnpm bindings`.

export type Absorb = { 
/**
 * Thư mục của workspace nhận.
 */
to: string, collections: boolean, environments: boolean, datasets: boolean, history: boolean, drafts: boolean, };

export type Absorbed = { receipt: Receipt, 
/**
 * Biến toàn cục trùng tên khác giá trị: workspace nhận giữ giá trị của nó.
 */
keptGlobals: Array<string>, 
/**
 * File như vậy cùng chỗ khác nội dung: workspace nhận giữ bản của nó.
 */
keptFiles: Array<string>, };

/**
 * Người đang đăng nhập vào một server.
 */
export type Account = { id: string, login: string, name: string, };

export type AddKeystore = { name: string, config: Config, credentials?: { [key in string]: string }, remember?: boolean, };

export type AddRemote = { url: string, };

export type AddVaultItem = { name: string, 
/**
 * Thiếu là để trống, điền sau.
 */
value?: string, note?: string, domains?: Array<string>, };

/**
 * Kết quả của một lần thêm nhiều cookie, đủ để hoàn tác.
 */
export type AddedCookies = { added: Array<CookieSlot>, 
/**
 * Bản cũ của những cookie bị ghi đè.
 */
replaced: Array<CookieView>, skipped: Array<SkippedLine>, };

export type AddedKeystore = { id: string, };

export type AddedVaultItem = { id: string, };

export type AddressText = { text: string, };

export type AdoptHistory = { 
/**
 * ID của bản nháp.
 */
from: string, 
/**
 * ID của request vừa lưu.
 */
to: string, };

export type AdoptScratch = { path: string, name: string, };

/**
 * Báo cho ai khi monitor hỏng.
 */
export type AlertDoc = { 
/**
 * Thông báo của hệ điều hành.
 */
system: boolean, to: Array<string>, 
/**
 * Báo sau bao nhiêu lượt hỏng liền nhau.
 */
after: number, 
/**
 * Nhiều nhất bao nhiêu lần cho một đợt hỏng.
 */
most: number, recovered: boolean, 
/**
 * Báo trước khi chứng chỉ hết hạn bao nhiêu ngày.
 */
certificateDays: number, };

export type AllowHost = { 
/**
 * Tên mục trong két.
 */
name: string, host: string, };

export type AllowRemoval = { 
/**
 * `true` là đúng đã xóa, xóa cả trên server. `false` là lấy lại.
 */
allow: boolean, };

export type AllowScripts = { id: string, 
/**
 * Đúng chữ những script người dùng vừa đọc.
 */
sources: Array<string>, };

export type AllowVault = { id: string, 
/**
 * Đúng những mục được chép, thay cho lần cho phép trước.
 */
names: Array<string>, };

export type AnswerAsk = { id: number, answer: AskAnswer, };

export type AnswerKeystore = { id: string, 
/**
 * Mã MFA, mật khẩu, token hoặc Secret ID mới.
 */
value: string, };

export type AnswerWith = "mine" | "theirs" | "picked" | "merged" | "both";

export type Answered = { 
/**
 * Đưa lại cho `sync.undoAnswer`.
 */
undo: string, 
/**
 * Phần tử vừa tạo khi giữ cả hai.
 */
added: string | null, };

export type Answering = { question: string, take: AnswerWith, 
/**
 * Khóa của những chỗ lấy của bản kia, khi `take` là `picked`.
 */
other?: Array<string>, 
/**
 * YAML người dùng tự ghép, khi `take` là `merged`.
 */
text?: string, 
/**
 * Chữ mà người dùng bắt đầu ghép từ đó. File đổi thêm trong lúc họ ghép thì phần đổi được giữ.
 */
from?: string, };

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
moved: boolean, } | { "type": "trashChanged" } | { "type": "mockStateChanged", id: string, } | { "type": "monitorsChanged" } | { "type": "monitorRan", monitor: string, point: MonitorPoint, } | { "type": "draftChanged", id: string, 
/**
 * Cửa sổ vừa ghi, để nó khỏi nghe lại chính mình.
 */
window: string | null, } | { "type": "workspaceChanged" } | { "type": "workspacesChanged" } | { "type": "workspaceMoved", path: string, } | { "type": "workspaceLost" } | { "type": "workspaceRemoved" } | { "type": "sending", send: string, 
/**
 * `máy:cổng` đang mở kết nối tới. `null` là đã nối được và đợi server trả lời.
 */
connecting: string | null, } | { "type": "readingStore", send: string, store: string, done: boolean, } | { "type": "receiving", send: string, 
/**
 * Tên của response trong bộ nhớ.
 */
id: string, 
/**
 * Tăng khi server được hỏi lại, ví dụ Digest: phần đã đọc trước đó bỏ đi.
 */
turn: number, status: number, bytes: number, 
/**
 * Số sự kiện SSE đã trọn.
 */
events: number, 
/**
 * Đã nhận xong, lần gửi chỉ còn chạy script sau response.
 */
done: boolean, } | { "type": "cloneProgress", job: string, stage: CloneStage, 
/**
 * Phần trăm của chặng này.
 */
percent: number, } | { "type": "valuesChanged", scopes: Array<string>, } | { "type": "cookiesChanged" } | { "type": "tokensChanged" } | { "type": "loginChanged", login: LoginView, } | { "type": "envFilesChanged" } | { "type": "settingsChanged" } | { "type": "historyAdded", entry: HistoryEntry, } | { "type": "historyChanged" } | { "type": "console", entries: Array<ConsoleEntry>, } | { "type": "vaultChanged" } | { "type": "keystoreSignIn", view: KeystoreSignInView, } | { "type": "asked", ask: Ask, } | { "type": "askClosed", id: number, } | { "type": "runStarted", entry: RunEntry, } | { "type": "runProgress", run: number, rows: Array<RunRow>, counts: RunCounts, 
/**
 * Mili giây từ lúc bắt đầu.
 */
elapsed: number, 
/**
 * Request đang chạy, là vị trí trong danh sách request của lần chạy.
 */
now: number | null, } | { "type": "runEnded", entry: RunEntry, } | { "type": "runsChanged" } | { "type": "dataProgress", job: string, source: string, done: number, total: number, } | { "type": "dataReady", dataset: string, source: string, } | { "type": "queryProgress", job: string, rows: number, done: boolean, trouble: DatasetTrouble | null, } | { "type": "dataFilesChanged" } | { "type": "liveChanged", log: string, 
/**
 * Số tin đã vào từ lần xóa gần nhất, kể cả những tin đã bị bỏ.
 */
total: number, 
/**
 * Số thứ tự của tin mới nhất, 0 khi đang trống.
 */
last: number, dropped: number, } | { "type": "scanChanged" } | { "type": "scanProgress", job: string, 
/**
 * Số workspace đã quét xong.
 */
done: number, total: number, 
/**
 * ID của workspace đang quét.
 */
workspace: string, } | { "type": "mocksChanged" } | { "type": "scenarioRenamed", mock: string, from: string, to: string, } | { "type": "mockCalls", run: number, 
/**
 * Trống khi quá nhiều dòng cùng lúc: giao diện đọc lại từ nhật ký.
 */
rows: Array<CallRecord>, counts: MockCounts, } | { "type": "socketChanged", session: string, state: SocketState, retry: SocketRetry | null, closed: SocketClosed | null, heartbeat: SocketHeartbeat, step: number, } | { "type": "remotesChanged" } | { "type": "syncChanged", state: LinkState, } | { "type": "resync" };

export type AppInfo = { version: string, 
/**
 * `macos`, `windows` hoặc `linux`.
 */
platform: string, dataDir: string, 
/**
 * Thư mục gợi ý để tạo workspace mới.
 */
workspacesDir: string, 
/**
 * Nơi app ghi lại những lần nó hỏng.
 */
logFile: string, };

/**
 * Cài đặt của cả app. Mục nào thiếu trong bản đã lưu thì lấy giá trị mặc định.
 */
export type AppSettings = { 
/**
 * Theo máy thì dùng `day_theme` và `night_theme`, còn lại luôn dùng `fixed_theme`.
 */
theme: ThemeChoice, 
/**
 * ID theme dùng khi không theo máy. Trống hay không có trong bản đang chạy thì giao diện lấy
 * theme mặc định cùng sáng tối với `theme`, và giữ nguyên chữ ở đây.
 */
fixedTheme: string, dayTheme: string, nightTheme: string, language: Language, 
/**
 * Cỡ của cả giao diện, tính bằng phần trăm.
 */
zoom: number, requestLayout: RequestLayout, 
/**
 * Bảng biến hiện một cột giá trị, hay hai cột Initial và Current.
 */
variableColumns: VariableColumns, 
/**
 * Hiện tên method hoặc biểu tượng cạnh tên tab.
 */
tabIcons: boolean, 
/**
 * Hết chỗ thì xếp tab thành nhiều hàng thay vì cuộn ngang.
 */
wrapTabs: boolean, 
/**
 * Bấm một lần vào request chỉ mở tạm; tab đó bị thay khi mở request khác mà chưa sửa gì.
 */
previewTabs: boolean, 
/**
 * Hỏi khi đóng tab còn thay đổi chưa lưu. Tắt thì giữ thay đổi đó làm bản nháp.
 */
confirmClose: boolean, autoSave: boolean, editor: EditorSettings, 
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
sendNoCache: boolean, response: ResponseSettings, 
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
tlsKeyLog: string, 
/**
 * Rời ô địa chỉ của request gRPC thì tự hỏi server danh sách method.
 */
grpcReflection: boolean, history: HistorySettings, runs: RunSettings, monitors: MonitorSettings, datasets: DatasetSettings, changes: ChangeSettings, mocks: MockSettings, vault: VaultSettings, 
/**
 * Số ngày giữ thứ đã xóa trong thùng rác, 0 là giữ mãi.
 */
trashDays: number, 
/**
 * Phím tắt người dùng đổi: tên lệnh sang tổ hợp phím. Chuỗi trống là tắt phím tắt đó.
 */
shortcuts: { [key in string]: string }, 
/**
 * Tắt hết phím tắt của app. Menu và bảng lệnh vẫn dùng được.
 */
shortcutsOn: boolean, 
/**
 * Cách nghe tin từ server đồng bộ.
 */
syncListen: SyncListen, 
/**
 * Tự hỏi nơi phát hành xem có bản mới không. Chỉ hỏi, không tự tải.
 */
checkUpdates: boolean, intro: IntroSettings, };

export type ApplyImport = { id: string, choices: Array<FileChoice>, };

export type ArchiveWorkspace = { id: string, archived: boolean, };

export type Ask = { id: number, 
/**
 * Lần chạy collection đang đứng đợi. `null` khi là một lần gửi.
 */
run: number | null, about: AskAbout, };

export type AskAbout = { "type": "questions", request: string, questions: Array<Asked>, } | { "type": "signIn", 
/**
 * ID của kết nối.
 */
store: string, storeName: string, 
/**
 * Mục đang cần.
 */
item: string, step: Step, } | { "type": "unlock", 
/**
 * Mục đang cần.
 */
name: string, } | { "type": "script", 
/**
 * Tên collection, hoặc tên request khi nó không nằm trong collection nào.
 */
owner: string, 
/**
 * Request không nằm trong collection nào.
 */
single: boolean, 
/**
 * Tên collection, folder hoặc request chứa script.
 */
place: string, 
/**
 * Cả script, để người dùng đọc rồi mới quyết.
 */
source: string, phase: ScriptPhase, 
/**
 * Request đang chạy.
 */
request: string, action: VaultAction, 
/**
 * Mục đang cần đứng đầu, rồi tới những mục khác mà script này nhắc tới.
 */
names: Array<string>, 
/**
 * Nơi này đã được luôn cho phép, nhưng lúc đó chưa có script này.
 */
changed: boolean, } | { "type": "cookies", owner: string, single: boolean, place: string, source: string, phase: ScriptPhase, request: string, host: string, changed: boolean, };

export type AskAnswer = "once" | "always" | "deny" | { "filled": { [key in string]: string } };

export type Asked = { name: string, 
/**
 * Giá trị điền sẵn.
 */
default: string | null, 
/**
 * Chỉ chọn một trong số này. Trống là gõ gì cũng được.
 */
options: Array<string>, 
/**
 * Không hiện chữ đang gõ và không nhớ cho lần sau.
 */
masked: boolean, };

/**
 * Kiểu xác thực và các tham số của kiểu đó, đặt tên như Postman.
 */
export type AuthDoc = { 
/**
 * `none` là cố ý không xác thực. Muốn lấy của cấp cha thì để cả mục này trống.
 */
type: string, } & ({ [key in string]: number | string | boolean | Array<JsonValue> | { [key in string]: JsonValue } | null });

/**
 * Khóa AWS lấy từ đâu.
 */
export type AwsKeySource = { "source": "profile", profile: string, } | { "source": "typed", accessKeyId: string, };

/**
 * Không kèm khóa nào.
 */
export type AwsProfileView = { name: string, region: string | null, 
/**
 * Phải đăng nhập trên trình duyệt mới có khóa.
 */
needsLogin: boolean, 
/**
 * Vì sao profile này không dùng được.
 */
problem: string | null, };

/**
 * AWS Secrets Manager và Parameter Store.
 */
export type AwsStore = { region: string, keys: AwsKeySource, 
/**
 * ARN hoặc số sê-ri của thiết bị MFA.
 */
mfaSerial: string, roleArn: string, 
/**
 * Thay cho địa chỉ của AWS, ví dụ LocalStack hay VPC endpoint.
 */
endpoint: string, };

export type BackgroundStatus = { 
/**
 * Hệ điều hành này và bản app này chạy nền được.
 */
supported: boolean, on: boolean, 
/**
 * Hệ điều hành đã thật sự gọi trong vài phút gần đây.
 */
running: boolean, 
/**
 * File đã cài.
 */
file: string | null, 
/**
 * Điều người dùng cần biết hay cần làm thêm.
 */
note: string | null, };

/**
 * Một mục trong két bị chặn lại vì máy nhận không có trong danh sách được phép của nó.
 */
export type BarredView = { 
/**
 * Tên mục trong két.
 */
name: string, 
/**
 * Kèm cổng khi khác cổng mặc định.
 */
host: string, 
/**
 * Server chuyển hướng sang máy đó, chứ không phải request được gửi thẳng tới.
 */
redirected: boolean, };

export type BaseAddress = { 
/**
 * Địa chỉ, hoặc tên biến ở đầu địa chỉ.
 */
name: string, count: number, };

export type BeginLogin = { 
/**
 * Tên do giao diện đặt, để theo dõi và hủy.
 */
login: string, 
/**
 * Request cần token. Chỉ phần xác thực, chỗ đứng và môi trường của nó được dùng.
 */
request: Compose, 
/**
 * Ngôn ngữ của trang hiện trên trình duyệt sau khi đăng nhập.
 */
language?: string, };

/**
 * Một chỗ người dùng điền trước khi tạo collection.
 */
export type Blank = { name: string, label: string, value: string, secret: boolean, };

/**
 * Một chỗ khác nhau trong body.
 */
export type BodyDifference = { kind: DifferenceKind, 
/**
 * JSONPath. Trống khi so theo dòng.
 */
path: string, 
/**
 * Cùng chỗ đó ở mọi phần tử của mảng.
 */
pattern: string, left: string | null, right: string | null, 
/**
 * Dòng trong hai bản chữ, tính từ 1.
 */
leftLine: number | null, rightLine: number | null, };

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
text: string | null, 
/**
 * `text` sau khi che. `null` khi không có gì phải che.
 */
masked: string | null, bytes: number, 
/**
 * `text` chỉ là phần đầu.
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
 * Workspace đang ở nhánh Git khác lần đồng bộ trước.
 */
export type BranchNote = { current: string, previous: string, };

export type BranchView = { name: string, current: boolean, 
/**
 * Chỉ có ở remote, máy này chưa có nhánh tương ứng.
 */
remote: boolean, };

/**
 * Những biến đã chép sang collection mới, để hoàn tác thì bỏ lại đúng chúng.
 */
export type Brought = { scope: string, names: Array<string>, };

export type BrowseKeystore = { id: string, 
/**
 * Chỗ đang xem, trống là gốc.
 */
at: string, after?: string, query?: string, };

export type BuiltPage = { 
/**
 * Tên để xin qua cửa blob.
 */
name: string, };

export type CallDetail = { request: Message, response: Message, candidates: Array<Candidate>, notes: Array<string>, };

export type CallFilter = { 
/**
 * Một đoạn chữ trong đường dẫn.
 */
path?: string, method?: string, 
/**
 * `call` hoặc `system`.
 */
kind?: string, 
/**
 * Chữ số đầu của status, ví dụ 4 là mọi status 4xx, 0 là không trả lời.
 */
status?: number, since: number | null, until: number | null, 
/**
 * Tên một header của request, và đoạn chữ trong giá trị của nó.
 */
header?: string, headerValue?: string, };

export type CallKind = "call" | "system" | "script" | "state";

export type CallPage = { 
/**
 * Mới nhất đứng trước, không kèm phần chi tiết.
 */
rows: Array<CallRecord>, 
/**
 * Còn dòng cũ hơn.
 */
more: boolean, };

export type CallRecord = { seq: number, 
/**
 * Mili giây từ 1970.
 */
at: number, kind: CallKind, method: string, 
/**
 * Kèm phần sau dấu `?`.
 */
path: string, 
/**
 * 0 khi không trả lời.
 */
status: number, elapsedMs: number, example: ExampleRef | null, scenario: string, 
/**
 * Lỗi giả đã áp.
 */
fault: string | null, 
/**
 * Một câu nói vì sao kết quả như vậy.
 */
note: string | null, score: number | null, 
/**
 * Bỏ trống khi lời gọi tới dồn dập quá mức ghi kịp.
 */
detail: CallDetail | null, 
/**
 * Số thứ tự của lời gọi mà dòng `script` hay `state` này thuộc về.
 */
call: number | null, };

export type CallView = { call: CallRecord, 
/**
 * Có giá trị bị che, và mock còn chạy nên vẫn xem được.
 */
hides: boolean, 
/**
 * Lời gọi dựng lại thành request để gửi từ app. Header bị che đã được bỏ.
 */
request: RequestDoc, mock: string, };

export type Calls = { run: number, filter: CallFilter, 
/**
 * Chỉ các lời gọi cũ hơn số này.
 */
before: number | null, limit?: number, };

export type CancelDatasetJob = { job: string, };

export type CancelSearch = { search: string, };

export type CancelSend = { send: string, };

/**
 * Ví dụ đã được xét cho một lời gọi.
 */
export type Candidate = { request: string, example: string, 
/**
 * Tên request và tên ví dụ.
 */
name: string, 
/**
 * Bỏ trống ở nhật ký ghi từ trước.
 */
method: string, path: string, 
/**
 * `null` khi bị loại.
 */
score: number | null, 
/**
 * Vì sao bị loại hoặc khác lời gọi ở đâu.
 */
why: Array<string>, };

export type CertificateProblem = "selfSigned" | "expired" | "notYetValid" | "expiresSoon" | "wrongHost";

export type CertificateView = { subject: string, issuer: string, serial: string, 
/**
 * Mili giây từ 1970.
 */
validFrom: number, validTo: number, altNames: Array<string>, sha256: string, 
/**
 * Tính theo lúc nhận response.
 */
problems: Array<CertificateProblem>, };

export type ChangeAction = "added" | "changed" | "removed" | "moved" | "conflict";

export type ChangeKeystore = { id: string, name?: string, config?: Config, 
/**
 * Chỉ những khóa được thay. Chữ trống là bỏ khóa đó.
 */
credentials?: { [key in string]: string }, remember?: boolean, };

/**
 * Lịch sử thay đổi mà app tự giữ trên máy.
 */
export type ChangeSettings = { 
/**
 * Số bản giữ cho mỗi phần tử, 0 là không giới hạn.
 */
keep: number, 
/**
 * Số ngày giữ, 0 là giữ mãi.
 */
days: number, };

export type ChangeVaultItem = { id: string, name?: string, note?: string, domains?: Array<string>, enabled?: boolean, };

export type ChangedKeystore = { 
/**
 * Khóa đăng nhập cũ đã bị bỏ vì kết nối trỏ sang nơi khác.
 */
cleared: boolean, };

export type ChangedRequest = { id: string, 
/**
 * Rỗng khi request đã xóa và không còn trong thùng rác.
 */
name: string, method: string, 
/**
 * Tên collection, rồi tới các folder.
 */
path: Array<string>, };

/**
 * Vì sao chọn bộ mã này.
 */
export type CharsetSource = "chosen" | "header" | "mark" | "content" | "default";

export type CheckDatasetSql = { id: string, doc?: DatasetDoc, sql: string, environment?: string, };

/**
 * Một dòng của bảng kiểm tra: xem gì, so thế nào, mong đợi gì.
 *
 * `check` và `is` là chữ chứ không phải enum, nên dòng do bản app mới hơn ghi vẫn đọc được và được
 * giữ nguyên.
 */
export type CheckDoc = { 
/**
 * `status`, `time`, `size`, `header`, `cookie`, `body`, `json`, `xpath`, `css`, `schema`
 * hoặc `example`.
 */
check: string, 
/**
 * Tên header hay cookie, JSONPath, XPath, bộ chọn CSS, hoặc tên ví dụ.
 */
path: string, is: string, 
/**
 * Giá trị mong đợi, nhận `{{biến}}`. Khoảng viết `200..299`.
 */
value: JsonValue | null, 
/**
 * Tên test do người dùng đặt. Trống thì app tự đặt.
 */
name: string, enabled: boolean, };

export type CheckFile = { path: string, text: string, };

export type CheckKind = "gone" | "environment" | "data" | "mock" | "question" | "vaultMissing" | "vaultLocked" | "keystore" | "script" | "login" | "variable" | "careful" | "proxy";

export type CheckLine = { 
/**
 * Tên test mà dòng này sinh ra.
 */
title: string, 
/**
 * Vì sao dòng này chưa chạy được.
 */
problem: string | null, 
/**
 * Bằng `TestView.row` của kết quả mà dòng này cho ra.
 */
key: string, };

export type CheckMonitor = { 
/**
 * Monitor đã lưu.
 */
id?: string, 
/**
 * Hoặc monitor đang soạn, chưa lưu.
 */
doc?: MonitorDoc, };

export type CheckParams = { items: Array<ScanItem>, };

export type CheckProblem = { kind: CheckKind, text: string, 
/**
 * Tên những thứ được nhắc tới trong `text`.
 */
names: Array<string>, 
/**
 * ID phần tử cần mở ra để sửa. Thứ không còn nữa thì không có.
 */
item: string | null, 
/**
 * Lượt chạy theo giờ sẽ không gửi gì.
 */
blocks: boolean, };

export type CheckedOut = { path: string, 
/**
 * Đã về đủ. Mạng đứt giữa chừng thì phần còn lại về khi workspace được mở.
 */
complete: boolean, };

export type Checkout = { server: string, workspace: string, 
/**
 * Thư mục mới để tải về.
 */
path: string, };

export type ChooseOptions = { id: string, file: string, options: Record<string, JsonValue>, };

/**
 * Phần tử đang có trong workspace mà bản nhập có thể thay.
 */
export type Clash = { id: string, name: string, };

export type ClearMockState = { mock: string, };

export type ClientAuthView = { 
/**
 * Chứng chỉ đã gửi. `null` khi app không có cái nào khớp địa chỉ.
 */
certificate: CertificateView | null, };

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

export type CloseDataset = { result: string, };

export type CloseTerminal = { id: string, 
/**
 * Đóng cả khi có lệnh đang chạy.
 */
force?: boolean, };

/**
 * Địa chỉ khai bằng dòng `// @endpoint`.
 */
export type CodeEndpoint = { 
/**
 * Đường dẫn tính từ thư mục của mock.
 */
file: string, line: number, method: string, path: string, };

/**
 * Chỗ code đang hỏng.
 */
export type CodeProblem = { scenario: string, message: string, 
/**
 * `file:dòng:cột`, đường dẫn tính từ thư mục của mock.
 */
at: string | null, 
/**
 * Bản chạy được trước đó vẫn đang trả lời.
 */
stale: boolean, };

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
headers: Array<Field>, auth: AuthDoc | null, scripts: Scripts, 
/**
 * Áp cho mọi request bên trong.
 */
checks: Array<CheckDoc>, variables: Array<VariableDoc>, settings: SendSettings, 
/**
 * ID các environment nên dùng với collection này. Cái đầu tiên tự bật khi mở collection.
 */
environments: Array<string>, 
/**
 * Các cách chạy đã đặt tên, để cả đội và dòng lệnh dùng lại.
 */
runs: Array<RunConfig>, grpc: GroupGrpc, };

export type CollectionPoint = { 
/**
 * Collection hoặc folder.
 */
id: string, reference: string, };

export type ColumnKind = "text" | "number" | "boolean";

export type CommandLineInfo = { state: CommandState, 
/**
 * Nơi lệnh đang nằm, hoặc sẽ được đặt vào.
 */
path: string, 
/**
 * Lối tắt đang trỏ tới đâu, khi nó không trỏ tới bản app này.
 */
target: string | null, 
/**
 * Terminal có tìm lệnh ở chỗ này.
 */
reachable: boolean, 
/**
 * Lệnh cần chạy một lần để terminal tìm lệnh ở chỗ này.
 */
fix: string | null, };

export type CommandState = "absent" | "ready" | "stale" | "foreign";

/**
 * Một lệnh do người dùng gõ, có chỗ `{name}`.
 */
export type CommandStore = { line: string, 
/**
 * Lệnh in JSON thì lấy trường này. Trống là lấy cả chữ in ra.
 */
field: string, };

export type Commit = { id: string, 
/**
 * Mili giây từ 1970.
 */
at: number, author: string, title: string, };

export type CommitChanges = { message: string, keys: Array<string>, };

export type Committed = { 
/**
 * Mã commit rút gọn.
 */
id: string, 
/**
 * Số mục đã vào commit, kể cả những mục phải đi cùng mục được chọn.
 */
items: number, };

export type Companion = { name: string, 
/**
 * Upper case. `None` for a gRPC request, as nothing says which method only reads.
 */
method: string | null, };

export type Compare = { mine: Doc, theirs: Doc, 
/**
 * Hiện cả giá trị bí mật gõ thẳng vào request.
 */
reveal: boolean, };

export type CompareAnswers = { left: CompareSide, right: CompareSide, rules?: CompareRules, 
/**
 * Trả về cả hai bản chữ để đặt cạnh nhau.
 */
texts?: boolean, };

/**
 * So một response với ví dụ lỏng hay chặt tới đâu.
 */
export type CompareRules = { 
/**
 * Những chỗ không so: `$.items[*].id` trong body, `header:X-Plan`, hoặc `status`.
 */
ignored: Array<string>, 
/**
 * Mảng đổi thứ tự thì vẫn là giống nhau.
 */
anyOrder: boolean, 
/**
 * Phần tử của mảng được ghép theo trường này. Trống thì ghép theo độ giống nhau.
 */
key: string, 
/**
 * Khóa của object đổi thứ tự cũng là khác nhau.
 */
keyOrder: boolean, };

export type CompareRuns = { run: number, 
/**
 * Trống là lần gần nhất trước đó chạy cùng những thứ này.
 */
other?: number, };

/**
 * Một trong hai bên đem đi so.
 */
export type CompareSide = { "type": "report", id: string, response: ResponseView, } | { "type": "history", id: number, } | { "type": "example", example: ExampleDoc, };

export type Compared = { 
/**
 * Dạng YAML như trong file.
 */
mine: string, theirs: string, 
/**
 * Có giá trị đang bị che.
 */
hidden: boolean, };

export type ComparedAnswers = { 
/**
 * Tổng số chỗ khác nhau, trừ những chỗ bỏ qua.
 */
count: number, 
/**
 * `[trái, phải]` khi hai mã trạng thái khác nhau.
 */
status: [number, number] | null, headers: Array<HeaderDifference>, form: ComparedForm, 
/**
 * Số chỗ khác trong body. `changes` chỉ giữ một phần khi có quá nhiều.
 */
bodyCount: number, changes: Array<BodyDifference>, 
/**
 * `null` khi không xin, không phải chữ, hoặc quá dài để hiện.
 */
texts: ComparedTexts | null, 
/**
 * Số byte của hai body.
 */
sizes: [number, number], 
/**
 * Có chỗ bị che nên không biết có khác hay không.
 */
masked: boolean, 
/**
 * Những dòng bỏ qua mà không hiểu được.
 */
unread: Array<string>, 
/**
 * Vì sao phải so theo dòng dù cả hai là JSON.
 */
problem: string | null, };

export type ComparedForm = "json" | "text" | "bytes" | "missing" | "cut";

export type ComparedTexts = { left: string, right: string, 
/**
 * Những đoạn dòng không so, tính cả hai đầu.
 */
leftSkipped: Array<[number, number]>, rightSkipped: Array<[number, number]>, 
/**
 * Khóa hay phần tử của bản phải đã xếp lại theo bản trái.
 */
rearranged: boolean, };

/**
 * Nối rồi thì sẽ ra sao.
 */
export type Comparison = { here: number, there: number, 
/**
 * Có ở cả hai bên và giống hệt.
 */
same: number, 
/**
 * Có ở cả hai bên mà khác: nối xong sẽ được hỏi.
 */
differ: number, };

/**
 * Request HTTP đang soạn.
 */
export type Compose = { doc: RequestDoc, 
/**
 * Mục đã lưu mà tài liệu là bản đang sửa.
 */
item?: string, 
/**
 * Folder hoặc collection mà mục chưa lưu nằm trong đó.
 */
parent?: string, environment?: string, 
/**
 * ID của bản nháp khi mục chưa lưu, để lịch sử biết các lần gửi nào là của cùng một tab.
 */
draft?: string, 
/**
 * Giá trị gõ thử cho biến chưa khai báo ở đâu. Chỉ dùng cho lần gửi này, không ghi lại.
 */
trials?: { [key in string]: string }, 
/**
 * Câu trả lời cho các biến dạng `{{?Mã OTP}}`. Không ghi lại.
 */
answers?: { [key in string]: string }, };

export type Config = { "kind": "hashiCorp" } & HashiCorp | { "kind": "aws" } & AwsStore | { "kind": "onePassword" } & OnePassword | { "kind": "command" } & CommandStore;

export type ConflictField = { 
/**
 * Khóa trong file, như `url` hay `headers`.
 */
part: string, base: string, mine: string, theirs: string, };

export type ConflictSide = "mine" | "theirs";

export type ConflictsLeft = { 
/**
 * Số chỗ còn chờ giải quyết.
 */
left: number, };

export type ConnectSocket = { 
/**
 * Tên do giao diện đặt.
 */
session: string, doc: Doc, place: Place, };

export type ConnectionView = { local: string | null, remote: string | null, reused: boolean, proxy: string | null, tls: TlsView | null, 
/**
 * Tên mock đã trả lời thay cho máy chủ trong URL.
 */
mock: string | null, };

export type ConsoleBody = { "type": "log", level: Level, values: Array<JsonValue>, 
/**
 * `values` sau khi che bí mật. `null` khi không có gì phải che.
 */
masked: Array<JsonValue> | null, } | { "type": "warning", text: string, } | { "type": "query", dataset: string, source: string | null, sql: string, 
/**
 * `null` khi câu hỏng.
 */
rows: number | null, 
/**
 * Mili giây.
 */
elapsed: number, error: string | null, } | { "type": "keystore", 
/**
 * Tên kết nối.
 */
store: string, 
/**
 * Mục trong két đang cần.
 */
item: string | null, what: string, status: number | null, 
/**
 * Mili giây.
 */
elapsed: number, error: string | null, } | { "type": "scriptError", problem: ScriptProblem, } | { "type": "testFailed", test: TestView, } | { "type": "traffic", source: TrafficSource, hops: Array<HopView>, error: Failure | null, };

export type ConsoleEntry = { id: number, at: number, 
/**
 * Lần gửi hoặc lần chạy sinh ra dòng này.
 */
send: string, item: string | null, name: string | null, body: ConsoleBody, };

/**
 * Cách hiện một nội dung.
 */
export type ContentKind = "json" | "xml" | "html" | "javascript" | "css" | "yaml" | "graphql" | "csv" | "msgpack" | "events" | "text" | "image" | "audio" | "video" | "pdf" | "binary";

export type CookieDraft = { name: string, value: string, 
/**
 * Không có dấu chấm ở đầu.
 */
domain: string, 
/**
 * Chỉ gửi cho đúng tên miền này, không gửi cho tên miền con.
 */
hostOnly: boolean, path: string, 
/**
 * Mili giây từ 1970. `null` là cookie của phiên.
 */
expires: number | null, secure: boolean, httpOnly: boolean, 
/**
 * `strict`, `lax` hoặc `none`.
 */
sameSite: string | null, };

/**
 * Ô mà lỗi nằm trong đó.
 */
export type CookieField = "name" | "value" | "domain" | "path" | "expires" | "text";

export type CookieFile = { path: string, };

/**
 * Một máy mà script của một nơi được đọc cookie không cần hỏi.
 */
export type CookieGrantView = { owner: string, name: string, host: string, at: number, };

export type CookieProblem = { field: CookieField, message: string, };

/**
 * Kho cookie phân biệt các cookie bằng đúng ba thứ này.
 */
export type CookieSlot = { name: string, domain: string, path: string, };

export type CookieView = { created: number, name: string, value: string, 
/**
 * Không có dấu chấm ở đầu.
 */
domain: string, 
/**
 * Chỉ gửi cho đúng tên miền này, không gửi cho tên miền con.
 */
hostOnly: boolean, path: string, 
/**
 * Mili giây từ 1970. `null` là cookie của phiên.
 */
expires: number | null, secure: boolean, httpOnly: boolean, 
/**
 * `strict`, `lax` hoặc `none`.
 */
sameSite: string | null, };

export type CreateItem = { doc: Doc, place: Spot, };

export type CreateWorkspace = { path: string, name: string, 
/**
 * Bỏ trống là workspace trống.
 */
template?: Template, };

export type Created = { id: string, };

export type CreatedItems = { ids: Array<string>, };

export type CsvOptions = { 
/**
 * Một ký tự, hoặc `\t`.
 */
delimiter?: string, encoding?: string, 
/**
 * `false` khi dòng đầu đã là dữ liệu.
 */
header?: boolean, };

/**
 * Chỗ không chuyển được, hoặc người dùng phải tự làm nốt.
 */
export type CurlNote = { 
/**
 * Ví dụ `lệnh 2`. Trống khi chỉ có một lệnh.
 */
place: string, text: string, };

export type CurrentPassword = { current: string, };

export type CustomPattern = { id: string, name: string, 
/**
 * Phần bí mật là nhóm trong ngoặc đầu tiên, không có nhóm thì là cả chỗ khớp.
 */
regex: string, enabled: boolean, };

/**
 * Vì sao phần thân không trọn.
 */
export type CutBy = "stopped" | "broken" | "timeout" | "tooLarge";

export type CutView = { by: CutBy, reason: string, };

/**
 * Một file dữ liệu đã chép sang workspace nhận. Bản gốc ở lại khu nháp, như khi xóa một dataset.
 */
export type DataCopy = { from: string, 
/**
 * Tính từ thư mục của workspace nhận.
 */
to: string, };

export type DataFileKind = "csv" | "json" | "sheet";

export type DatasetAnswer = { result: string, columns: Array<DatasetColumn>, 
/**
 * Số dòng đã có.
 */
rows: number, done: boolean, page: Array<TableRow>, elapsedMs: number, };

export type DatasetBroken = { id: string, 
/**
 * Vì sao nguồn đầu tiên bị hỏng không đọc được.
 */
message: string, };

export type DatasetColumn = { name: string, 
/**
 * Để hiện: `integer`, `number`, `text`, `boolean`, `json`, hoặc kiểu của CSDL.
 */
kind: string, };

/**
 * Bộ dữ liệu truy vấn được bằng SQL: nguồn là bảng, view là câu hỏi đã lưu.
 */
export type DatasetDoc = { name: string, description: string, sources: Array<SourceDoc>, views: Array<ViewDoc>, };

export type DatasetExported = { rows: number, };

export type DatasetFormat = "csv" | "json" | "ndjson" | "sql";

export type DatasetGenerated = { name: string, 
/**
 * Chữ, `{{$randomFullName}}` và các biến động khác, `{{$row}}` là số thứ tự dòng.
 */
value: string, };

/**
 * Phần đầu của file và cách đọc đoán được, để người dùng xem và sửa trước khi thêm.
 */
export type DatasetLook = { kind: DataFileKind, 
/**
 * Đủ cả những gì app tự đoán.
 */
options: ReadOptions, sheets: Array<string>, columns: Array<DatasetColumn>, rows: unknown[][], 
/**
 * Số dòng lệch ô trong phần đã xem.
 */
ragged: number, size: number, };

export type DatasetPart = { id: string, name: string, kind: PartOf, };

/**
 * Cùng hình dạng với `response.table`, thêm kiểu cột và việc kết quả bị cắt.
 */
export type DatasetRowPage = { columns: Array<string>, kinds: Array<string>, rows: number, found: number, page: Array<TableRow>, 
/**
 * Câu còn dòng nữa nhưng màn hình chỉ giữ `rows` dòng.
 */
truncated: boolean, };

export type DatasetSampled = { id: string, };

export type DatasetSettings = { 
/**
 * Tổng cỡ nhiều nhất của các bản đệm file dữ liệu, tính bằng GB.
 */
cacheGb: number, };

export type DatasetShape = { sources: Array<SourceShape>, };

export type DatasetSql = { sql: string, };

export type DatasetTaken = { 
/**
 * Đường dẫn để ghi vào dataset.
 */
path: string, };

export type DatasetText = { text: string, revision: string, };

export type DatasetTextSaved = { revision: string, };

/**
 * Vì sao một câu hay một nguồn không dùng được, kèm chỗ sai trong câu.
 */
export type DatasetTrouble = { kind: TroubleKind, message: string, 
/**
 * Số ký tự từ đầu câu.
 */
at?: number, };

export type DatasetUsage = { 
/**
 * Tên các view đang đọc nguồn này.
 */
views: Array<string>, 
/**
 * Các cách chạy đã lưu lấy dữ liệu từ đúng phần này, dạng `collection / cách chạy`.
 */
runs: Array<string>, };

export type DatasetWhat = { view: string, } | { sql: string, 
/**
 * Hỏi thẳng CSDL của nguồn này.
 */
source?: string, };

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
 * Đủ để người khác tìm ra lỗi trên máy này, và dán được ở nơi công khai.
 */
export type Diagnostics = { version: string, system: string, 
/**
 * Chỉ có trên Linux.
 */
desktop: string | null, log: string, };

export type DifferenceKind = "added" | "removed" | "changed" | "order";

export type DiscardChanges = { keys: Array<string>, };

export type DiscardedChanges = { 
/**
 * Số bản đã vào thùng rác.
 */
trashed: number, };

export type DisconnectSocket = { session: string, 
/**
 * Mã đóng, mặc định 1000.
 */
code?: number, reason?: string, 
/**
 * Bỏ luôn phiên và các tin của nó.
 */
forget?: boolean, };

export type Discover = { request: Compose, 
/**
 * Địa chỉ gốc của nhà cung cấp, hoặc cả địa chỉ `.well-known`. Được chứa biến.
 */
address: string, };

/**
 * Một phần tử của workspace.
 */
export type Doc = { "kind": "collection" } & CollectionDoc | { "kind": "folder" } & FolderDoc | { "kind": "request" } & RequestDoc | { "kind": "environment" } & EnvironmentDoc | { "kind": "dataset" } & DatasetDoc | { "kind": "websocket" } & WebSocketDoc | { "kind": "grpc" } & GrpcDoc | { "kind": "mock" } & MockDoc;

export type DoneNote = { file: string, place: string, text: string, 
/**
 * Phần tử được nhắc tới, khi biết chắc là cái nào.
 */
item: string | null, 
/**
 * The variable of `item` this is about, under the name it has now.
 */
variable: string | null, };

/**
 * File `.env` sau khi người dùng đã xem và sửa.
 */
export type DotenvChoice = { 
/**
 * Tên environment mới, dùng khi không có `into`.
 */
name: string, into?: string, variables: Array<EnvValue>, watch: boolean, };

export type DraftId = { id: string, };

export type DuplicateItem = { id: string, name?: string, 
/**
 * Những bản đang sửa: bản sao lấy đúng chữ người dùng đang thấy thay cho chữ trong file.
 */
drafts?: Array<EditedDoc>, };

export type Duplicated = { id: string, 
/**
 * Những bí mật mà bản sao chưa có giá trị.
 */
secrets: Array<LeftVariables>, };

/**
 * Biến có sẵn, mỗi lần dùng là một giá trị mới, ví dụ `$guid`.
 */
export type DynamicVariable = { name: string, about: string, };

/**
 * Bản đang sửa của một phần tử, dùng thay cho bản trong file.
 */
export type EditedDoc = { id: string, doc: Doc, 
/**
 * Chỗ sẽ lưu, khi phần tử chưa có file.
 */
parent?: string, };

export type EditorSettings = { 
/**
 * Trống là font chữ đều nét đi kèm app.
 */
fontFamily: string, fontSize: number, indent: number, useTabs: boolean, wordWrap: boolean, lineNumbers: boolean, closeBrackets: boolean, closeQuotes: boolean, 
/**
 * Gợi ý tên biến và hàm khi gõ `{{`.
 */
variableSuggestions: boolean, vim: boolean, };

export type EnableMonitor = { id: string, on: boolean, };

export type EncodeText = { kind: PayloadKind, text: string, };

/**
 * Một địa chỉ mà mock trả lời được, hoặc sẽ trả lời được khi có ví dụ.
 */
export type EndpointView = { request: string, name: string, method: string, path: string, examples: Array<ExampleView>, };

/**
 * Một dòng khác giữa lần đọc trước và file bây giờ.
 */
export type EnvChange = { name: string, kind: EnvChangeKind, secret: boolean, 
/**
 * `null` khi là bí mật, hoặc khi không có giá trị ở phía đó.
 */
before: string | null, after: string | null, };

export type EnvChangeKind = "added" | "changed" | "removed";

export type EnvFileState = "same" | "changed" | "missing";

export type EnvFileUpdated = { 
/**
 * Dùng với `import.undo`.
 */
id: string, changes: number, };

/**
 * Một biến lấy từ file `.env`, giá trị ở lại trên máy này.
 */
export type EnvValue = { name: string, value: string, secret: boolean, };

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
 * Môi trường thật, dễ làm hỏng dữ liệu: app nhắc bằng màu ở quanh nút Gửi.
 */
careful: boolean, 
/**
 * Hỏi lại trước khi gửi request có thể đổi dữ liệu.
 */
confirmChanges: boolean, 
/**
 * ID environment mà environment này lấy biến từ đó trước khi thêm biến của mình.
 */
extends: string | null, variables: Array<VariableDoc>, };

export type EnvironmentId = { environment: string, };

export type ErrorCode = "notFound" | "conflict" | "invalid" | "refused" | "noWorkspace" | "locked" | "vaultLocked" | "keystoreSignIn" | "internal";

export type EventKind = { name: string, count: number, };

export type EventPage = { 
/**
 * Các loại có trong response, theo thứ tự xuất hiện.
 */
kinds: Array<EventKind>, total: number, 
/**
 * Số sự kiện còn lại sau khi lọc.
 */
found: number, page: Array<StreamEvent>, };

/**
 * Một cặp request và response đã lưu làm ví dụ.
 */
export type ExampleDoc = { id: string, name: string, request: ExampleRequest | null, response: ExampleResponse, 
/**
 * Mỗi lần gửi lại thì so với ví dụ này. Một request chỉ có một mốc, có dư thì tính cái đứng trước.
 */
baseline: boolean, rules: CompareRules, };

export type ExampleNode = { id: string, name: string, status: number, 
/**
 * Được so với response sau mỗi lần gửi.
 */
baseline: boolean, };

/**
 * Ví dụ đã được dùng để trả lời.
 */
export type ExampleRef = { request: string, example: string, name: string, };

export type ExampleRequest = { method: string, url: string, params: Array<Field>, pathParams: Array<Field>, headers: Array<Field>, body: BodyDoc, };

export type ExampleResponse = { 
/**
 * 0 khi người dùng chưa ghi mã trạng thái.
 */
status: number, reason: string, headers: Array<Field>, body: string, 
/**
 * `body` là base64 vì nội dung không phải là chữ.
 */
base64: boolean, 
/**
 * Chỉ giữ phần đầu của body vì quá dài.
 */
cut: boolean, 
/**
 * `json`, `xml`, `html`, `text`. Trống là tự đoán theo header.
 */
language: string, };

export type ExampleView = { id: string, name: string, status: number, };

export type ExportCookies = { path: string, 
/**
 * Trống là mọi tên miền.
 */
domain?: string, };

export type ExportDataset = { result: string, path: string, format: DatasetFormat, };

export type ExportFile = { name: string, size: number, };

/**
 * Một định dạng ghi ra được, và những gì người dùng chọn được khi ghi.
 */
export type ExportFormat = { id: string, options: Array<OptionSpec>, };

/**
 * Một thứ không đi theo file, hoặc đi theo cách khác.
 */
export type ExportNote = { item: string, 
/**
 * Đường đi tới phần tử, ví dụ `Cửa hàng / Đơn / Tạo đơn`.
 */
name: string, note: OmissionNote, };

export type ExportPlan = { files: Array<ExportFile>, 
/**
 * Tên gợi ý cho file sẽ lưu: chính file đó, hoặc file ZIP chứa mọi file.
 */
fileName: string, zipName: string, 
/**
 * Luôn là một file ZIP, không ghi ra thư mục được.
 */
archive: boolean, 
/**
 * Chỉ có một file chữ, nên sao chép được.
 */
isText: boolean, 
/**
 * Các biến bí mật có giá trị trên máy này, theo nơi chứa chúng.
 */
secrets: Array<SecretsOf>, 
/**
 * Số biến có giá trị riêng khác giá trị chung.
 */
localValues: number, 
/**
 * Mật khẩu và token viết thẳng, sẽ nằm trong file.
 */
plain: Array<PlainSecret>, 
/**
 * Workspace đang chặn: còn chỗ viết thẳng thì chưa xuất.
 */
blocked: boolean, omissions: Array<ExportNote>, 
/**
 * Tên những phần tử còn chữ chưa lưu. File xuất lấy bản đã lưu.
 */
unsaved: Array<string>, };

export type ExportRun = { run: number, format: RunFormat, path: string, };

export type ExportVault = { path: string, 
/**
 * Thiếu là ghi ra file đọc được, chỉ khi `plain`.
 */
password?: string, plain?: boolean, 
/**
 * Thiếu là mọi mục.
 */
ids?: Array<string>, };

export type ExportedVault = { count: number, 
/**
 * Số mục lấy từ kho ngoài nên không nằm trong file.
 */
linked: number, };

export type Failure = { kind: FailureKind, 
/**
 * Mã kiểu Node, ví dụ `ECONNREFUSED`.
 */
code: string, message: string, 
/**
 * Người dùng nên thử gì.
 */
hint: string | null, barred: BarredView | null, 
/**
 * Kho ngoài không đưa được giá trị.
 */
keystore: KeystoreFailure | null, };

/**
 * Loại lỗi, để giao diện biết nên đưa ra nút nào.
 */
export type FailureKind = "dns" | "connect" | "certificate" | "notTls" | "tls" | "clientCertificate" | "proxy" | "timeout" | "redirects" | "protocol" | "closed" | "bodyTooLarge" | "headersTooLarge" | "url" | "header" | "invalid" | "outsideFile" | "file" | "certificateFile" | "loginNeeded" | "token" | "vaultHost" | "vaultLocked" | "keystore" | "keystoreSignIn" | "unanswered" | "other";

/**
 * Cách kết thúc kết nối thay vì trả lời đủ.
 */
export type FaultEnd = "close" | "hang" | "cut";

/**
 * Một dòng trong bảng: param, header hoặc trường của form.
 */
export type Field = { name: string, 
/**
 * `null` là chỉ có tên, như `?debug` không có dấu `=`.
 */
value: string | null, description: string, enabled: boolean, };

/**
 * Một thứ đã đổi: phần tử của workspace, hoặc một file khác trong thư mục của nó.
 */
export type FileChange = { 
/**
 * ID của phần tử, hoặc đường dẫn với file không phải phần tử.
 */
key: string, item: string | null, kind: Kind | null, name: string, method: string | null, 
/**
 * Tên collection và folder chứa nó.
 */
trail: Array<string>, action: ChangeAction, 
/**
 * File do app ghi ra, được chọn sẵn để commit.
 */
own: boolean, 
/**
 * Tính từ thư mục workspace. Nhiều hơn một khi đổi tên hay chuyển chỗ.
 */
paths: Array<string>, parts: Array<PartChange>, 
/**
 * Một trong hai bản hỏng nên không so theo nghĩa được.
 */
broken: boolean, 
/**
 * Bản đang có hỏng, commit nó là đưa file hỏng cho cả nhóm.
 */
unreadable: boolean, };

/**
 * Nhập gì từ một file, và đặt vào đâu. File không có mặt trong danh sách thì không được nhập.
 */
export type FileChoice = { file: string, 
/**
 * Theo thứ tự collection trong bản kế hoạch.
 */
collections: Array<Take>, environments: Array<Take>, requests: boolean, globals: TakeGlobals, 
/**
 * Collection hay folder chứa những gì được nhập. Collection đặt vào đây thành một folder.
 */
place?: string, 
/**
 * Tên collection mới để chứa request lẻ, khi không chọn chỗ có sẵn.
 */
group?: string, dotenv?: DotenvChoice, };

export type FileOf = { id: string, };

export type FilePath = { path: string, };

export type FileProblem = { message: string, line: number | null, column: number | null, path: string, };

export type FileSettings = { 
/**
 * Cho request gửi cả file nằm ngoài thư mục workspace. Tắt theo mặc định, vì collection của
 * người khác có thể gửi file riêng của bạn đi.
 */
allowOutside: boolean, };

export type FileText = { path: string, text: string, 
/**
 * Đưa lại khi lưu, để không ghi đè lên bản mà chỗ khác vừa sửa.
 */
revision: string, };

export type Filter = { language: FilterLanguage, text: string, };

export type FilterLanguage = "jsonpath" | "jq";

export type FindData = { app: OtherApp, 
/**
 * `false` chỉ hỏi sẽ đọc những đâu, chưa đọc gì.
 */
look: boolean, };

export type Finding = { 
/**
 * Tính từ thư mục workspace, dùng `/`.
 */
path: string, line: number | null, column: number | null, code: FindingCode, 
/**
 * Câu cho người dùng.
 */
message: string, fix: Fix | null, };

export type FindingCode = "broken" | "conflictMarkers" | "unknownKey" | "duplicateId" | "missingReference" | "badFileName" | "duplicateVariable" | "syncCopy" | "secretInFile";

/**
 * Cách app tự sửa được.
 */
export type Fix = { "type": "newId" } | { "type": "rename", to: string, } | { "type": "dropKey", key: string, };

export type FixProblem = { path: string, fix: Fix, };

export type FolderDoc = { name: string, description: string, tags: Array<string>, headers: Array<Field>, auth: AuthDoc | null, scripts: Scripts, 
/**
 * Như `CollectionDoc::checks`.
 */
checks: Array<CheckDoc>, settings: SendSettings, grpc: GroupGrpc, };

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

export type ForRequest = { request: string, };

export type ForgetValues = { 
/**
 * Thiếu là mọi kho.
 */
id?: string, };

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

export type FoundCollection = { name: string, clash: Clash | null, outline: Array<OutlineNode>, 
/**
 * Số phần tử không gửi kèm vì collection quá lớn.
 */
more: number, };

export type FoundData = { 
/**
 * Những nơi được tìm, viết gọn bằng `~` để người dùng đọc.
 */
searched: Array<string>, places: Array<FoundPlace>, };

export type FoundEnvironment = { name: string, clash: Clash | null, variables: Array<FoundVariable>, };

export type FoundGlobal = { name: string, 
/**
 * Workspace đã có biến toàn cục cùng tên.
 */
exists: boolean, };

export type FoundPlace = { 
/**
 * Đường dẫn để nhập: một thư mục, hoặc file đại diện cho thư mục đó.
 */
path: string, shown: string, requests: number | null, 
/**
 * Mili giây từ 1970.
 */
modified: number | null, };

export type FoundVariable = { name: string, 
/**
 * Chỉ có ở file `.env`, vì chỉ ở đó người dùng sửa được giá trị trước khi nhập.
 */
value: string | null, secret: boolean, };

export type FromCall = { run: number, seq: number, };

export type FromResponse = { id: string, status: number, 
/**
 * Mili giây lần gửi đó mất.
 */
elapsed: number, 
/**
 * Header `Content-Type` của response, trống khi không có.
 */
contentType: string, };

/**
 * Việc mà request cần nhưng thư viện không làm được, nên code sinh ra chạy khác request.
 */
export type Gap = "redirects" | "alwaysRedirects" | "timeout" | "insecure" | "http2" | "pickFile" | "formFiles" | "partDetails" | "textPartType" | "method" | "headerLetters" | "emptyHeader" | "browserHeader" | "bodyOfGet";

export type GenerateData = { columns: Array<DatasetGenerated>, rows: number, 
/**
 * Cùng số này thì ra cùng dữ liệu; bỏ trống thì mỗi lần một khác.
 */
seed?: number, 
/**
 * Tên file ghi vào `datasets/files`, không ghi đè file đang có. Đuôi file chọn dạng.
 */
name?: string, 
/**
 * Đường dẫn đầy đủ của file ghi ra ngoài workspace, thay cho `name`. Thiếu cả hai là chỉ xem
 * trước.
 */
to?: string, 
/**
 * ID để hủy giữa chừng bằng `dataset.cancel`.
 */
job?: string, };

export type GeneratedData = { seed: number, rows: number, 
/**
 * Vài dòng đầu.
 */
preview: unknown[][], path: string | null, };

export type GitConflict = { key: string, path: string, name: string, kind: Kind | null, 
/**
 * Những trường hai bên sửa khác nhau.
 */
fields: Array<ConflictField>, 
/**
 * Bên đã xóa, khi bên kia còn sửa.
 */
deleted: ConflictSide | null, 
/**
 * Không so theo trường được: phải chọn cả bản hoặc sửa tay.
 */
whole: boolean, hidden: boolean, };

export type GitFacts = { "state": "outside" } | { "state": "unknown" } | { "state": "new" } | { "state": "tracked", created: Commit, changed: Commit, commits: number, };

export type GitIdentity = { name: string, email: string, };

export type GitJob = { 
/**
 * Tên do nơi gọi đặt, để dừng được bằng `git.stop`.
 */
job: string, };

export type GitOperation = "merge" | "rebase" | "cherryPick" | "revert";

export type GitState = "missing" | "none" | "ready";

export type GitStatus = { state: GitState, 
/**
 * `null` khi đang đứng ở một commit, không ở nhánh nào.
 */
branch: string | null, 
/**
 * Commit đang đứng, rút gọn. `null` khi repo chưa có commit.
 */
head: string | null, upstream: string | null, ahead: number, behind: number, 
/**
 * Ghép hay rebase đang dở.
 */
operation: GitOperation | null, changes: Array<FileChange>, 
/**
 * Số file đang đổi ở ngoài thư mục workspace. Không bao giờ nằm trong commit của app.
 */
outside: number, 
/**
 * Trong số đó, những file đã được stage sẵn.
 */
stagedOutside: number, conflictsOutside: number, remotes: Array<RemoteView>, };

/**
 * Phần gRPC đặt chung cho mọi request trong một collection hay folder.
 */
export type GroupGrpc = { definition: GrpcDefinition | null, };

export type GrpcAddParams = { 
/**
 * Những file được kéo thả vào, kèm nội dung.
 */
files?: Array<GrpcNewFile>, 
/**
 * File hoặc thư mục được chọn bằng hộp thoại.
 */
paths?: Array<string>, 
/**
 * Các file đang thiếu khi biên dịch: chỉ chép phần thư mục chứa chúng và thành đường import.
 */
missing?: Array<string>, 
/**
 * Người dùng đã đồng ý ghi đè.
 */
overwrite?: boolean, };

export type GrpcAdded = { 
/**
 * Có mục nào ở đây thì chưa file nào được chép.
 */
conflicts: Array<GrpcConflict>, 
/**
 * Thêm vào `definition.files`.
 */
files: Array<string>, 
/**
 * Thêm vào `definition.importPaths`.
 */
importPaths: Array<string>, 
/**
 * Những file thiếu mà nơi vừa chọn không có.
 */
missed: Array<string>, };

export type GrpcAddress = { reading: GrpcReading | null, 
/**
 * Scheme đến từ biến này nên nút khóa không đổi được.
 */
variable: string | null, missing: Array<string>, error: string | null, };

export type GrpcCallParams = { 
/**
 * Tên do giao diện đặt, để gửi thêm tin và hủy.
 */
send: string, 
/**
 * Tên kho tin của tab này. Mỗi lời gọi bắt đầu với một kho trống.
 */
log: string, request: GrpcCompose, };

export type GrpcClosedBy = "server" | "you" | "deadline" | "network" | "app";

/**
 * Request gRPC đang soạn.
 */
export type GrpcCompose = { doc: GrpcDoc, 
/**
 * Mục đã lưu mà tài liệu là bản đang sửa.
 */
item?: string, 
/**
 * Folder hoặc collection mà mục chưa lưu nằm trong đó.
 */
parent?: string, environment?: string, 
/**
 * ID của bản nháp khi mục chưa lưu, để lịch sử biết các lần gửi nào là của cùng một tab.
 */
draft?: string, 
/**
 * Giá trị gõ thử cho biến chưa khai báo ở đâu. Chỉ dùng cho lần gửi này, không ghi lại.
 */
trials?: { [key in string]: string }, 
/**
 * Câu trả lời cho các biến dạng `{{?Mã OTP}}`. Không ghi lại.
 */
answers?: { [key in string]: string }, };

export type GrpcConflict = { path: string, before: string, after: string, };

/**
 * Lấy định nghĩa protobuf ở đâu.
 */
export type GrpcDefinition = { 
/**
 * Hỏi server dù cấp cha có file.
 */
reflection: boolean, 
/**
 * File `.proto`, thư mục, file `.protoset` hoặc link https. Đường dẫn tính từ gốc workspace.
 */
files: Array<string>, importPaths: Array<string>, };

export type GrpcDefinitionParams = { request: GrpcCompose, 
/**
 * Bỏ bản đã giữ, đọc hoặc hỏi lại.
 */
refresh?: boolean, 
/**
 * Chưa giữ bản nào thì hỏi server.
 */
ask?: boolean, 
/**
 * App tự hỏi lúc rời ô địa chỉ, không phải người dùng bấm.
 */
auto?: boolean, };

export type GrpcDefinitionView = { address: GrpcAddress, source: GrpcSource, 
/**
 * Collection hay folder đặt định nghĩa.
 */
from?: string, 
/**
 * `None` khi chưa có định nghĩa.
 */
key?: string, services: Array<GrpcService>, problems: Array<GrpcProblem>, files: Array<string>, fetchedAt: number, 
/**
 * Vì sao chưa có danh sách method.
 */
error?: string, hint?: GrpcHint, };

export type GrpcDetail = { kind: string, json: string, };

/**
 * Một lời gọi gRPC như người dùng soạn, còn nguyên `{{biến}}`.
 */
export type GrpcDoc = { name: string, description: string, tags: Array<string>, 
/**
 * `grpcs://`, `grpc://` hoặc chỉ có máy và cổng.
 */
url: string, 
/**
 * `gói.Service/Method`.
 */
method: string, 
/**
 * Trống là theo folder, collection, rồi tới reflection.
 */
definition: GrpcDefinition | null, 
/**
 * Tin đầu là tin của lời gọi một-một; các tin sau dùng cho luồng.
 */
messages: Array<GrpcMessage>, metadata: Array<Field>, auth: AuthDoc | null, options: GrpcOptions, 
/**
 * Chỉ `verifyTls`, `disabledTls`, `ciphers` có tác dụng.
 */
settings: SendSettings, };

export type GrpcEnumShape = { name: string, comment: string, values: Array<GrpcEnumValue>, };

export type GrpcEnumValue = { name: string, number: number, comment: string, deprecated: boolean, };

export type GrpcFieldShape = { name: string, jsonName: string, number: number, 
/**
 * Kiểu của giá trị; với map là kiểu của giá trị trong map.
 */
value: GrpcValueShape, repeated: boolean, 
/**
 * Kiểu của khóa khi trường là map.
 */
mapKey: string | null, oneof: string | null, comment: string, deprecated: boolean, };

export type GrpcFinishParams = { send: string, };

/**
 * Việc app gợi ý làm ngay khi lời gọi hỏng.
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
 * `gói.Service/Method`, đúng như đi trên dây và như ghi trong file request.
 */
path: string, comment: string, kind: GrpcMethodKind, input: string, output: string, deprecated: boolean, };

export type GrpcMethodKind = "unary" | "serverStream" | "clientStream" | "bidi";

export type GrpcNewFile = { 
/**
 * Tính từ nơi người dùng chọn, ví dụ `api/shop.proto` khi chọn cả thư mục `api`.
 */
path: string, 
/**
 * Base64, vì `.protoset` là byte.
 */
content: string, };

export type GrpcOptions = { 
/**
 * Trống là không giới hạn.
 */
deadlineMs: number | null, 
/**
 * Tên dùng cho SNI và để kiểm chứng chỉ, khi khác máy ghi ở địa chỉ.
 */
serverName: string, showDefaults: boolean, 
/**
 * Cỡ tin nhận tối đa. Trống là 64 MB, 0 là không giới hạn.
 */
maxMessageMb: number | null, };

/**
 * Một chỗ sai trong định nghĩa.
 */
export type GrpcProblem = { 
/**
 * Trống khi không quy được về file nào.
 */
file: string, line: number | null, column: number | null, text: string, 
/**
 * Tên file được import mà không tìm thấy.
 */
missing: string | null, };

/**
 * App hiểu địa chỉ ra sao, để hiện ở nút khóa cạnh ô địa chỉ.
 */
export type GrpcReading = { tls: boolean, 
/**
 * Địa chỉ ghi scheme, không phải đoán.
 */
written: boolean, reason: string, };

export type GrpcResult = { kind?: GrpcMethodKind, code: number, name: string, 
/**
 * Nghĩa của mã, bằng tiếng Việt.
 */
explain: string, 
/**
 * Câu server gửi kèm mã, hoặc câu của app khi app đóng luồng.
 */
message: string, details: Array<GrpcDetail>, metadata: Array<[string, string]>, trailers: Array<[string, string]>, sent: number, received: number, sentBytes: number, receivedBytes: number, 
/**
 * Số tin đầu bị bỏ khỏi body vì vượt chỗ giữ.
 */
dropped: number, closedBy: GrpcClosedBy, hint?: GrpcHint, };

export type GrpcSayParams = { send: string, text: string, };

export type GrpcService = { name: string, comment: string, methods: Array<GrpcMethod>, };

/**
 * Mọi kiểu đi tới được từ `root`.
 */
export type GrpcShape = { root: string, messages: Array<GrpcMessageShape>, enums: Array<GrpcEnumShape>, };

export type GrpcSource = "files" | "server";

export type GrpcTypeParams = { key: string, type: string, };

export type GrpcValueShape = { "kind": "scalar", "type": string } | { "kind": "message", "type": string } | { "kind": "enum", "type": string };

/**
 * HashiCorp Vault, hoặc OpenBao vì cùng giao thức.
 */
export type HashiCorp = { address: string, namespace: string, skipVerify: boolean, auth: VaultAuth, };

export type HeaderDifference = { name: string, kind: DifferenceKind, left: string | null, right: string | null, 
/**
 * Khác nhưng không tính, vì đổi theo từng lần gửi hoặc người dùng đã bỏ qua.
 */
ignored: boolean, 
/**
 * Giao diện che giá trị tới khi người dùng bấm xem.
 */
secret: boolean, };

/**
 * Một nhóm header hay dùng, chèn được vào request bất kỳ. Nằm trong `s1post.yaml` để cả nhóm dùng chung.
 */
export type HeaderPreset = { id: string, name: string, headers: Array<Field>, };

/**
 * Một phần tử đang chờ: chưa nhận về được, hoặc chưa gửi đi được.
 */
export type HeldItem = { id: string, name: string, reason: HeldReason, };

export type HeldReason = "broken" | "newer" | "notTaken" | "denied" | "invalid";

export type HistoryAction = "baseline" | "created" | "edited" | "moved" | "removed" | "restored" | "imported" | "synced";

/**
 * Một lần gửi, đủ để hiện một dòng trong lịch sử.
 */
export type HistoryEntry = { id: number, at: number, 
/**
 * ID của request đã lưu, hoặc của bản nháp khi gửi từ tab chưa lưu.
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
 * Các từ phải có trong tên hoặc URL, không phân biệt hoa thường và dấu tiếng Việt.
 */
text?: string, method?: string, outcome?: HistoryOutcome, kept?: boolean, item?: string, 
/**
 * ID của collection hoặc folder: chỉ lấy request nằm trong đó.
 */
within?: string, 
/**
 * Chỉ lấy những dòng cũ hơn dòng này, để tải dần khi cuộn.
 */
before?: number, limit?: number, };

export type HistoryId = { id: number, };

export type HistoryIds = { ids: Array<number>, };

export type HistoryOutcome = "success" | "clientError" | "serverError" | "noResponse";

export type HistorySettings = { enabled: boolean, saveResponses: boolean, 
/**
 * Response lớn hơn mức này (MB) thì chỉ lưu mã trạng thái và header. 0 là không giới hạn.
 */
maxResponseMb: number, 
/**
 * Số lần gửi được giữ, chưa tính những lần đã ghim.
 */
keep: number, };

/**
 * Lịch sử đang chiếm bao nhiêu chỗ trên đĩa.
 */
export type HistoryUsage = { count: number, kept: number, bytes: number, };

export type HitPlace = { pointer: string, from: number, };

export type HopResponse = { status: number, reason: string, version: string, headers: Array<Pair>, headerBytes: number, bodyBytes: number, body: BodyPreview, };

export type HopView = { method: string, url: string, 
/**
 * `url` sau khi che. `null` khi trong URL không có gì phải che.
 */
maskedUrl: string | null, version: string, headers: Array<Pair>, headerBytes: number, 
/**
 * Số byte của body đã đi qua mạng.
 */
bodyBytes: number, body: BodyPreview, 
/**
 * `null` khi lỗi xảy ra trước khi có response.
 */
response: HopResponse | null, timings: TimingsView, connection: ConnectionView | null, refusedCookies: Array<RefusedCookieView>, };

export type HttpChoice = "1.1" | "2" | "auto";

export type IgnoreParams = { items: Array<ScanItem>, places: Array<ScanSpotRef>, reason?: string, 
/**
 * Bỏ chúng ra khỏi danh sách, để hoàn tác.
 */
undo?: boolean, };

export type ImportCounts = { collections: number, folders: number, requests: number, examples: number, environments: number, variables: number, headerPresets: number, };

export type ImportDone = { 
/**
 * Những gì vừa thêm hay thay, theo thứ tự trong bản kế hoạch.
 */
items: Array<ImportedItem>, 
/**
 * Số biến toàn cục đã thêm hoặc sửa.
 */
globals: number, 
/**
 * Số mẫu header đã thêm.
 */
headerPresets: number, notes: Array<DoneNote>, 
/**
 * Số lời chú không nằm trong `notes` vì đã quá nhiều.
 */
unlisted: number, };

export type ImportError = { message: string, line: number | null, column: number | null, };

export type ImportFile = { id: string, 
/**
 * Trống khi là chữ dán vào.
 */
name: string, 
/**
 * Đường dẫn trên máy này. Có thì mới theo dõi được file.
 */
path: string | null, format: string | null, formatName: string | null, error: ImportError | null, 
/**
 * Tên collection đã giữ mọi biến của file `.env` này.
 */
coveredBy: string | null, options: Array<OptionSpec>, chosen: Record<string, JsonValue>, counts: ImportCounts, collections: Array<FoundCollection>, requests: Array<OutlineNode>, environments: Array<FoundEnvironment>, globals: Array<FoundGlobal>, notes: Array<ImportNote>, 
/**
 * Số lời chú không nằm trong `notes` vì đã quá nhiều.
 */
unlisted: number, };

export type ImportId = { id: string, };

export type ImportNote = { 
/**
 * Tên phần tử mà lời này nói tới, trống khi nói về cả file.
 */
place: string, text: string, };

export type ImportPlan = { files: Array<ImportFile>, 
/**
 * File không nhận ra trong thư mục hay file nén. Chỉ gồm những tên đầu tiên.
 */
ignored: Array<string>, ignoredCount: number, };

export type ImportRun = { path?: string, 
/**
 * Nội dung file, khi người dùng kéo nó vào cửa sổ: lúc đó app không biết đường dẫn.
 */
text?: string, };

export type ImportSource = { "type": "path", path: string, } | { "type": "text", text: string, 
/**
 * Nhánh và thư mục người dùng chọn cho địa chỉ repo, thay cho phần ghi trong địa chỉ.
 */
branch?: string, folder?: string, } | { "type": "file", name: string, content: string, };

export type ImportVault = { path: string, password?: string, onTaken: OnTaken, };

export type ImportedItem = { id: string, kind: Kind, name: string, };

export type ImportedSecret = { name: string, hasValue: boolean, domains: Array<string>, 
/**
 * Trong két đã có mục cùng tên.
 */
taken: boolean, };

export type IncomingView = { turn: number, 
/**
 * Mili giây từ lúc gửi tới lúc có header.
 */
waited: number, events: number, 
/**
 * Phần thân là chữ, đọc được bằng `response.tail`.
 */
textual: boolean, response: ResponseView, };

export type InsertTree = { tree: ItemTree, place: Spot, };

/**
 * Phần giới thiệu cho người mở app lần đầu. Đây là việc app nhớ chứ không phải thứ người dùng chỉnh, nên
 * không theo file cài đặt sang máy khác.
 */
export type IntroSettings = { 
/**
 * Bước đang đứng, để tắt giữa chừng thì lần sau vào lại đúng đó. 0 là chưa từng hiện.
 */
step: number, 
/**
 * Đã đi hết, đã bỏ qua, hoặc máy này đã dùng app từ trước.
 */
done: boolean, 
/**
 * Còn nợ một lời mời dạo một vòng, đưa ra sau response đầu tiên.
 */
tourDue: boolean, };

export type ItemFacts = { path: string, 
/**
 * Tính từ thư mục của workspace.
 */
inside: string, 
/**
 * Byte.
 */
size: number, 
/**
 * Mili giây từ 1970. Ổ đĩa không ghi ngày tạo thì trống.
 */
created: number | null, modified: number | null, git: GitFacts, };

export type ItemHistory = { id: string, };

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

export type Join = { server: string, workspace?: string, };

export type JsonOptions = { 
/**
 * JSONPath tới mảng chứa các dòng. Trống là mảng object đầu tiên gặp.
 */
rows?: string, };

export type JsonPlace = { path: string, 
/**
 * `string`, `number`, `integer`, `boolean`, `object`, `array` hoặc `null`.
 */
kind: string, };

export type JsonValue = number | string | boolean | Array<JsonValue> | { [key in string]: JsonValue } | null;

export type JwtView = { header: JsonValue, claims: JsonValue, };

export type KeepBody = "whole" | "head";

export type KeepHistory = { ids: Array<number>, kept: boolean, };

export type KeystoreAwsProfile = { name: string, needsLogin: boolean, problem: string | null, };

export type KeystoreEntry = { name: string, place: string, folder: boolean, 
/**
 * Tên mục trong két đã lấy từ đúng chỗ này.
 */
linked: string | null, };

export type KeystoreFailure = { 
/**
 * Tên kết nối.
 */
store: string, 
/**
 * Tên mục trong két.
 */
item: string, };

export type KeystoreId = { id: string, };

export type KeystoreList = { stores: Array<KeystoreView>, 
/**
 * Tên những kho do một bản app mới hơn tạo ra, bản này không đọc được.
 */
unreadable: Array<string>, };

export type KeystorePage = { entries: Array<KeystoreEntry>, next: string | null, };

export type KeystoreReach = { signedIn: boolean, detail: string, };

export type KeystoreSignInState = "waiting" | "done" | "failed" | "cancelled";

export type KeystoreSignInView = { 
/**
 * ID của kết nối.
 */
store: string, step: Step, state: KeystoreSignInState, 
/**
 * Trang phải mở.
 */
url: string | null, 
/**
 * Mã phải xác nhận trên trang đó.
 */
code: string | null, until: number | null, error: string | null, };

export type KeystoreState = { "type": "ready", 
/**
 * Hạn của phiên, mili giây từ 1970.
 */
until: number | null, } | { "type": "signedOut" } | { "type": "noCredentials" } | { "type": "signingIn" } | { "type": "failed", reason: string, at: number, } | { "type": "locked" };

export type KeystoreTools = { 
/**
 * Những chương trình tìm thấy trên máy.
 */
found: Array<string>, 
/**
 * Có `~/.vault-token` của lệnh `vault`.
 */
vaultTokenFile: boolean, awsProfiles: Array<KeystoreAwsProfile>, 
/**
 * `false` khi bản này không được chạy chương trình.
 */
programs: boolean, };

export type KeystoreView = { id: string, name: string, config: Config, remember: boolean, 
/**
 * Tên những khóa đăng nhập đã điền. Giá trị của chúng không bao giờ rời phía Rust.
 */
filled: Array<string>, state: KeystoreState, 
/**
 * Cách đăng nhập, khi có gì để đăng nhập.
 */
step: Step | null, 
/**
 * Đang giữ một phiên đăng nhập, nên đăng xuất được.
 */
signedIn: boolean, 
/**
 * Số mục trong két lấy từ kho này.
 */
items: number, };

export type Kind = "collection" | "folder" | "request" | "environment" | "dataset" | "websocket" | "grpc" | "mock";

export type KnownWorkspace = { id: string, path: string, name: string, openedAt: number, starred: boolean, archivedAt: number | null, presence: Presence, 
/**
 * Vì sao không đọc được `s1post.yaml`.
 */
problem: string | null, 
/**
 * Nhánh Git đang đứng, hoặc mã commit rút gọn khi không đứng ở nhánh nào.
 */
branch: string | null, look: Look | null, };

export type Language = "system" | "vi" | "en";

export type LargeBody = { size: number, 
/**
 * Số byte còn lại nếu chỉ giữ phần đầu.
 */
head: number, binary: boolean, };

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

export type LinkMany = { store: string, items: Array<NewLink>, 
/**
 * Chung cho mọi mục.
 */
domains?: Array<string>, };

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

export type LinkState = { mode: SyncMode, phase: Phase, why: StopReason | null, 
/**
 * Câu nói vì sao đang dừng hay mất mạng.
 */
message: string | null, 
/**
 * Số thay đổi server chưa nhận.
 */
pending: number, 
/**
 * Số chỗ đụng nhau đang chờ chọn.
 */
questions: number, 
/**
 * Số thứ đang chờ: file hỏng, cần app mới hơn, không được sửa.
 */
held: number, syncedAt: number | null, server: ServerRef | null, 
/**
 * Tên đăng nhập đang dùng với server đó.
 */
account: string | null, removals: Array<Removal>, branch: BranchNote | null, 
/**
 * ID những phần tử đang có câu hỏi.
 */
asking: Array<string>, 
/**
 * Workspace nằm trong một repo Git.
 */
git: boolean, };

export type LinkVaultItem = { 
/**
 * Thiếu là thêm mục mới.
 */
id?: string, name: string, store: string, place: string, domains?: Array<string>, note?: string, };

export type LinkedVaultItem = { id: string, };

export type ListTemplates = { language: TemplateLanguage, };

export type LoadDatasetSource = { id: string, doc?: DatasetDoc, source: string, 
/**
 * Đọc lại file dù đã có bản đệm.
 */
fresh?: boolean, job: string, };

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

export type LocateFile = { id: string, };

export type LocatedFile = { path: string, };

export type LogEntry = { id: number, at: number, what: string, item: string, kind: string, 
/**
 * Tên phần tử, hoặc số đếm với dòng kể tổng.
 */
name: string, by: string, };

export type LogName = { log: string, };

export type LogPage = { 
/**
 * Chỉ lấy những dòng cũ hơn dòng này.
 */
before?: number, };

export type LoginAnswer = { login: string, 
/**
 * Cả địa chỉ trên thanh trình duyệt sau khi đăng nhập xong.
 */
address: string, };

export type LoginOf = { login: string, };

export type LoginState = "waiting" | "exchanging" | "done" | "failed" | "cancelled";

/**
 * Việc người dùng phải làm.
 */
export type LoginStep = { "type": "browser", 
/**
 * Trang đăng nhập phải mở.
 */
url: string, 
/**
 * Nơi trình duyệt quay về.
 */
callback: string, 
/**
 * App tự nhận được câu trả lời. Không thì phải bắt ở cửa sổ đăng nhập, hoặc dán tay.
 */
listens: boolean, } | { "type": "device", code: string, page: string, 
/**
 * Trang đã điền sẵn mã.
 */
filledPage: string | null, };

export type LoginView = { 
/**
 * Tên do giao diện đặt.
 */
id: string, state: LoginState, step: LoginStep | null, 
/**
 * Lúc app thôi chờ, mili giây từ 1970.
 */
until: number | null, 
/**
 * Có câu trả lời bị từ chối nhưng app vẫn chờ.
 */
notice: string | null, error: string | null, token: TokenView | null, };

export type Look = { 
/**
 * Dạng `#rrggbb`. Trống là dùng màu của app.
 */
accent: string, tint: Tint, };

export type LookAtFile = { 
/**
 * Tuyệt đối, hoặc tính từ thư mục workspace.
 */
path: string, options?: ReadOptions, };

export type LookForTools = { 
/**
 * Hỏi lại shell, vì người dùng có thể vừa cài thêm. Hỏi shell có khi mất vài giây.
 */
again?: boolean, };

export type MadeExample = { 
/**
 * `null` khi body quá lớn và phải hỏi trước, xem `large`.
 */
example: ExampleDoc | null, 
/**
 * Số chỗ đã che vì là bí mật.
 */
masked: number, 
/**
 * Body nhị phân có chứa bí mật nên không được giữ.
 */
bodyDropped: boolean, large: LargeBody | null, };

export type MadeFromCall = { item: string, example: string, };

export type MadeMock = { mock: string, 
/**
 * Collection mà mock dùng, khi có.
 */
collection: string | null, 
/**
 * `true` khi collection vừa được tạo cùng mock.
 */
created: boolean, 
/**
 * Những gì không chuyển được.
 */
warnings: Array<string>, };

export type MakeExample = { 
/**
 * `SendReport::id` của response còn trong bộ nhớ.
 */
report: string, response: ResponseView, 
/**
 * Request như lúc gửi.
 */
request: Compose, name: string, 
/**
 * Câu trả lời khi body quá lớn.
 */
keep?: KeepBody, };

export type MakeFrom = { "type": "collection", id: string, } | { "type": "spec", source: ImportSource, } | { "type": "json", method: string, path: string, status: number, body: string, } | { "type": "template", template: MockTemplate, } | { "type": "sends", ids: number[], } | { "type": "rows", paths: Array<string>, } | { "type": "dataset", id: string, } | { "type": "blank" } | { "type": "cart" } | { "type": "postman", path: string, };

export type MakeMock = { from: MakeFrom, 
/**
 * Môi trường cung cấp biến cho mẫu trả lời.
 */
environment?: string, 
/**
 * Trả lời bằng code. Chỉ dùng cho collection và tài liệu API; bỏ trống là trả lời bằng ví dụ.
 */
code?: MockMode, 
/**
 * Code tự sinh lại khi nguồn đổi mà chưa ai sửa tay.
 */
sync?: boolean, };

export type MarkParams = { keys: Array<string>, status: ScanStatus, reason?: string, };

export type MarkResolved = { key: string, };

export type MediaPiece = "opening" | "middle";

export type Message = { headers: Array<[string, string]>, body: string, 
/**
 * `body` là base64 vì không phải chữ.
 */
base64: boolean, 
/**
 * Chỉ giữ phần đầu.
 */
cut: boolean, };

export type MessageFilter = { side?: MessageSide, 
/**
 * Chỉ những nhãn này.
 */
labels?: Array<string>, hiddenLabels?: Array<string>, 
/**
 * Tìm trong nhãn, thẻ và nội dung, không phân biệt hoa thường.
 */
text?: string, };

/**
 * Vị trí đếm từ tin khớp đầu tiên của phiên, tin cũ nhất là 0. Nhờ vậy vị trí của một tin không đổi
 * khi có tin mới hay tin cũ bị bỏ.
 */
export type MessagePage = { 
/**
 * Những tin còn giữ trong đoạn vị trí đã xin, theo thứ tự vị trí.
 */
rows: Array<MessageRow>, 
/**
 * Vị trí ngay sau tin khớp mới nhất.
 */
total: number, 
/**
 * Số tin khớp đã bị bỏ, cũng là vị trí của tin khớp cũ nhất còn giữ.
 */
base: number, 
/**
 * Số tin của phiên đã bị bỏ, khớp hay không.
 */
dropped: number, 
/**
 * Số thứ tự của tin cũ nhất còn giữ.
 */
oldest: number | null, };

export type MessageRow = { seq: number, 
/**
 * Mili giây từ 1970.
 */
at: number, side: MessageSide, label: string, tags: Array<[string, string]>, kind: PayloadKind, preview: string, 
/**
 * Số byte của cả nội dung.
 */
size: number, state: string, pair: number | null, };

export type MessageSide = "received" | "sent" | "other";

export type MessageText = { 
/**
 * Mili giây từ tin ngay trước đó trong phiên.
 */
sincePrevious: number | null, kind: PayloadKind, text: string, 
/**
 * Chữ chỉ là phần đầu của nội dung.
 */
cut: boolean, 
/**
 * Số byte của cả nội dung.
 */
size: number, };

export type MetricsBin = { 
/**
 * Mili giây bắt đầu khoảng này.
 */
at: number, numbers: MetricsNumbers, };

/**
 * Số liệu của những lượt trong một khoảng.
 */
export type MetricsNumbers = { 
/**
 * Số lượt đã thật sự gửi.
 */
runs: number, 
/**
 * Số lượt monitor hỏng, kể cả lượt bị chặn.
 */
failed: number, 
/**
 * Số lượt theo lịch không chạy.
 */
missed: number, 
/**
 * Mili giây chờ server, tính trên mọi request.
 */
average: number | null, p95: number | null, };

export type MetricsParams = { id: string, from: number, to: number, 
/**
 * Số khoảng chia đều, tối đa 120.
 */
bins: number, };

/**
 * Một lỗi của giao diện mà không nơi nào đón.
 */
export type Mishap = { 
/**
 * Phần bị hỏng, ví dụ `tab:item`.
 */
place: string, name: string, message: string, stack: string, };

/**
 * Làm gì với những lượt đã lỡ vì máy tắt, ngủ hay app đóng.
 */
export type Missed = "once" | "skip";

export type Mixed = { 
/**
 * Phần tử sẽ thành như thế này, dạng YAML.
 */
text: string, };

export type Mixing = { question: string, 
/**
 * Khóa của những chỗ lấy của bản kia.
 */
other: Array<string>, 
/**
 * Hiện cả giá trị bí mật gõ thẳng vào.
 */
reveal: boolean, };

export type MockAddress = { 
/**
 * ID môi trường chứa biến.
 */
environment: string, name: string, };

/**
 * Mock trả lời bằng gì.
 */
export type MockAnswers = "examples" | "code";

/**
 * Đếm nhanh các lời gọi của một lần chạy.
 */
export type MockCounts = { total: number, matched: number, unmatched: number, faulted: number, 
/**
 * Số lời gọi không ghi kịp.
 */
dropped: number, 
/**
 * Số lần gọi của từng request.
 */
requests: { [key in string]: number }, };

export type MockDoc = { name: string, description: string, 
/**
 * ID collection cung cấp ví dụ.
 */
collection: string | null, 
/**
 * ID môi trường cung cấp giá trị biến cho mẫu trả lời.
 */
environment: string | null, port: number, 
/**
 * Trả các header cho phép trình duyệt gọi từ trang khác.
 */
cors: boolean, match: MockMatch, 
/**
 * Biến địa chỉ gốc mà app trỏ vào mock này.
 */
address: MockAddress | null, answers?: MockAnswers, 
/**
 * Body lớn hơn mức này thì code không nhận sẵn trong `req.body`, ví dụ `5mb` hay `unlimited`.
 */
maxBody?: string, 
/**
 * Mỗi phiên gọi giữ state riêng.
 */
sessions?: boolean, 
/**
 * Nguồn mà code được sinh ra từ đó.
 */
from?: MockFrom, scenarios: Array<MockScenario>, 
/**
 * Các file trong `lib/`. Chỉ có ở bản đọc từ thư mục của mock; bản đọc riêng từ YAML để
 * `null`, và ghi bản đó không đụng tới file nào.
 */
helpers?: Array<MockHelper>, };

export type MockEndpoints = { endpoints: Array<EndpointView>, 
/**
 * Địa chỉ khai bằng `// @endpoint` trong code.
 */
code: Array<CodeEndpoint>, warnings: Array<string>, 
/**
 * Vì sao mock chưa chạy được.
 */
problem: string | null, };

/**
 * Những điều cố ý làm sai để thử app.
 */
export type MockFaults = { 
/**
 * Mili giây chờ trước khi trả lời.
 */
delayMs?: number, 
/**
 * Có thì độ chờ là ngẫu nhiên từ `delay_ms` tới số này.
 */
delayMaxMs?: number, 
/**
 * Quá số lần gọi này trong một phút thì trả 429.
 */
perMinute?: number, 
/**
 * Chừng này lần gọi đầu của mỗi địa chỉ thì lỗi.
 */
failFirst?: number, 
/**
 * Status khi lỗi. Không có `fail_first` thì mọi lần gọi đều trả status này.
 */
status?: number, 
/**
 * Phần trăm lần gọi trả lỗi 5xx ngẫu nhiên.
 */
chaosPercent?: number, end?: FaultEnd, 
/**
 * Chỉ áp cho các địa chỉ này, ví dụ `POST /orders/*`. Trống là mọi địa chỉ.
 */
only: Array<string>, };

export type MockFile = { 
/**
 * Như `require` trong code viết: `data/…` hoặc `../_lib/…`.
 */
name: string, path: string, size: number, 
/**
 * `null` khi không phải chữ.
 */
text: string | null, };

export type MockFrom = { kind: MockSourceKind, 
/**
 * ID collection, đường dẫn hay link. Nhiều file dữ liệu thì mỗi dòng một đường dẫn.
 */
ref: string, mode: MockMode, 
/**
 * Băm của các file đã sinh lần gần nhất.
 */
hash: string, 
/**
 * Nguồn đổi mà code chưa bị sửa tay thì sinh lại luôn.
 */
sync: boolean, };

/**
 * Một file dùng chung trong `lib/`.
 */
export type MockHelper = { 
/**
 * Tên file không kèm `.js`.
 */
name: string, code: string, };

export type MockId = { mock: string, };

/**
 * Cách chọn ví dụ ngoài method và đường dẫn.
 */
export type MockMatch = { 
/**
 * Body của request gửi tới phải bằng body của ví dụ.
 */
body: boolean, 
/**
 * Tên các header phải bằng header của ví dụ.
 */
headers: Array<string>, 
/**
 * Chấp nhận một đoạn đường dẫn gõ sai chút ít.
 */
loose: boolean, };

export type MockMode = "static" | "stateful";

export type MockNode = { collection: string | null, port: number, answers: MockAnswers, };

export type MockRunId = { run: number, };

export type MockRunIds = { ids: number[], };

export type MockRunView = { id: number, mock: string, name: string, 
/**
 * `app`, `cli` hoặc `run`.
 */
source: string, at: number, endedAt: number | null, 
/**
 * `running`, `stopped` hoặc `interrupted`.
 */
state: string, port: number, counts: MockCounts, };

export type MockRunning = { mock: string, 
/**
 * `null` khi một chương trình khác trên máy đang chạy mock này, ví dụ lệnh `s1post mock run`.
 */
run: number | null, port: number, url: string, 
/**
 * Địa chỉ cho máy khác trong mạng, khi lần chạy này cho phép.
 */
lanUrl: string | null, scenario: string, 
/**
 * Lỗi giả chỉnh riêng cho lần chạy này.
 */
faults: MockFaults | null, busy: PortBusy | null, counts: MockCounts, 
/**
 * Chỗ code đang hỏng; bản chạy được gần nhất vẫn trả lời.
 */
problem: CodeProblem | null, };

export type MockRuns = { 
/**
 * Bỏ trống là của mọi mock.
 */
mock?: string, };

export type MockScenario = { 
/**
 * Chữ thường, số, `-` và `_`, vì tên đi được trong header.
 */
name: string, default: boolean, 
/**
 * ID request tới ID ví dụ luôn trả về cho request đó.
 */
pins: { [key in string]: string }, faults: MockFaults, 
/**
 * Nội dung file `<tên>.js`. `null` khi chưa đọc từ thư mục, hoặc kịch bản không có code.
 */
code?: string, };

export type MockSettings = { 
/**
 * Số lần chạy được giữ lại của mỗi mock.
 */
keep: number, };

export type MockSourceKind = "collection" | "spec" | "rows" | "sample" | "dataset";

export type MockStateView = { 
/**
 * Phiên đang có dữ liệu. Phiên trống là phiên chung.
 */
sessions: Array<string>, session: string, values: Record<string, unknown>, };

export type MockStates = { mock: string, session?: string, 
/**
 * Xem state lúc một lần chạy đã qua kết thúc.
 */
run?: number, };

export type MockTemplate = "users" | "products" | "orders" | "posts";

/**
 * Collection đã khác đi thế nào so với lúc người dùng chốt danh sách request.
 */
export type MonitorChanges = { 
/**
 * Request mới, monitor chưa chạy.
 */
added: Array<ChangedRequest>, 
/**
 * Request không còn nữa.
 */
removed: Array<ChangedRequest>, };

/**
 * Lịch chạy một collection, một folder hay vài request, nằm ở `monitors/<tên>.yaml`.
 *
 * File chỉ nói chạy gì và khi nào. Có chạy trên một máy hay không thì máy đó tự giữ.
 */
export type MonitorDoc = { name: string, description: string, 
/**
 * ID của collection, folder hay request được chạy.
 */
targets: Array<string>, 
/**
 * ID của mọi request có mặt lúc người dùng chọn request hay xếp thứ tự. Request ngoài danh sách
 * này không tự chạy. Trống là luôn chạy đúng những gì collection đang có.
 */
known: Array<string>, schedule: Schedule, run: RunConfig, 
/**
 * Cách gửi riêng của monitor, đè lên cài đặt chung của app. Cài đặt của request vẫn thắng.
 */
send: SendSettings, alert: AlertDoc, };

export type MonitorFile = { summary: MonitorSummary, doc: MonitorDoc, 
/**
 * Đưa lại khi lưu, để không đè lên sửa đổi từ bên ngoài.
 */
revision: string, 
/**
 * Mục trong két monitor được giữ bản chép.
 */
vaultCopies: Array<string>, };

export type MonitorHealth = "unknown" | "healthy" | "unhealthy";

export type MonitorId = { id: string, };

export type MonitorMetrics = { total: MetricsNumbers, bins: Array<MetricsBin>, 
/**
 * Hỏng nhiều đứng trước, rồi tới chậm nhất.
 */
requests: Array<RequestMetrics>, };

export type MonitorPoint = { id: number, 
/**
 * Lần chạy còn xem được chi tiết. `null` khi lượt này không gửi gì.
 */
run: number | null, at: number, 
/**
 * Mốc giờ theo lịch mà lượt này phục vụ.
 */
slot: number | null, trigger: RunTrigger, outcome: PointOutcome, 
/**
 * Chuyện chính đã xảy ra, rỗng khi mọi thứ đạt.
 */
note: string, 
/**
 * Mili giây.
 */
elapsed: number, requests: number, 
/**
 * Số request hỏng.
 */
bad: number, tests: number, testsFailed: number, 
/**
 * Mili giây trung bình chờ server.
 */
average: number | null, items: Array<PointItem>, };

/**
 * Giữ lại bao nhiêu từ những lượt của mỗi monitor.
 */
export type MonitorSettings = { 
/**
 * Số lần chạy gần nhất còn xem được chi tiết.
 */
keepRuns: number, 
/**
 * Số lần chạy hỏng gần nhất còn xem được chi tiết.
 */
keepBad: number, 
/**
 * Số ngày giữ kết quả từng lượt.
 */
keepDays: number, };

export type MonitorSummary = { id: string, name: string, description: string, 
/**
 * Đường dẫn file tính từ thư mục workspace. Rỗng khi monitor đã xóa.
 */
path: string, targets: Array<string>, environment: string | null, schedule: Schedule, 
/**
 * Chạy theo lịch trên máy này.
 */
enabled: boolean, health: MonitorHealth, 
/**
 * Số lượt hỏng liền nhau tính tới lượt mới nhất.
 */
failures: number, last: MonitorPoint | null, 
/**
 * Mốc giờ kế tiếp theo lịch, khi đang bật.
 */
nextAt: number | null, running: boolean, 
/**
 * Vì sao monitor không chạy được theo lịch: file hỏng hay lịch sai.
 */
problem: string | null, removedAt: number | null, };

export type MoveItems = { ids: Array<string>, place: Spot, };

export type MoveParams = { 
/**
 * Thư mục của workspace cần làm, thiếu là workspace đang mở.
 */
root?: string, 
/**
 * Bản đang sửa của mọi phần tử khác với file.
 */
drafts: Array<ScanItem>, places: Array<ScanSpotRef>, target: MoveTarget, };

export type MoveTarget = { "kind": "variable" } | { "kind": "vault", name: string, domains: Array<string>, };

export type Moved = { 
/**
 * Chỗ cũ của mọi phần tử đã đổi chỗ, để hoàn tác bằng `item.putBack`.
 */
undo: Array<Placed>, brought: Brought | null, };

/**
 * Một lần chuyển phần tử, đủ để đưa về.
 */
export type MovedItems = { created: Array<string>, trash: Array<string>, };

export type MovedSecret = { 
/**
 * Tên biến hoặc tên mục trong két đang giữ giá trị.
 */
name: string, 
/**
 * Số chỗ đã thay.
 */
places: number, };

/**
 * Đăng nhập là những workspace đang nối với server cũ chuyển sang nói chuyện với địa chỉ này.
 */
export type MovedServer = { 
/**
 * Địa chỉ đang nhớ của server đó.
 */
from: string, workspaces: Array<string>, };

export type NameForFolder = { name: string, };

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

export type NeedsOf = { ids: Array<string>, from?: string, to?: string, 
/**
 * Folder hoặc collection sẽ nhận, khi chuyển trong cùng một workspace.
 */
into?: string, };

export type NewLink = { name: string, place: string, };

export type NextRuns = { cron: string, 
/**
 * Rỗng là múi giờ của máy.
 */
timezone: string, };

export type NoParams = Record<symbol, never>;

export type NodesParams = { ids: Array<string>, };

/**
 * Tham số của phương thức không cần tham số.
 */
export type Nothing = Record<symbol, never>;

export type OmissionNote = { "code": "itemNotWritten", kind: string, } | { "code": "broken", path: string, why: string, } | { "code": "inheritsFrom", base: string, } | { "code": "environmentLook" } | { "code": "environmentDescription" } | { "code": "status", status: string, } | { "code": "savedRuns", names: string, } | { "code": "attachedEnvironments" } | { "code": "sharedHeaders" } | { "code": "ownProxy" } | { "code": "headerPresets", names: string, } | { "code": "tags", names: string, } | { "code": "unknownKeys", names: string, } | { "code": "ownSyntax", names: string, } | { "code": "vaultInText", names: string, } | { "code": "vaultPointers", names: string, } | { "code": "postmanAuth", kind: string, reason: string, } | { "code": "link" } | { "code": "linkOutside" } | { "code": "savedBodies", count: number, } | { "code": "baseline" } | { "code": "oldUrlRules" } | { "code": "attachment", path: string, } | { "code": "authNotWritten", kind: string, } | { "code": "awsNeedsVsCode" } | { "code": "restClientSkipsEnvFiles" } | { "code": "requestScripts" } | { "code": "sharedScripts" } | { "code": "requestChecks" } | { "code": "sharedChecks" } | { "code": "readerMayNotKnow", names: string, } | { "code": "examplesNotWritten" } | { "code": "bodyMarks" } | { "code": "binaryPart", name: string, } | { "code": "loginOutside" } | { "code": "environmentsOutside" } | { "code": "protoFiles", names: string, };

export type OnTaken = "keep" | "replace";

export type OneCall = { run: number, seq: number, 
/**
 * Người dùng vừa bấm xem giá trị đã che.
 */
open?: boolean, };

export type OnePassword = { signIn: OnePasswordSignIn, 
/**
 * Địa chỉ hoặc ID tài khoản, khi máy có nhiều tài khoản.
 */
account: string, };

export type OnePasswordSignIn = "app" | "serviceAccount";

export type OpenWorkspace = { path: string, };

export type OpenedHistory = { request: SentRequest, 
/**
 * `false` khi body của response không được lưu, do cài đặt hoặc do quá lớn.
 */
bodySaved: boolean, report: SendReport, };

export type OpenedRun = { entry: RunEntry, setup: RunSetup, items: Array<RunItemInfo>, 
/**
 * `null` khi còn đang chạy.
 */
summary: RunSummary | null, };

/**
 * Một lựa chọn để giao diện vẽ ra mà không cần biết nó dùng làm gì. Tên hiện cho người dùng do giao
 * diện đặt theo `id`, vì giao diện có nhiều ngôn ngữ.
 */
export type OptionSpec = { id: string, } & ({ "type": "toggle", default: boolean, } | { "type": "number", default: number, max: number, } | { "type": "choice", default: string, values: Array<string>, } | { "type": "text", default: string, });

export type Origin = "environment" | "collection" | "globals" | "vault" | "dataset";

export type OtherApp = "insomnia" | "thunderClient" | "bruno";

/**
 * Một mục đang soạn, loại nào cũng được, cho những việc làm trước khi gửi hay nối.
 */
export type Outgoing = { doc: Doc, 
/**
 * Mục đã lưu mà tài liệu là bản đang sửa.
 */
item?: string, 
/**
 * Folder hoặc collection mà mục chưa lưu nằm trong đó.
 */
parent?: string, environment?: string, 
/**
 * ID của bản nháp khi mục chưa lưu, để lịch sử biết các lần gửi nào là của cùng một tab.
 */
draft?: string, 
/**
 * Giá trị gõ thử cho biến chưa khai báo ở đâu. Chỉ dùng cho lần gửi này, không ghi lại.
 */
trials?: { [key in string]: string }, 
/**
 * Câu trả lời cho các biến dạng `{{?Mã OTP}}`. Không ghi lại.
 */
answers?: { [key in string]: string }, };

export type OutlineNode = { kind: Kind, name: string, 
/**
 * Chỉ có ở request.
 */
method: string | null, children: Array<OutlineNode>, };

/**
 * Giá trị riêng của một biến không bí mật.
 */
export type OwnValue = { name: string, value: JsonValue, 
/**
 * Trạng thái "script đã xóa biến"; `value` khi đó không được dùng.
 */
removed: boolean, };

/**
 * Màu của app đang dùng, để trang không lạc lõng.
 */
export type PageTheme = { dark: boolean, background: string, surface: string, text: string, border: string, accent: string, };

/**
 * Chữ của trang theo ngôn ngữ app đang dùng.
 */
export type PageWords = { title: string, error: string, blocked: string, blockedWhy: string, broken: string, 
/**
 * Đứng trước số dòng của mẫu bị lỗi.
 */
line: string, };

export type Pair = { name: string, value: string, 
/**
 * Giao diện che giá trị này tới khi người dùng bấm xem.
 */
secret: boolean, };

/**
 * Một cấp chứa request, và những gì request được hưởng từ cấp đó.
 */
export type ParentLevel = { id: string, kind: Kind, name: string, headers: Array<Field>, auth: AuthDoc | null, scripts: Scripts, checks: Array<CheckDoc>, settings: SendSettings, };

export type ParseCurl = { text: string, };

export type ParsedCurl = { requests: Array<RequestDoc>, notes: Array<CurlNote>, };

export type PartChange = { 
/**
 * Khóa trong file, như `headers` hay `body`.
 */
part: string, kind: PartChangeKind, 
/**
 * Dòng hay mục con bị đổi: tên header, biến, ví dụ, khóa cài đặt.
 */
name: string | null, 
/**
 * Số dòng chữ khác nhau, với những mục là chữ nhiều dòng.
 */
lines: number | null, };

export type PartChangeKind = "added" | "removed" | "changed";

/**
 * Một phần của body `multipart/form-data`.
 */
export type PartDoc = { name: string, type: PartKind, value: string, files: Array<string>, 
/**
 * Nội dung file ở dạng base64, khi collection mang sẵn nội dung thay vì đường dẫn.
 * Đã chọn file trên máy thì bỏ qua.
 */
content: string, contentType: string, fileName: string, description: string, enabled: boolean, };

export type PartKind = "text" | "file";

export type PartOf = "source" | "view";

export type PasswordKind = "userpass" | "ldap" | "okta";

export type PasteCookies = { 
/**
 * Nội dung header `Cookie`, hoặc một hay nhiều dòng `Set-Cookie`.
 */
text: string, 
/**
 * Dùng cho những cookie không tự ghi tên miền.
 */
domain: string, };

export type PastedCookies = { 
/**
 * Có chỗ sai thì chưa thêm gì cả.
 */
problem: CookieProblem | null, done: AddedCookies | null, };

export type PathPart = string | number;

export type PatternId = { id: string, };

export type PatternTrial = { matches: Array<SampleMatch>, workspaces: Array<TriedWorkspace>, };

/**
 * Cách viết nội dung thành chữ.
 */
export type PayloadKind = "text" | "json" | "xml" | "html" | "base64" | "hex";

export type Peek = { 
/**
 * Link mời hoặc địa chỉ gõ tay.
 */
text: string, };

/**
 * Địa chỉ này là server nào, trước khi gõ mật khẩu vào.
 */
export type Peeked = { address: string, 
/**
 * Vân tay để ghim, dạng hex. `null` khi chứng chỉ được hệ điều hành tin.
 */
pin: string | null, 
/**
 * Vân tay vừa thấy mà không link mời nào xác nhận: người dùng phải tự so.
 */
unconfirmed: boolean, 
/**
 * Tên server này đã được thêm từ trước.
 */
known: string | null, 
/**
 * Có khi nơi này tự xưng là một server đã biết mà không có gì chứng minh.
 */
moved: MovedServer | null, };

/**
 * Phần đầu của một lần gửi cũ, đủ để đọc lướt mà không nạp nó vào khung response.
 */
export type PeekedSend = { 
/**
 * `null` khi không nhận được response.
 */
status: number | null, reason: string, 
/**
 * Vì sao không nhận được response.
 */
error: string | null, elapsed: number, 
/**
 * Header cộng body như đã đi qua mạng.
 */
received: number, 
/**
 * `false` khi body không được lưu, do cài đặt hoặc do quá lớn.
 */
saved: boolean, 
/**
 * Những dòng đầu của body. `null` khi body không phải là chữ hoặc không được lưu.
 */
text: string | null, 
/**
 * Body còn nữa sau `text`.
 */
more: boolean, };

export type Phase = "off" | "idle" | "working" | "offline" | "signedOut" | "paused" | "stopped";

/**
 * Nơi mục đang soạn lấy biến, xác thực, script.
 */
export type Place = { 
/**
 * Mục đã lưu mà tài liệu là bản đang sửa.
 */
item?: string, 
/**
 * Folder hoặc collection mà mục chưa lưu nằm trong đó.
 */
parent?: string, environment?: string, 
/**
 * ID của bản nháp khi mục chưa lưu, để lịch sử biết các lần gửi nào là của cùng một tab.
 */
draft?: string, 
/**
 * Giá trị gõ thử cho biến chưa khai báo ở đâu. Chỉ dùng cho lần gửi này, không ghi lại.
 */
trials?: { [key in string]: string }, 
/**
 * Câu trả lời cho các biến dạng `{{?Mã OTP}}`. Không ghi lại.
 */
answers?: { [key in string]: string }, };

export type PlaceWorkspace = { id: string, path: string, };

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

export type PlainPart = "header" | "param" | "auth" | "url" | "body" | "formField" | "scriptBefore" | "scriptAfter" | "check" | "example" | "variable" | "message" | "proxy" | "text";

export type PlainSecret = { item: string, 
/**
 * Đường đi tới phần tử.
 */
name: string, 
/**
 * JSON pointer của ô trong phần tử.
 */
pointer: string, part: PlainPart, 
/**
 * Tên của header, tham số, biến, ví dụ hay body đã lưu; trống khi loại ô đã đủ nói.
 */
field: string, 
/**
 * Chỗ bí mật bắt đầu trong ô, để cất được bằng `scan.move`. Thiếu khi chỉ nhận ra theo tên ô.
 */
from?: number, };

export type Point = { mock: string, 
/**
 * Biến địa chỉ gốc mà request dùng.
 */
variable: string, 
/**
 * Môi trường đang dùng, để môi trường mới vẫn có các biến khác của nó.
 */
base?: string, };

/**
 * ID request, mã trả về, mili giây, kết quả.
 */
export type PointItem = [string, number | null, number, PointOutcome];

/**
 * Một lượt của monitor kết thúc ra sao.
 */
export type PointOutcome = "passed" | "failed" | "error" | "timedOut" | "blocked" | "stopped" | "missed" | "offline" | "slept";

export type Pointed = { environment: string, name: string, };

/**
 * Cổng muốn dùng đang bị chương trình khác giữ.
 */
export type PortBusy = { port: number, 
/**
 * `null` khi không biết chương trình nào.
 */
holder: string | null, };

export type Presence = "ready" | "missing" | "broken" | "slow";

export type PresetHit = { preset: HeaderPreset, hits: Array<SearchHit>, };

export type Preview = { server: string, 
/**
 * Workspace có sẵn trên server. Bỏ trống là tạo mới.
 */
workspace?: string, };

export type PreviewHeader = { name: string, value: string, secret: boolean, 
/**
 * App tự thêm, người dùng không gõ.
 */
auto: boolean, 
/**
 * Đi thay cho dòng cùng tên mà người dùng đã gõ.
 */
replaces: boolean, };

export type PreviewRunRows = { from: RunRows, 
/**
 * Bản đang sửa của dataset. Thiếu thì đọc file.
 */
doc?: DatasetDoc, environment?: string, };

/**
 * Request sẽ được gửi, chưa chạy script.
 */
export type PreviewView = { method: string, url: string, headers: Array<PreviewHeader>, 
/**
 * Header app đã tự thêm nếu không có dòng cùng tên mà người dùng gõ.
 */
shadowed: Array<PreviewHeader>, body: BodyPreview, warnings: Array<string>, 
/**
 * Vì sao request này chưa gửi được.
 */
error: string | null, };

export type ProfileStatus = { 
/**
 * Khóa phải đổi từ một phiên đăng nhập, chứ không ghi sẵn trong file.
 */
needsLogin: boolean, region: string | null, 
/**
 * Phiên AWS CLI đã đăng nhập sẵn sống tới lúc nào.
 */
cliUntil: number | null, };

export type ProviderView = { authUrl: string | null, tokenUrl: string | null, deviceUrl: string | null, scopes: Array<string>, wantsClientInBody: boolean, };

/**
 * Proxy riêng của một collection hoặc folder. Tên đăng nhập và mật khẩu nên là `{{biến}}`.
 */
export type ProxyChoice = { "mode": "direct" } | { "mode": "custom", url: string, username?: string, password?: string, };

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

export type Pulled = { 
/**
 * Số commit mới.
 */
commits: number, 
/**
 * Số phần tử hai bên cùng sửa mà app đã tự ghép.
 */
merged: number, 
/**
 * Số chỗ còn chờ người dùng chọn.
 */
conflicts: number, };

export type PurgeItems = { ids: Array<string>, };

export type Pushed = { branch: string, remote: string, };

export type PutBack = { places: Array<Placed>, brought?: Brought, };

export type PutCookie = { cookie: CookieDraft, 
/**
 * Cookie đang được sửa. Trống là thêm mới.
 */
replaces?: CookieSlot, };

export type QuestionView = { id: string, item: string, kind: string, name: string, 
/**
 * Những phần hai bên sửa khác nhau.
 */
fields: Array<string>, 
/**
 * Người ở phía bên kia chỗ đụng. Trống khi không biết.
 */
by: string, 
/**
 * Ai viết bản đang dùng và ai viết bản kia, theo những gì máy này biết.
 */
currentBy: Who, otherBy: Who, 
/**
 * Lúc file của bản đang dùng được ghi lần cuối ở máy này, mili giây.
 */
currentAt: number | null, 
/**
 * Lúc máy này nghe tới chỗ đụng.
 */
at: number, 
/**
 * Bản đang nằm trong file, dạng YAML.
 */
current: string, 
/**
 * Bản đang dùng với những phần đụng nhau thay bằng của bên kia.
 */
other: string, 
/**
 * Có giá trị bị che nếu không xin hiện. Đang hiện thì vẫn đúng, để còn che lại được.
 */
hidden: boolean, 
/**
 * Từng chỗ hai bản khác nhau, theo thứ tự trong file.
 */
spots: Array<SpotView>, };

export type ReadBytes = { id: string, from: number, count: number, };

export type ReadData = { 
/**
 * Tuyệt đối, hoặc tính từ thư mục workspace.
 */
path: string, };

export type ReadDatasetRow = { result: string, index: number, };

export type ReadDatasetRows = { result: string, 
/**
 * Số thứ tự của cột dùng để xếp.
 */
sort?: number, descending: boolean, 
/**
 * Chỉ giữ những dòng có chứa chữ này.
 */
filter: string, from: number, count: number, };

export type ReadDatasetShape = { id: string, doc?: DatasetDoc, };

export type ReadDatasetText = { id: string, };

export type ReadDatasetUsage = { id: string, doc?: DatasetDoc, 
/**
 * ID của một nguồn hoặc một view; bỏ trống là cả dataset.
 */
part?: string, };

export type ReadEvents = { view: ViewOf, 
/**
 * Chỉ lấy loại này.
 */
kind?: string, 
/**
 * Chỉ lấy sự kiện có chứa chữ này trong loại, id hoặc dữ liệu.
 */
filter: string, from: number, count: number, };

export type ReadIncoming = { id: string, };

export type ReadLog = { log: string, filter?: MessageFilter, from: number, count: number, };

export type ReadMessage = { log: string, seq: number, limit?: number, };

/**
 * Cách đọc file, chỉ ghi những gì khác với cái app tự đoán.
 */
export type ReadOptions = { csv?: CsvOptions, json?: JsonOptions, sheet?: string, 
/**
 * Số dòng đầu sheet bỏ qua trước dòng tên cột.
 */
skip?: number, 
/**
 * Ép kiểu của cột thay cho kiểu đoán được.
 */
columns?: { [key in string]: ColumnKind }, };

export type ReadPart = { view: ViewOf, index: number, };

export type ReadPoints = { id: string, 
/**
 * Mili giây, tính cả mốc này.
 */
from?: number, 
/**
 * Mili giây, không tính mốc này.
 */
to?: number, 
/**
 * Chỉ những lượt cũ hơn lượt có ID này.
 */
before?: number, limit?: number, outcomes?: Array<PointOutcome>, triggers?: Array<RunTrigger>, 
/**
 * Chỉ những lượt có request này.
 */
request?: string, };

export type ReadResponse = { id: string, 
/**
 * Phần thụt vào của mỗi cấp. Có thì trả về bản đã làm đẹp, nếu đọc được nội dung.
 */
indent?: string, };

export type ReadRow = { view: ViewOf, index: number, };

export type ReadRows = { run: number, 
/**
 * Bắt đầu từ `seq` này.
 */
from: number, limit: number, };

export type ReadSettings = { 
/**
 * Cài đặt đang dùng, thay bằng những mục có trong file. Chưa có gì được lưu.
 */
settings: AppSettings, 
/**
 * Những mục có trong file mà bản app này không hiểu.
 */
skipped: Array<string>, };

export type ReadSources = { 
/**
 * Do giao diện đặt, để hủy được trong lúc còn đang đọc.
 */
id: string, sources: Array<ImportSource>, };

export type ReadTable = { view: ViewOf, 
/**
 * Số thứ tự của cột dùng để xếp.
 */
sort?: number, descending: boolean, 
/**
 * Chỉ giữ những dòng có chứa chữ này.
 */
filter: string, from: number, count: number, };

export type ReadTail = { id: string, 
/**
 * Byte đầu tiên muốn đọc, lấy từ `next` của lần trước.
 */
from: number, };

export type ReadTemplate = { id: string, language: TemplateLanguage, };

export type ReadTerminals = { 
/**
 * Số `next` nhận được lần trước của từng terminal. Terminal không có ở đây được gửi lại từ đầu.
 */
seen: { [key in string]: number }, };

export type ReadTrash = { id: string, 
/**
 * Phần tử nằm trong đó.
 */
item: string, };

/**
 * Một chỗ trong chữ của cách nhìn, như trong khung soạn thảo.
 */
export type ReadValue = { view: ViewOf, 
/**
 * Tính từ 1.
 */
line: number, 
/**
 * Số đơn vị UTF-16 đứng trước trong dòng.
 */
column: number, };

export type ReadVaultFile = { path: string, password?: string, };

export type ReadView = { view: ViewOf, };

/**
 * Những gì đã chuyển. Giao diện giữ lại để hoàn tác.
 */
export type Receipt = { 
/**
 * Thư mục của khu nháp và của workspace nhận.
 */
from: string, to: string, items: Array<MovedItems>, monitors: Array<string>, 
/**
 * File dữ liệu của dataset đã chép sang.
 */
data: Array<DataCopy>, 
/**
 * File định nghĩa gRPC và code dùng chung của mock đã chép sang.
 */
files: Array<string>, history: Array<number>, runs: Array<number>, drafts: Array<string>, tokens: Array<string>, 
/**
 * Nháp mất collection định lưu vào vì collection ở lại: ID nháp và ID collection.
 */
orphaned: Array<[string, string]>, environments: Array<string>, 
/**
 * Tên chủ của giá trị bí mật trước và sau khi chuyển.
 */
owners: Array<[string, string]>, 
/**
 * ID của những mock trước và sau khi chuyển.
 */
mocks: Array<[string, string]>, 
/**
 * Biến toàn cục đã thêm vào workspace nhận.
 */
globals: Array<string>, 
/**
 * Mẫu header đã thêm vào workspace nhận.
 */
presets: Array<string>, cookies: Array<CookieSlot>, };

export type Reconcile = { id: string, 
/**
 * Bản trong file lúc người dùng bắt đầu sửa.
 */
base: Doc, mine: Doc, };

export type Reconciled = { 
/**
 * Đã ghép mọi thay đổi không đụng nhau. Chỗ đụng nhau thì giữ bản của người dùng.
 */
doc: Doc, 
/**
 * Tên những phần hai bên sửa khác nhau. Trống là ghép xong, không phải hỏi ai.
 */
conflicts: Array<string>, 
/**
 * Bản đang nằm trong file.
 */
theirs: Doc, revision: string, };

export type RecoveryCode = { 
/**
 * Chỉ hiện ra đúng lần này, app không giữ lại.
 */
code: string, };

export type RefusedCookieView = { name: string, reason: string, };

export type Relink = { id: string, 
/**
 * Request sẽ làm bản gốc.
 */
to: string, };

export type Relocate = { ids: Array<string>, place: Spot, 
/**
 * Chép theo những biến của collection cũ mà chỗ mới chưa có.
 */
bring?: boolean, };

/**
 * Một workspace trên server.
 */
export type RemoteSpace = { id: string, 
/**
 * `null` khi chỉ được xem vài phần tử trong đó.
 */
name: string | null, items: number, canEdit: boolean, };

export type RemoteView = { name: string, url: string, };

/**
 * Một phần tử đã biến mất khỏi máy, đang chờ người dùng trả lời.
 */
export type Removal = { id: string, 
/**
 * Loại phần tử trong cây, hoặc `monitor`, `file`.
 */
kind: string, name: string, };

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

export type RemoveCookies = { slots: Array<CookieSlot>, };

export type RemoveDraft = { id: string, window?: string, };

export type RemoveItems = { ids: Array<string>, };

export type RemovePreset = { id: string, };

export type RemoveTokens = { ids: Array<string>, };

export type RemoveWorkspace = { id: string, 
/**
 * Xóa cả thư mục, hay chỉ những thứ do app tạo ra.
 */
whole: boolean, };

export type RemovedItems = { 
/**
 * ID trong thùng rác, để hoàn tác.
 */
trash: Array<string>, 
/**
 * Số bản liên kết ở nơi khác đã được tách ra thành request riêng.
 */
detached: number, };

export type RemovedPreset = { preset: HeaderPreset, at: number, };

export type RenameDatasetSource = { doc: DatasetDoc, source: string, name: string, };

export type RenameItem = { id: string, name: string, };

export type RenameScenario = { mock: string, from: string, to: string, };

export type RenameVariable = { 
/**
 * Nơi khai báo biến: environment, collection hoặc `globals`.
 */
scope: string, name: string, 
/**
 * Tên mới. Chưa có thì chỉ tìm nơi dùng.
 */
to?: string, 
/**
 * Những nơi khác cũng có biến cùng tên mà người dùng chọn đổi luôn.
 */
others: Array<string>, drafts: Array<EditedDoc>, };

export type Renamed = { items: Array<RenamedItem>, 
/**
 * Số chỗ đã đổi, không tính nơi khai báo.
 */
total: number, 
/**
 * Gửi lại bằng `variables.undoRename` để hoàn tác.
 */
undo: string, };

/**
 * Một phần tử vừa đổi, để giao diện đưa vào tab đang mở.
 */
export type RenamedItem = { id: string, 
/**
 * Bản đang sửa sau khi đổi. `null` khi phần tử không có gì chưa lưu.
 */
draft: Doc | null, 
/**
 * Bản vừa ghi ra file. `null` khi phần tử chưa có file.
 */
saved: SavedCopy | null, };

export type RenamedVariable = { scope: string, from: string, to: string, };

export type ReplaceParams = { scope: SearchScope, with: string, 
/**
 * Dấu của kết quả người dùng đã xem.
 */
stamp: string, 
/**
 * Những chỗ người dùng đã bỏ chọn.
 */
skip: Array<SkippedItem>, };

export type ReplacePlan = { hits: number, 
/**
 * Số phần tử sẽ ghi thẳng ra file.
 */
saved: number, 
/**
 * Số phần tử đang có thay đổi chưa lưu, chỉ đổi trong bản đang sửa.
 */
unsaved: number, warnings: Array<ReplaceWarning>, 
/**
 * Những biến sẽ đổi tên ở nơi khai báo. Những nơi đang dùng chúng không đổi theo.
 */
renamed: Array<RenamedVariable>, };

/**
 * Điều sẽ hỏng sau khi thay.
 */
export type ReplaceProblem = "brokenJson" | "emptyName" | "emptyAddress" | "emptyVariable" | "sameVariable";

/**
 * Nội dung trước khi thay, kèm bản vừa ghi để biết sau đó có ai sửa tiếp không.
 */
export type ReplaceUndo = { id: string, doc: Doc, revision: string, };

export type ReplaceWarning = { id: string, name: string, problem: ReplaceProblem, };

export type Replaced = { hits: number, 
/**
 * Bản đang sửa sau khi thay, để giao diện đưa vào tab đang mở.
 */
drafts: Array<ReplacedItem>, undo: Array<ReplaceUndo>, };

export type ReplacedItem = { id: string, doc: Doc, };

/**
 * Phần của một địa chỉ repo mà người dùng được đổi trước khi chép.
 */
export type RepoAddress = { branch: string, folder: string, };

export type RepoBranches = { 
/**
 * Nhánh được chép khi không chọn gì.
 */
default: string | null, branches: Array<string>, };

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
savedBodies: Array<SavedBody>, scripts: Scripts, checks: Array<CheckDoc>, settings: SendSettings, examples: Array<ExampleDoc>, };

/**
 * Response nằm dưới request, nằm bên phải, hay tùy bề ngang còn lại.
 */
export type RequestLayout = "rows" | "columns" | "auto";

export type RequestMetrics = { id: string, 
/**
 * Rỗng khi request không còn trong workspace.
 */
name: string, runs: number, failed: number, median: number | null, p95: number | null, };

export type RequestPage = { url: string, 
/**
 * `false` khi chỉ biết trang của repo, người dùng phải tự bấm tạo yêu cầu gộp ở đó.
 */
isForm: boolean, };

export type ResizeTerminal = { id: string, cols: number, rows: number, };

export type ResolveConflict = { key: string, 
/**
 * Bên được chọn cho từng trường đụng nhau.
 */
choices: { [key in string]: ConflictSide }, 
/**
 * Lấy cả bản của một bên, kể cả khi bên đó là đã xóa.
 */
side?: ConflictSide, };

export type ResponseId = { 
/**
 * `SendReport.id`.
 */
id: string, };

export type ResponseSettings = { 
/**
 * Thử đọc body như JSON trước, bất kể server khai loại gì.
 */
jsonFirst: boolean, 
/**
 * Link mở từ response mang theo header của request, chỉ khi cùng máy chủ.
 */
keepLinkHeaders: boolean, };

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
decodeError: string | null, 
/**
 * Có khi body không trọn.
 */
cut: CutView | null, };

export type RestoreBranch = { name: string, head: string, upstream: string | null, 
/**
 * When set, the remote branch was deleted too and has to be pushed back at this commit.
 */
remoteHead: string | null, job: string, };

export type RestoreCookies = { 
/**
 * Bỏ những cookie này trước, dùng khi hoàn tác một lần thêm.
 */
remove: Array<CookieSlot>, cookies: Array<CookieView>, };

export type RestoreFile = { 
/**
 * Đường dẫn tính từ gốc workspace.
 */
path: string, };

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

export type RestoreParams = { items: Array<ReplaceUndo>, 
/**
 * Vẫn đưa về phần còn lại khi có phần tử đã được sửa tiếp.
 */
skipChanged: boolean, };

export type RestoreVersion = { item: string, reference: string, 
/**
 * Chỉ đưa về những phần này, ví dụ `body`. Bỏ trống là cả phần tử.
 */
parts?: Array<string>, };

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

export type RestoredCollection = { changed: number, };

export type RetestParams = { 
/**
 * Request đang soạn, với script vừa sửa.
 */
request: Compose, 
/**
 * Kết quả của lần gửi có response cần kiểm tra.
 */
report: SendReport, };

export type Reverted = { 
/**
 * Số phần tử đã về như cũ.
 */
restored: number, 
/**
 * ID những phần tử đã được sửa hay bị xóa sau khi thay, nên không đụng tới.
 */
changed: Array<string>, };

export type RevokeCookies = { owner: string, host: string, };

export type RevokeGrant = { workspace: string, owner: string, };

export type RowOutcome = "passed" | "failed" | "error" | "skipped";

export type Rows = { rows: Array<CheckDoc>, 
/**
 * Ví dụ của request, cho dòng "giống ví dụ đã lưu".
 */
examples: Array<ExampleDoc>, };

/**
 * Số vòng nhiều hơn số dòng thì các vòng sau lấy gì.
 */
export type RunBeyond = "last" | "loop" | "stop";

/**
 * Body của response nào được giữ lại để xem.
 */
export type RunBodies = "all" | "failed" | "none";

export type RunCertificate = { host: string, subject: string, 
/**
 * Mili giây từ 1970.
 */
validTo: number, expired: boolean, };

export type RunCommand = { 
/**
 * Lệnh phải chạy từ thư mục này.
 */
folder: string, command: string, gaps: Array<RunCommandGap>, };

/**
 * Điều mà lệnh này làm khác với khi chạy trong app.
 */
export type RunCommandGap = { "kind": "secrets", variables: Array<string>, } | { "kind": "localValues", variables: Array<string>, } | { "kind": "questions", names: Array<string>, variables: Array<string>, } | { "kind": "presets", names: Array<string>, } | { "kind": "vault", names: Array<string>, 
/**
 * Script còn đọc những mục mà tên chỉ biết được lúc chạy.
 */
unlisted: boolean, } | { "kind": "vaultScripts" } | { "kind": "aws", profiles: Array<string>, } | { "kind": "logins", requests: Array<string>, } | { "kind": "together" } | { "kind": "split" } | { "kind": "cookies" } | { "kind": "proxy" } | { "kind": "certificates" } | { "kind": "dataOutside" };

export type RunComparison = { 
/**
 * Lần chạy được đem ra so.
 */
other: RunEntry, 
/**
 * Trước đạt, giờ hỏng. Là `seq` trong lần chạy này.
 */
broken: Array<number>, 
/**
 * Trước hỏng, giờ đạt. Là `seq` trong lần chạy này.
 */
fixed: Array<number>, 
/**
 * Chậm đi nhiều nhất đứng đầu.
 */
slower: Array<SlowerItem>, };

/**
 * Cách chạy một collection, một folder hay vài request.
 */
export type RunConfig = { name: string, 
/**
 * ID của folder và request được chạy. Trống là cả collection.
 */
items: Array<string>, 
/**
 * ID của những request bị bỏ dấu chọn.
 */
skip: Array<string>, 
/**
 * ID của các request theo thứ tự chạy. Trống là theo thứ tự trong cây.
 */
order: Array<string>, 
/**
 * Chỉ chạy request mang một trong các nhãn này, hoặc nằm trong folder mang nhãn đó.
 */
tags: Array<string>, 
/**
 * Bỏ qua request mang một trong các nhãn này.
 */
skipTags: Array<string>, 
/**
 * `null` là theo môi trường đang bật, chuỗi trống là không dùng môi trường nào.
 */
environment: string | null, 
/**
 * `null` là theo số dòng của file dữ liệu.
 */
iterations: number | null, 
/**
 * File CSV hoặc JSON. Nằm trong workspace thì là đường dẫn tính từ thư mục workspace.
 */
data: string, 
/**
 * Thay cho `data`: mỗi vòng một dòng của view.
 */
rows: RunRows | null, beyond: RunBeyond, 
/**
 * Nghỉ giữa hai request.
 */
delayMs: number, stop: RunStop, 
/**
 * Số lần gửi lại một request bị hỏng.
 */
retryTimes: number, retryWaitMs: number, 
/**
 * Mã 400 trở lên cũng tính là hỏng và phải gửi lại.
 */
retryOnErrorStatus: boolean, 
/**
 * Giới hạn cho cả lần chạy, 0 là không giới hạn.
 */
timeoutMs: number, 
/**
 * Số vòng chạy cùng lúc.
 */
threads: number, 
/**
 * ID của những folder và request không phụ thuộc nhau, nên chạy cùng lúc được trong một vòng.
 */
together: Array<string>, 
/**
 * Như `together` nhưng chọn bằng nhãn.
 */
togetherTags: Array<string>, cookies: RunCookies, 
/**
 * Các vòng chạy cùng lúc dùng chung một kho cookie.
 */
threadsShareCookies: boolean, 
/**
 * Giữ những gì script đổi trong biến sau khi chạy xong.
 */
keepVariables: boolean, bodies: RunBodies, 
/**
 * Địa chỉ gốc nào được mock trả lời thay trong lần chạy.
 */
mocks: Array<RunMock>, };

export type RunCookies = "shared" | "own";

export type RunCounts = { 
/**
 * Số request định chạy, tính cả các vòng. Script đổi đường đi thì số đã xong có thể khác.
 */
planned: number, done: number, passed: number, failed: number, 
/**
 * Không nhận được response.
 */
errors: number, skipped: number, 
/**
 * Số request có lời nhắc của engine.
 */
warned: number, tests: number, testsFailed: number, };

export type RunData = { 
/**
 * Đường dẫn nên ghi nhớ: tính từ thư mục workspace khi file nằm trong đó.
 */
path: string, columns: Array<string>, 
/**
 * Những dòng đầu, mỗi ô một giá trị theo `columns`. `null` là dòng đó không có ô này.
 */
rows: Array<Array<JsonValue | null>>, total: number, 
/**
 * Dòng CSV đầu tiên có số ô khác số cột, và có bao nhiêu dòng như vậy.
 */
uneven: UnevenLines | null, };

export type RunDatasetQuery = { id: string, doc?: DatasetDoc, what: DatasetWhat, params: Array<unknown>, environment?: string, job: string, };

export type RunDatum = { name: string, value: string, };

/**
 * Một lần chạy trong danh sách.
 */
export type RunEntry = { id: number, at: number, name: string, 
/**
 * ID của collection, folder và request được chọn để chạy.
 */
targets: Array<string>, environment: string | null, environmentName: string, source: RunSource, state: RunState, 
/**
 * Mili giây.
 */
elapsed: number, counts: RunCounts, 
/**
 * ID monitor đã chạy lần này, `null` khi người dùng tự chạy.
 */
monitor: string | null, 
/**
 * Vì sao monitor chạy.
 */
trigger: RunTrigger | null, };

export type RunFormat = "json" | "junit" | "html" | "csv" | "har";

export type RunId = { run: number, };

export type RunIds = { runs: Array<number>, };

export type RunItemId = { run: number, seq: number, };

/**
 * Một request trong danh sách của lần chạy.
 */
export type RunItemInfo = { 
/**
 * `null` khi file nhập vào không cho biết.
 */
id: string | null, name: string, method: string, 
/**
 * Tên collection, rồi tới các folder từ ngoài vào trong.
 */
path: Array<string>, };

export type RunItemView = { report: SendReport, lines: Array<RunLine>, 
/**
 * `false` khi response có body mà không được giữ, do cách chạy hoặc do quá lớn.
 */
bodySaved: boolean, 
/**
 * Dòng dữ liệu của vòng, đã che. Trống khi lần chạy không có dữ liệu.
 */
data: Array<RunDatum>, };

/**
 * Một dòng console của một request trong lần chạy.
 */
export type RunLine = { "type": "log", level: Level, values: Array<JsonValue>, } | { "type": "warning", text: string, } | { "type": "sent", source: TrafficSource, method: string, url: string, status: number | null, elapsed: number, error: string | null, } | { "type": "retried", attempt: number, problem: string, } | { "type": "more", count: number, };

/**
 * Một địa chỉ gốc được trỏ vào mock.
 */
export type RunMock = { 
/**
 * Địa chỉ gốc như ghi trong request, ví dụ `{{baseUrl}}`.
 */
url: string, 
/**
 * ID của mock.
 */
mock: string, 
/**
 * Trống là kịch bản mặc định của mock.
 */
scenario: string, };

export type RunParams = { 
/**
 * Để dừng bằng `scan.stop` và nhận ra tin báo tiến độ.
 */
job: string, 
/**
 * Thư mục những workspace cần quét. Thiếu là mọi workspace trên máy.
 */
roots?: Array<string>, };

/**
 * Một chỗ cần chạy: request nào, ở vòng nào.
 */
export type RunPick = { item: string, iteration: number, };

export type RunProblem = { text: string, count: number, 
/**
 * `seq` của dòng gặp lỗi này đầu tiên.
 */
first: number, };

/**
 * Một request đã chạy xong trong một vòng, đủ để vẽ một dòng.
 */
export type RunRow = { 
/**
 * Thứ tự chạy xong, bắt đầu từ 0 và không bỏ số nào.
 */
seq: number, 
/**
 * Bắt đầu từ 0.
 */
iteration: number, 
/**
 * Vị trí trong danh sách request của lần chạy.
 */
item: number, outcome: RowOutcome, status: number | null, 
/**
 * Mili giây chờ server, không tính script.
 */
elapsed: number, size: number, 
/**
 * Số test đạt. Test bị bỏ qua không tính vào đây và cả vào `tests`.
 */
passed: number, tests: number, 
/**
 * Lớn hơn 1 khi đã phải gửi lại.
 */
attempt: number, warnings: number, 
/**
 * Lý do hỏng đầu tiên.
 */
problem: string | null, };

/**
 * Dòng dữ liệu lấy từ một view của dataset trong workspace.
 */
export type RunRows = { 
/**
 * ID của dataset.
 */
dataset: string, 
/**
 * ID hoặc tên view; của nguồn thì là mọi dòng của nguồn.
 */
view: string, 
/**
 * Giá trị cho các `?` trong view, được có biến.
 */
params: Array<string>, };

export type RunRowsPreview = { columns: Array<string>, rows: Array<Array<string>>, total: number, };

export type RunSettings = { 
/**
 * Số lần chạy collection được giữ lại.
 */
keep: number, };

/**
 * Cách một lần chạy đã được chạy, đủ để chạy lại y như cũ.
 */
export type RunSetup = { config: RunConfig, 
/**
 * Chỉ chạy những chỗ này. Trống là chạy hết.
 */
only: Array<RunPick>, iterations: number, };

export type RunSize = { 
/**
 * Số lượt gửi dự tính.
 */
requests: number, iterations: number, };

/**
 * Lần chạy này từ đâu ra.
 */
export type RunSource = "app" | "cli" | "newman" | "postman";

export type RunState = "running" | "completed" | "stopped" | "stoppedOnFailure" | "timedOut" | "interrupted";

/**
 * Khi nào thì thôi chạy tiếp.
 */
export type RunStop = "never" | "onFailure" | "onError";

export type RunSummary = { 
/**
 * `null` khi không có request nào nhận được response.
 */
times: RunTimes | null, buckets: Array<TimeBucket>, 
/**
 * `seq` của những dòng chậm nhất, chậm nhất đứng đầu.
 */
slowest: Array<number>, 
/**
 * Lỗi giống nhau gom làm một, nhiều nhất đứng đầu.
 */
problems: Array<RunProblem>, 
/**
 * Chứng chỉ của server đã hết hạn hoặc sắp hết.
 */
certificates: Array<RunCertificate>, 
/**
 * Tổng số byte body đã nhận.
 */
received: number, 
/**
 * Số body không giữ lại vì quá lớn hoặc đã giữ quá nhiều.
 */
bodiesDropped: number, 
/**
 * Vì sao một phần kết quả không ghi được xuống đĩa.
 */
writeError: string | null, 
/**
 * Vì sao lần chạy phải dừng giữa chừng.
 */
stoppedBy: string | null, };

/**
 * Mili giây.
 */
export type RunTimes = { min: number, average: number, median: number, p90: number, p95: number, p99: number, max: number, };

/**
 * Vì sao một monitor chạy.
 */
export type RunTrigger = "schedule" | "manual" | "cli";

export type SameName = { scope: string, name: string, kind: Kind, };

export type SampleField = { name: string, value: string, };

export type SampleMatch = { 
/**
 * Vị trí tính theo đơn vị UTF-16.
 */
from: number, to: number, };

export type SampleOf = { request: string, environment?: string, };

export type SampleParams = { 
/**
 * Cổng của lần trước. Còn trống thì dùng lại, để request đã lưu vẫn nối được.
 */
port?: number, };

export type SampleServer = { 
/**
 * Ví dụ `http://127.0.0.1:52011`. Thêm `/hello` thì câu trả lời bằng tiếng Anh.
 */
url: string, };

export type SampleTable = { 
/**
 * `SendReport.id`.
 */
id: string, 
/**
 * Tiêu đề hai cột khi body không phải danh sách.
 */
name: string, value: string, };

/**
 * Mọi giá trị trông như bí mật đã được che, vì chọn chỗ thì chỉ cần tên.
 */
export type SampleView = { 
/**
 * `null` khi không nhận được response, xem `error`.
 */
status: number | null, error: string | null, 
/**
 * `null` khi body không phải JSON hoặc quá lớn.
 */
body: JsonValue | null, headers: Array<SampleField>, cookies: Array<SampleField>, };

export type SaveConsole = { path: string, 
/**
 * Các dòng đang hiện, ở dạng chữ.
 */
text: string, };

export type SaveDatasetText = { id: string, text: string, revision: string, };

export type SaveDraft = { id: string, draft: JsonValue, window?: string, };

export type SaveEmbedded = { path: string, 
/**
 * Dạng base64. Không phải base64 thì ghi nguyên chữ, vì lúc gửi cũng vậy.
 */
content: string, };

export type SaveFile = { path: string, text: string, revision: string, };

export type SaveItem = { id: string, doc: Doc, 
/**
 * Bản đang sửa. Bỏ trống là ghi đè dù file đã đổi.
 */
revision?: string, };

export type SaveLog = { log: string, 
/**
 * Trống là mọi tin khớp `filter`.
 */
seq?: number, filter?: MessageFilter, path: string, };

export type SaveMonitor = { 
/**
 * Trống là tạo mới.
 */
id?: string, doc: MonitorDoc, revision?: string, 
/**
 * Bật trên máy này. Monitor mới mà không nói thì bật.
 */
enable?: boolean, 
/**
 * `true` là chỉ chạy những request đang có, `false` là luôn theo collection. Không nói thì chỉ
 * chốt khi người dùng tự xếp thứ tự.
 */
pin?: boolean, };

export type SavePattern = { pattern: CustomPattern, };

export type SavePreset = { 
/**
 * ID trống là mẫu mới.
 */
preset: HeaderPreset, 
/**
 * Chỗ đứng của mẫu mới, để đưa lại mẫu vừa xóa vào đúng chỗ cũ.
 */
at?: number, };

export type SaveRecoveryCode = { path: string, 
/**
 * Cả nội dung file, để lời dặn trong đó theo đúng ngôn ngữ đang dùng.
 */
text: string, };

/**
 * Không có `view` và `text` thì ghi đúng từng byte của body.
 */
export type SaveResponse = { id: string, path: string, 
/**
 * Ghi chữ của cách nhìn này, bằng UTF-8.
 */
view?: ViewOf, 
/**
 * Ghi chữ này thay cho body.
 */
text?: string, 
/**
 * Phần đứng trước body: dòng trạng thái và các header.
 */
head?: string, };

export type SaveTemplate = { 
/**
 * Collection sẽ thành mẫu.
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
 * Tên những chỗ đã được bỏ trống vì trông như bí mật.
 */
blanked: Array<string>, };

/**
 * Một phần tử vừa được đổi, để giao diện đưa vào tab đang mở.
 */
export type ScanChange = { id: string, draft: Doc | null, saved: ScanSavedDoc | null, };

export type ScanCheck = { findings: Array<ScanFinding>, 
/**
 * Vì sao danh sách bỏ qua của workspace không đọc được.
 */
problem: string | null, };

export type ScanCommit = { mode: ScanMode, findings: Array<ScanFinding>, 
/**
 * Tên những phần tử có chỗ bị nhắc. Chú thích của phần tử thì không có tên, chỉ có đường dẫn.
 */
names: { [key in string]: string }, };

export type ScanCommitParams = { 
/**
 * Những mục sắp commit, như ở `git.commit`.
 */
keys: Array<string>, };

/**
 * Độ chắc đây là bí mật, chắc nhất đứng cuối.
 */
export type ScanConfidence = "low" | "medium" | "high" | "certain";

export type ScanExample = { name: string, pointer: string, field: string, };

/**
 * Một chỗ nghi là bí mật, không kèm giá trị.
 */
export type ScanFinding = { 
/**
 * ID của phần tử, hoặc đường dẫn của file được xét nguyên văn.
 */
item: string, 
/**
 * Trống khi file được xét nguyên văn, lúc đó app không sửa hộ được.
 */
pointer: string, 
/**
 * Vị trí trong ô, tính theo đơn vị UTF-16.
 */
from: number, to: number, 
/**
 * Mã loại, như `github-pat` hay `field`.
 */
rule: string, 
/**
 * Tên nhà cung cấp hoặc tên mẫu riêng, trống ở các loại chung.
 */
label: string, confidence: ScanConfidence, masked: string, 
/**
 * Tên header, tham số hay biến của ô.
 */
field: string, };

export type ScanHistory = { 
/**
 * Số workspace nằm trong Git đã xem.
 */
workspaces: number, 
/**
 * Số giá trị khác nhau thấy trong lịch sử.
 */
found: number, 
/**
 * Những workspace không xem được, kèm lý do.
 */
failed: Array<string>, stopped: boolean, };

/**
 * Một phần tử cần xét.
 */
export type ScanItem = { id: string, 
/**
 * Bản đang sửa, dùng thay cho bản trong file.
 */
doc?: Doc, 
/**
 * Chỗ sẽ lưu, khi phần tử chưa có file.
 */
parent?: string, };

export type ScanLeft = { item: string, name: string, pointer: string, };

export type ScanMode = "auto" | "warn" | "block" | "off";

export type ScanMoved = { moved: Array<MovedSecret>, items: Array<ScanChange>, 
/**
 * Những chỗ còn giữ giá trị, người dùng phải tự sửa.
 */
left: Array<ScanLeft>, 
/**
 * Đưa lại bằng `scan.undo`.
 */
undo: string, };

export type ScanPlace = { workspace: string, 
/**
 * Thư mục của workspace, để mở hoặc làm việc với nó.
 */
root: string, workspaceName: string, item: string, name: string, pointer: string, from: number, to: number, field: string, ignored: boolean, };

export type ScanReport = { values: Array<ScanValue>, workspaces: Array<ScanWorkspace>, };

export type ScanSavedDoc = { doc: Doc, revision: string, };

export type ScanSettings = { mode: ScanMode, inGit: boolean, 
/**
 * Có xét mỗi khi lưu không.
 */
active: boolean, };

/**
 * Chỉ ra một chỗ tìm được mà không cần nhắc lại giá trị.
 */
export type ScanSpotRef = { item: string, pointer: string, from: number, };

/**
 * Người dùng đã làm gì với một giá trị.
 */
export type ScanStatus = "new" | "stored" | "revoked" | "ignored" | "accepted";

export type ScanSummary = { 
/**
 * Số workspace đã quét.
 */
workspaces: number, 
/**
 * Số phần tử đã quét.
 */
items: number, 
/**
 * Số chỗ nghi ngờ, không tính những chỗ đã được bỏ qua.
 */
places: number, 
/**
 * Những workspace quét không được trọn vẹn, kèm lý do.
 */
failed: Array<string>, stopped: boolean, };

export type ScanUndone = { items: Array<ScanChange>, 
/**
 * ID những phần tử đã được sửa tiếp nên để nguyên.
 */
changed: Array<string>, };

export type ScanValue = { key: string, status: ScanStatus, reason: string, rule: string, label: string, confidence: ScanConfidence, masked: string, 
/**
 * Từng được commit, nên còn phải thu hồi khóa.
 */
committed: boolean, 
/**
 * Trang quản lý khóa của nhà cung cấp.
 */
manage: string | null, firstSeen: number, lastSeen: number, places: number, 
/**
 * ID những workspace đang có giá trị này.
 */
workspaces: Array<string>, 
/**
 * Một trong những chỗ đó. Giá trị che hết thì chỉ nhờ chỗ mới phân biệt được.
 */
example: ScanExample | null, };

export type ScanWorkspace = { id: string, root: string, name: string, 
/**
 * Khu nháp: giao diện tự đặt tên theo ngôn ngữ.
 */
scratch: boolean, 
/**
 * Lần quét cả workspace gần nhất.
 */
at: number | null, items: number, places: number, };

/**
 * Khi nào thì chạy.
 */
export type Schedule = { 
/**
 * Năm ô kiểu cron. Trống là chỉ chạy khi được gọi.
 */
cron: string, 
/**
 * Tên múi giờ như `Asia/Ho_Chi_Minh`. Trống là múi giờ của máy.
 */
timezone: string, missed: Missed, };

export type ScopeId = { scope: string, };

/**
 * Những gì sẽ đi theo nếu tạo workspace từ khu nháp.
 */
export type ScratchContents = { 
/**
 * `null` khi chưa có khu nháp.
 */
path: string | null, collections: number, mocks: number, 
/**
 * Gồm cả những request chưa lưu đã có gì đó bên trong.
 */
requests: number, environments: number, datasets: number, headerPresets: number, sends: number, 
/**
 * Request chưa lưu và chữ sửa dở.
 */
drafts: number, 
/**
 * Có thứ người dùng tự tạo ra, đáng để giữ.
 */
something: boolean, };

export type ScriptPhase = "beforeRequest" | "afterResponse";

export type ScriptProblem = { phase: ScriptPhase, owner: string, ownerId: string | null, line: number | null, name: string, message: string, stack: string | null, };

export type Scripts = { beforeRequest: string, afterResponse: string, };

/**
 * Bản đang sửa của một phần tử, dùng thay cho bản trong file.
 */
export type SearchDraft = { id: string, doc: Doc, 
/**
 * Chỗ sẽ lưu, khi phần tử chưa có file.
 */
parent?: string, };

/**
 * Danh sách trống là không lọc.
 */
export type SearchFilter = { places: Array<SearchPlace>, methods: Array<string>, tags: Array<string>, 
/**
 * Chỉ tìm trong collection hoặc folder này.
 */
within?: string, };

export type SearchHit = { place: SearchPlace, 
/**
 * JSON pointer của ô trong tài liệu, ví dụ `/headers/0/value`.
 */
pointer: string, 
/**
 * Tên của những thứ chứa ô này, ví dụ tên của ví dụ đã lưu rồi tên header.
 */
names: Array<string>, 
/**
 * Dòng trong ô, tính từ 1. `null` khi ô chỉ có một dòng.
 */
line: number | null, 
/**
 * Vị trí trong ô, tính theo đơn vị UTF-16 như chuỗi của JavaScript.
 */
from: number, to: number, before: string, text: string, after: string, 
/**
 * Chữ sẽ nằm ở đây sau khi thay.
 */
next: string | null, 
/**
 * Nằm trong ô bí mật: chỉ nói là có khớp, các đoạn chữ và vị trí đều trống.
 */
secret: boolean, };

export type SearchItem = { id: string, kind: Kind, name: string, 
/**
 * Tên các cấp chứa phần tử, collection đứng đầu.
 */
path: Array<string>, method: string | null, 
/**
 * Có thay đổi chưa lưu, nên thay chữ sẽ không ghi vào file.
 */
unsaved: boolean, hits: Array<SearchHit>, 
/**
 * Số chỗ khớp, kể cả những chỗ không nằm trong `hits`.
 */
total: number, };

export type SearchParams = { 
/**
 * Để hủy bằng `search.cancel` khi người dùng gõ tiếp.
 */
search: string, scope: SearchScope, 
/**
 * Có thì mỗi chỗ khớp kèm chữ sau khi thay.
 */
with?: string, };

/**
 * Loại chỗ, cũng là thứ người dùng lọc theo.
 */
export type SearchPlace = "name" | "address" | "params" | "headers" | "body" | "scripts" | "docs" | "tags" | "examples" | "auth" | "variables" | "checks";

export type SearchQuery = { text: string, 
/**
 * Phân biệt hoa thường.
 */
case: boolean, 
/**
 * Phân biệt dấu tiếng Việt.
 */
marks: boolean, word: boolean, regex: boolean, };

export type SearchResult = { items: Array<SearchItem>, total: number, totalItems: number, 
/**
 * Số chỗ thay được. Ô bí mật chỉ báo là có khớp chứ không thay.
 */
replaceable: number, 
/**
 * ID những phần tử có đoạn chữ mà biểu thức chính quy phải thử quá lâu nên bị bỏ qua.
 */
skipped: Array<string>, 
/**
 * ID những phần tử có file hỏng nên không tìm được.
 */
unread: Array<string>, 
/**
 * Không tính vào các con số ở trên.
 */
presets: Array<PresetHit>, 
/**
 * Gửi lại khi thay, để chắc rằng đang thay đúng những gì người dùng đã xem.
 */
stamp: string, };

export type SearchScope = { query: SearchQuery, filter: SearchFilter, drafts: Array<SearchDraft>, };

/**
 * Các biến bí mật của một collection, một môi trường hay của biến toàn cục.
 */
export type SecretsOf = { item: string, name: string, variables: Array<string>, };

export type Selection = { 
/**
 * ID của collection, folder, request và môi trường (`globals` là biến toàn cục). Bỏ trống là cả
 * workspace.
 */
items?: Array<string>, format: string, options?: Record<string, JsonValue>, 
/**
 * Ghi cả giá trị của biến bí mật.
 */
secrets?: boolean, 
/**
 * Ghi giá trị riêng của máy này thay cho giá trị chung.
 */
localValues?: boolean, };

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
 * Phần riêng của một lời gọi gRPC.
 */
grpc: GrpcResult | null, 
/**
 * Mọi lượt đi về, kể cả chuyển hướng và lượt hỏi đường để đăng nhập.
 */
hops: Array<HopView>, tests: Array<TestView>, scriptErrors: Array<ScriptProblem>, warnings: Array<string>, 
/**
 * Tên các biến có trong request mà chưa nơi nào khai báo.
 */
missingVariables: Array<string>, visualizer: VisualizerView | null, 
/**
 * Những lần giá trị trong két bị giữ lại, kể cả với request do script gửi.
 */
barred: Array<BarredView>, 
/**
 * Script không lấy được mục trong két vì két đang khóa. Request thì vẫn có thể đã gửi xong.
 */
lockedScript: boolean, 
/**
 * Giá trị từ kho ngoài đã cũ mà server từ chối, nên đã được bỏ để lần sau lấy lại.
 */
stale: Array<StaleSecret>, 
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
keepAuthorization: boolean | null, sendReferer: boolean | null, urlRules: UrlRules | null, encodeUrl: boolean | null, useCookies: boolean | null, 
/**
 * Gửi body cả với GET, HEAD và các method thường không có body.
 */
alwaysSendBody: boolean | null, 
/**
 * Chấp nhận response viết sai chuẩn HTTP.
 */
lenientParsing: boolean | null, serverCipherOrder: boolean | null, timeoutMs: number | null, 
/**
 * `None` là theo cấp trên, rồi tới proxy của app.
 */
proxy?: ProxyChoice, 
/**
 * `TLSv1`, `TLSv1_1`, `TLSv1_2`, `TLSv1_3`.
 */
disabledTls: Array<string>, ciphers: Array<string>, 
/**
 * Tên viết thường của các header app không được tự thêm.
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
 * Dòng của tin trong danh sách. Trống khi tin bị giữ lại.
 */
seq: number | null, 
/**
 * Biến không thay được, đã gửi nguyên `{{tên}}`.
 */
missing: Array<string>, 
/**
 * Mục trong két không được tới máy này, nên tin không được gửi.
 */
barred: BarredView | null, };

/**
 * Request của một lần gửi, đủ để gửi lại hay lưu vào collection.
 */
export type SentRequest = { entry: HistoryEntry, 
/**
 * Như lúc bấm gửi, còn nguyên `{{biến}}`.
 */
doc: RequestDoc, 
/**
 * Folder hoặc collection chứa request lúc gửi.
 */
parent: string | null, 
/**
 * `false` khi không mở được phần mã hóa, nên mật khẩu gõ thẳng trong `doc` chỉ còn là `****`.
 */
exact: boolean, };

export type ServerId = { server: string, };

export type ServerRef = { id: string, name: string, address: string, };

export type ServerView = { id: string, name: string, address: string, 
/**
 * Vân tay chứng chỉ đang ghim, dạng hex, để đăng nhập lại không cần link mời.
 */
pin: string | null, 
/**
 * `null` khi đã đăng xuất.
 */
account: Account | null, 
/**
 * Tên những workspace trên máy này đang nối với server.
 */
workspaces: Array<string>, };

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

export type SetMockState = { mock: string, session: string, key: string, 
/**
 * Bỏ trống là xóa khóa này.
 */
value?: unknown, };

export type SetMode = { mode: SyncMode, };

export type SetPassword = { password: string, 
/**
 * Mật khẩu đang dùng hoặc mã khôi phục, khi két đã có mật khẩu.
 */
current?: string, };

export type SetScanMode = { mode: ScanMode, };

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

export type SetValues = { scope: string, values: Array<OwnValue>, };

export type SetVaultValue = { id: string, value: string, };

export type SettingsChange = { 
/**
 * Chỉ những mục người dùng vừa đổi, để không đè lên mục mà cửa sổ khác vừa đổi.
 */
change: Partial<AppSettings>, };

export type SettingsPath = { path: string, };

export type ShowChange = { key: string, 
/**
 * Hiện cả giá trị bí mật gõ thẳng vào request.
 */
reveal: boolean, };

export type ShowCommand = { targets: Array<string>, config: RunConfig, environment?: string, 
/**
 * Ghi thêm báo cáo JUnit cho CI đọc.
 */
junit: boolean, };

export type ShowExample = { example: ExampleDoc, };

export type ShowInConsole = { on: boolean, };

export type ShowVersion = { item: string, reference: string, 
/**
 * Hiện cả giá trị bí mật gõ thẳng vào request.
 */
reveal: boolean, };

export type Shown = { 
/**
 * Hiện cả giá trị bí mật gõ thẳng vào.
 */
reveal: boolean, };

export type ShownChange = { change: FileChange, old: string, new: string, yaml: boolean, hidden: boolean, };

/**
 * Một bản của phần tử, cạnh bản ngay trước nó và bản đang có.
 */
export type ShownVersion = { 
/**
 * Dạng YAML. `null` khi lúc đó chưa có, hoặc đã bị xóa.
 */
before: string | null, after: string | null, current: string | null, 
/**
 * Khác gì giữa bản này và bản đang có.
 */
since: Array<PartChange>, hidden: boolean, };

export type SignIn = { address: string, pin: string | null, login: string, password: string, 
/**
 * Giữ đăng nhập trên máy này.
 */
stay: boolean, };

export type SkippedItem = { id: string, 
/**
 * Không có là bỏ qua cả phần tử.
 */
hits?: Array<HitPlace>, };

/**
 * Một dòng không dùng được.
 */
export type SkippedLine = { line: number, reason: string, };

export type SkippedSecret = { name: string, reason: string, };

export type SlowerItem = { 
/**
 * Vị trí trong danh sách request của lần chạy này.
 */
item: number, 
/**
 * Trung bình, tính bằng mili giây.
 */
before: number, now: number, };

/**
 * Chỗ code khác với request, hoặc còn thiếu gì đó mới chạy được.
 */
export type SnippetNote = { "kind": "problem", text: string, } | { "kind": "missing", names: Array<string>, } | { "kind": "secrets", names: Array<string>, } | { "kind": "masked" } | { "kind": "loginMasked", login: string, } | { "kind": "loginUnfilled", login: string, } | { "kind": "loginUnsupported", login: string, } | { "kind": "loginFetched", login: string, } | { "kind": "loginExpires", login: string, } | { "kind": "scripts" } | { "kind": "cookies", names: Array<string>, } | { "kind": "embedded", names: Array<string>, } | { "kind": "unchosen", names: Array<string>, } | { "kind": "files", folder: string, } | { "kind": "gap", gap: Gap, };

export type SnippetParams = { request: Compose, target: string, options?: { [key in string]: JsonValue }, 
/**
 * Thay biến bằng giá trị. Tắt thì mọi `{{biến}}` để nguyên.
 */
resolve: boolean, 
/**
 * Cho giá trị bí mật vào code.
 */
secrets: boolean, };

/**
 * Một ngôn ngữ cùng thư viện của nó.
 */
export type SnippetTarget = { id: string, language: string, library: string, 
/**
 * Tên bộ tô màu của khung soạn.
 */
highlight: string, options: Array<OptionSpec>, };

export type SnippetView = { code: string, notes: Array<SnippetNote>, 
/**
 * Request chưa có địa chỉ nên `code` trống.
 */
blank: boolean, };

export type SocketClosed = { code: number | null, reason: string, by: SocketEnd, };

/**
 * Cách giữ kết nối. Mục nào trống thì app dùng mặc định: không có subprotocol, không nối lại, mỗi
 * lần nối lại cách nhau 5 giây và một tin lớn nhất 64 MB.
 */
export type SocketConnection = { protocols: Array<string>, reconnectAttempts: number | null, reconnectIntervalMs: number | null, maxMessageMb: number | null, };

export type SocketEnd = "app" | "server" | "lost" | "fault" | "tooBig";

/**
 * Ping server gửi tới. Chúng không thành dòng tin.
 */
export type SocketHeartbeat = { pings: number, 
/**
 * Lần gần nhất, mili giây từ 1970.
 */
last: number | null, };

export type SocketMessage = { type: PayloadKind, text: string, };

export type SocketName = { session: string, };

/**
 * Lần nối lại đang đợi.
 */
export type SocketRetry = { attempt: number, of: number, 
/**
 * Lúc sẽ nối, mili giây từ 1970.
 */
at: number, };

export type SocketState = "connecting" | "open" | "waiting" | "closed";

/**
 * Một phiên như giao diện thấy.
 */
export type SocketView = { session: string, 
/**
 * Tài liệu đã dùng để nối.
 */
doc: WebSocketDoc, state: SocketState, 
/**
 * Subprotocol server chọn.
 */
protocol: string | null, 
/**
 * Lúc nối được, mili giây từ 1970.
 */
since: number | null, 
/**
 * Địa chỉ đang nối, đã che bí mật lấy từ két.
 */
url: string | null, 
/**
 * Lần bắt tay gần nhất.
 */
report: SendReport | null, retry: SocketRetry | null, closed: SocketClosed | null, heartbeat: SocketHeartbeat, 
/**
 * Tăng dần theo mỗi lần báo. Câu trả lời và sự kiện đi hai đường nên có thể tới lệch thứ tự: bản
 * mang số nhỏ hơn là bản cũ.
 */
step: number, };

export type SourceDoc = { id: string, 
/**
 * Tên bảng trong SQL.
 */
name: string, kind: SourceKind, 
/**
 * Tính từ thư mục workspace; file nằm ngoài workspace thì là đường dẫn đầy đủ.
 */
path: string, csv?: CsvOptions, json?: JsonOptions, sheet?: string, 
/**
 * Số dòng đầu sheet bỏ qua trước dòng tên cột.
 */
skip?: number, 
/**
 * Ép kiểu của cột thay cho kiểu đoán được.
 */
columns?: { [key in string]: ColumnKind }, };

export type SourceKind = "file";

export type SourceShape = { id: string, status: SourceStatus, message: string | null, columns: Array<DatasetColumn>, 
/**
 * `null` khi chưa nạp.
 */
rows: number | null, 
/**
 * Số dòng lệch ô.
 */
ragged: number, size: number, 
/**
 * File nằm trong workspace, nên máy khác cũng có.
 */
inside: boolean, 
/**
 * Đường dẫn đầy đủ trên máy này.
 */
file: string, 
/**
 * Lúc nạp, tính bằng mili giây từ 1970.
 */
loadedAt: number | null, };

export type SourceStatus = "ready" | "notLoaded" | "missing" | "broken" | "untrusted";

/**
 * Chỗ đặt phần tử. Thiếu `index` là cuối danh sách, thiếu `parent` là cấp ngoài cùng.
 */
export type Spot = { parent?: string, index?: number, };

export type SpotDetail = { key: string, text: string, };

export type SpotSide = { text: string, syntax: SpotSyntax, 
/**
 * Dòng đang bị tắt.
 */
off: boolean, 
/**
 * Những ô khác của dòng đó, khi hai bản khác nhau ở đó.
 */
more: Array<SpotDetail>, };

export type SpotSyntax = "text" | "json" | "xml" | "html" | "javascript" | "graphql" | "yaml";

export type SpotView = { 
/**
 * Đưa lại cho `sync.answer` và `sync.mixed`.
 */
key: string, 
/**
 * Phần của tài liệu, như `headers` hay `body`.
 */
part: string, 
/**
 * Mục con của phần đó, như `beforeRequest` của `scripts`.
 */
inner: string | null, 
/**
 * Dòng của danh sách, theo tên người dùng đặt.
 */
row: string | null, 
/**
 * `null` là bản đó không có chỗ này.
 */
current: SpotSide | null, other: SpotSide | null, };

/**
 * Một giá trị đã bỏ khỏi bộ đệm vì server từ chối request mang nó.
 */
export type StaleSecret = { 
/**
 * Tên mục trong két.
 */
name: string, 
/**
 * Đã giữ bao lâu, mili giây.
 */
age: number, };

export type StarWorkspace = { id: string, starred: boolean, };

export type Start = { mock: string, 
/**
 * Cho máy khác trong mạng gọi, chỉ cho lần chạy này.
 */
lan?: boolean, };

export type StartRun = { 
/**
 * ID của collection, folder và request sẽ chạy.
 */
targets: Array<string>, config: RunConfig, 
/**
 * Môi trường đang bật, dùng khi `config` không chọn môi trường riêng.
 */
environment?: string, 
/**
 * Chỉ chạy những chỗ này, ví dụ những chỗ hỏng của lần trước.
 */
only?: Array<RunPick>, 
/**
 * Câu trả lời cho các câu của `run.questions`. Không ghi lại.
 */
answers?: { [key in string]: string }, };

export type StartTerminal = { cols: number, rows: number, };

export type States = { app: { [key in string]: JsonValue }, 
/**
 * Trống khi chưa mở workspace nào.
 */
workspace: { [key in string]: JsonValue }, };

/**
 * Người dùng phải làm gì để đăng nhập một kết nối.
 */
export type Step = "browser" | "device" | "code" | "password" | "token" | "secretId";

export type Stop = { send: string, };

export type StopParams = { job: string, };

export type StopReason = "removals" | "gone" | "failed";

export type StopRun = { run: number, };

export type StreamEvent = { 
/**
 * Thứ mấy trong response, tính từ 0.
 */
index: number, kind: string, id: string, data: string, 
/**
 * `data` chỉ là phần đầu.
 */
cut: boolean, 
/**
 * Mili giây server xin chờ trước khi nối lại.
 */
retry: number | null, 
/**
 * Kết nối đóng khi sự kiện này chưa gửi xong.
 */
unfinished: boolean, 
/**
 * Về sau header bao nhiêu mili giây. `null` khi không biết.
 */
at: number | null, };

export type SuggestUrls = { text: string, limit: number, 
/**
 * Loại của mục đang mở: địa chỉ HTTP không dùng được cho WebSocket. Trống là request HTTP.
 */
kind?: Kind, 
/**
 * ID của mục đang mở, để không gợi ý chính nó.
 */
except?: string, };

export type SuggestedRequest = { 
/**
 * Còn nguyên `{{biến}}`, kể cả khi gợi ý đến từ lịch sử.
 */
doc: RequestDoc, 
/**
 * Nơi request đó lấy biến và xác thực. `null` khi nó đứng riêng hoặc nơi đó không còn.
 */
parent: string | null, };

export type Switch = { mock: string, scenario: string, 
/**
 * Chỉ cho lần chạy này, không ghi vào file.
 */
faults?: MockFaults, };

export type SwitchBranch = { name: string, 
/**
 * Tạo nhánh mới từ chỗ đang đứng.
 */
create: boolean, };

export type SyncChoice = { "type": "keep" } | { "type": "take", main: string, rest: string, };

/**
 * Một file sinh ra khác bản đang có.
 */
export type SyncFile = { 
/**
 * Đường dẫn tính từ thư mục của mock.
 */
name: string, current: string, generated: string, };

export type SyncListen = "auto" | "poll";

export type SyncMock = { mock: string, 
/**
 * Bỏ trống là tự sinh lại khi được phép.
 */
how?: SyncChoice, };

export type SyncMode = "auto" | "manual";

/**
 * Code của mock so với nguồn.
 */
export type SyncState = { "state": "current" } | { "state": "updated" } | { "state": "edited" } | { "state": "failed", message: string, };

export type TableCell = { kind: TableCellKind, text: string, 
/**
 * `text` chỉ là phần đầu.
 */
cut: boolean, };

export type TableCellKind = "missing" | "word" | "text" | "nested";

export type TablePage = { columns: Array<string>, 
/**
 * Số dòng khi chưa lọc.
 */
rows: number, 
/**
 * Số dòng còn lại sau khi lọc.
 */
found: number, page: Array<TableRow>, };

export type TableRow = { 
/**
 * Dòng thứ mấy trong bản gốc, tính từ 0.
 */
index: number, cells: Array<TableCell>, };

export type Tail = { turn: number, text: string, next: number, 
/**
 * Còn chữ chưa đọc.
 */
more: boolean, };

export type Take = "skip" | "add" | "replace";

export type TakeDataFile = { path: string, 
/**
 * Tên file trong workspace, mặc định là tên đang có.
 */
name?: string, };

export type TakeGlobals = "skip" | "missing" | "overwrite";

export type TakeSuggestion = { source: UrlSource, };

export type Targets = { targets: Array<string>, };

export type Template = "project" | "testing" | "playground";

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

/**
 * Thứ tiếng của mẫu có sẵn. Chỉ giao diện biết nó đang hiện tiếng nào, vì người dùng có thể chọn theo
 * hệ điều hành.
 */
export type TemplateLanguage = "vi" | "en";

export type TemplateUsed = { id: string, 
/**
 * File định nghĩa mà workspace đã có với nội dung khác nên được giữ nguyên.
 */
kept: Array<string>, };

export type TemplateView = { name: string, about: string, ask: Array<Blank>, tree: ItemTree, };

export type TerminalInfo = { id: string, 
/**
 * Tên shell, kèm số khi mở nhiều cái giống nhau.
 */
name: string, 
/**
 * Có lệnh đang chạy, nên chữ gõ vào là gõ cho lệnh đó.
 */
busy: boolean, };

export type TerminalNews = { parts: Array<TerminalPart>, 
/**
 * Các terminal trong `seen` không còn nữa.
 */
gone: Array<string>, };

export type TerminalPart = { id: string, name: string, 
/**
 * Base64, vì một phần có thể dừng giữa một chữ có dấu.
 */
data: string, next: number, 
/**
 * Đã mất một đoạn ở trước, phải xóa màn hình rồi mới vẽ tiếp.
 */
lost: boolean, 
/**
 * Mã thoát khi shell đã xong.
 */
exit: number | null, };

export type TestState = "passed" | "failed" | "skipped";

export type TestView = { name: string, state: TestState, message: string | null, phase: ScriptPhase, 
/**
 * Tên collection, folder hoặc request chứa script.
 */
owner: string, 
/**
 * `null` khi không rõ là nơi nào, ví dụ hai nơi trùng tên.
 */
ownerId: string | null, 
/**
 * Dòng làm test hỏng, tính từ 1.
 */
line: number | null, 
/**
 * Do một dòng trong bảng Kiểm tra sinh ra, không phải do người dùng viết.
 */
check: boolean, 
/**
 * `CheckLine.key` của dòng đó.
 */
row: string | null, };

export type ThemeChoice = "system" | "light" | "dark";

export type TimeBucket = { 
/**
 * Chậm nhất trong cột này, tính cả nó. `null` là không có giới hạn.
 */
to: number | null, count: number, };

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
certificates: Array<CertificateView>, 
/**
 * Có khi server hỏi chứng chỉ client.
 */
client: ClientAuthView | null, };

export type ToCode = { 
/**
 * Những gì code không làm như mock cũ.
 */
warnings: Array<string>, };

export type TokenDetails = { token: TokenView, 
/**
 * Phần đọc được khi token là JWT.
 */
access: JwtView | null, idToken: JwtView | null, };

export type TokenFor = { 
/**
 * Chỉ phần xác thực, chỗ đứng và môi trường của nó được dùng.
 */
request: Compose, };

export type TokenFrom = { "type": "provider", 
/**
 * Tên cách lấy như trong file.
 */
grant: string, host: string, } | { "type": "request", request: string, } | { "type": "aws", host: string, } | { "type": "unknown" };

export type TokenOf = { id: string, };

/**
 * Request này có token để gửi chưa. Không gọi mạng.
 */
export type TokenStatus = { 
/**
 * Cùng cách lấy, cái đang dùng có `active`.
 */
tokens: Array<TokenView>, 
/**
 * Vì sao chưa lấy token được.
 */
problem: string | null, 
/**
 * Các biến chưa có giá trị.
 */
missing: Array<string>, 
/**
 * App tự nghe được câu trả lời ở địa chỉ callback đang điền.
 */
listens: boolean, 
/**
 * Có khi khóa AWS lấy từ một profile trên máy.
 */
profile: ProfileStatus | null, };

/**
 * Giá trị thật, chỉ xin khi người dùng bấm hiện hoặc sao chép.
 */
export type TokenValues = { access: string, idToken: string | null, refresh: string | null, };

/**
 * Một token trong danh sách. Không kèm giá trị.
 */
export type TokenView = { id: string, 
/**
 * Đang được dùng cho mọi request có cùng cách lấy token.
 */
active: boolean, name: string, from: TokenFrom, 
/**
 * Token của ai, khi trong token có ghi.
 */
account: string | null, scope: string | null, 
/**
 * Mili giây từ 1970.
 */
obtainedAt: number, 
/**
 * `null` là không rõ.
 */
expiresAt: number | null, 
/**
 * Lấy được cái mới mà không cần ai đăng nhập.
 */
canRefresh: boolean, hasIdToken: boolean, hasRefreshToken: boolean, };

/**
 * Ai gây ra lượt gửi.
 */
export type TrafficSource = "request" | "login" | "script" | "nested" | "token";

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
 * Environment chép theo. Cái nào nơi nhận đã có thì để nguyên cái của nơi nhận. Bỏ trống là
 * những environment mà các environment trong `ids` lấy biến từ đó.
 */
environments?: Array<string>, 
/**
 * Những bản đang sửa ở workspace đang mở: bản chép lấy đúng chữ người dùng đang thấy. Chuyển
 * thì không dùng, vì giao diện đã hỏi lưu trước.
 */
drafts?: Array<EditedDoc>, };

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
detached: number, secrets: Array<LeftVariables>, 
/**
 * File định nghĩa gRPC và code dùng chung của mock vừa chép sang, để hoàn tác thì bỏ lại đúng chúng.
 */
files: Array<string>, 
/**
 * Những file như vậy mà nơi nhận đã có với nội dung khác, nên giữ bản ở đó.
 */
kept: Array<string>, };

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
export type TrashItem = { id: string, 
/**
 * ID của phần tử lúc còn trong cây.
 */
item: string, kind: Kind, name: string, 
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
workspacePath: string | null, 
/**
 * `null` khi người dùng tự xóa ở máy này.
 */
reason: TrashReason | null, };

/**
 * Vì sao đồng bộ cất một thứ đi.
 */
export type TrashReason = { "why": "remote", by: string, } | { "why": "unseen" };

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
 * Chỉ có ở collection: ID những environment được ghim vào nó, cái đầu là mặc định.
 */
environments?: Array<string>, 
/**
 * Chỉ có ở environment: ID environment mà nó lấy thêm biến.
 */
extends?: string, 
/**
 * Chỉ có ở dataset: nguồn và view, để gợi ý và ô chọn khỏi phải hỏi thêm.
 */
parts?: Array<DatasetPart>, 
/**
 * Chỉ có ở mock.
 */
mock?: MockNode, 
/**
 * Vì sao không đọc được file. Phần tử hỏng vẫn hiện để người dùng sửa.
 */
problem: FileProblem | null, };

export type TreeStep = { item: string, name: string, kind: Kind, method: string | null, step: TreeStepKind, 
/**
 * Những phần sẽ đổi ở thứ được đưa về bản cũ.
 */
parts: Array<PartChange>, };

export type TreeStepKind = "bringBack" | "revert" | "remove";

export type TreeView = { 
/**
 * ID theo thứ tự hiện trong sidebar.
 */
collections: Array<string>, environments: Array<string>, datasets?: Array<string>, mocks: Array<string>, nodes: { [key in string]: TreeNode }, };

export type TriedPlace = { 
/**
 * Số ký tự của giá trị. Giá trị thì không trả về. `null` khi còn phải chọn một trường.
 */
length: number | null, 
/**
 * Tên các trường của tài liệu ở chỗ này.
 */
fields: Array<string>, 
/**
 * Chỗ viết dạng đủ.
 */
place: string, };

export type TriedWorkspace = { name: string, 
/**
 * Số chỗ khớp.
 */
count: number, 
/**
 * Vài chỗ khớp, đã che.
 */
examples: Array<string>, 
/**
 * Vì sao không quét thử được.
 */
problem: string | null, };

export type TroubleKind = "missing" | "file" | "sql" | "refused" | "connect" | "login" | "tls" | "tunnel" | "timeout" | "stopped" | "tooBig" | "other";

export type TrustDataFile = { path: string, };

export type TryPattern = { pattern: CustomPattern, 
/**
 * Đoạn chữ người dùng dán vào để thử.
 */
sample?: string, 
/**
 * Thư mục của những workspace cần quét thử.
 */
roots?: Array<string>, };

export type TryPlace = { store: string, place: string, };

export type Unabsorb = { receipt: Receipt, };

export type UndoId = { undo: string, };

export type UndoParams = { 
/**
 * Thư mục của workspace đã cất, thiếu là workspace đang mở.
 */
root?: string, token: string, 
/**
 * Bản đang sửa của mọi phần tử khác với file.
 */
drafts: Array<ScanItem>, };

export type UndoRename = { undo: string, drafts: Array<EditedDoc>, };

export type UndoTransfer = { from?: string, to?: string, created: Array<string>, trash: Array<string>, files?: Array<string>, };

/**
 * Bản đang sửa sau khi hoàn tác.
 */
export type UndoneItem = { id: string, draft: Doc | null, doc: Doc | null, revision: string | null, };

export type UnevenLines = { first: number, count: number, };

export type UnlockVault = { 
/**
 * Mật khẩu, hoặc mã khôi phục khi `recovery`.
 */
words: string, recovery: boolean, };

export type UpdateWorkspace = { 
/**
 * Bỏ trống là workspace đang mở.
 */
id?: string, name?: string, description?: string, 
/**
 * Chuỗi trống là không chọn sẵn môi trường nào.
 */
environment?: string, };

export type UploadDataFile = { 
/**
 * Cùng ID cho mọi mẩu của một file.
 */
id: string, name: string, offset: number, 
/**
 * Nội dung mẩu này, dạng base64.
 */
data: string, };

/**
 * Bộ xử lý URL của Postman mà request được gửi theo.
 */
export type UrlRules = "new" | "old";

/**
 * Nơi lấy ra cả request khi người dùng chọn.
 */
export type UrlSource = { "type": "history", id: number, at: number, } | { "type": "item", id: string, 
/**
 * Tên từ collection xuống tới request.
 */
path: Array<string>, };

export type UrlSuggestion = { 
/**
 * Trống khi mục không có method.
 */
method: string, 
/**
 * Địa chỉ để hiện, đã che những giá trị giống bí mật.
 */
url: string, source: UrlSource, };

export type UseTemplate = { id: string, 
/**
 * Tên của collection mới.
 */
name: string, 
/**
 * Giá trị cho các biến mà mẫu hỏi.
 */
values: { [key in string]: string }, language: TemplateLanguage, };

export type UsedItem = { id: string, kind: Kind, name: string, path: Array<string>, method: string | null, 
/**
 * Có thay đổi chưa lưu; bản đang sửa cũng được đổi theo.
 */
unsaved: boolean, uses: Array<VariableUse>, };

export type ValueKey = { key: string, };

export type ValuePlace = { 
/**
 * `null` khi giá trị do biểu thức lọc tạo ra, hoặc response gồm nhiều giá trị nối nhau.
 */
path: Array<PathPart> | null, };

export type VariableColumns = "one" | "two";

export type VariableDoc = { name: string, 
/**
 * Giá trị chung, nằm trong file. Giá trị riêng của máy này để ở nơi khác.
 */
value: JsonValue | null, description: string, 
/**
 * Giá trị của biến bí mật không bao giờ được ghi vào file.
 */
secret: boolean, enabled: boolean, };

/**
 * Hàm dùng sau dấu `|` trong `{{tên | base64}}`.
 */
export type VariableFunction = { name: string, 
/**
 * Những gì viết trong ngoặc, trống khi không nhận gì. Phần có dấu `?` ở cuối không bắt buộc.
 */
args: string, about: string, };

export type VariableName = { scope: string, name: string, };

export type VariableNames = { scope: string, names: Array<string>, };

/**
 * Một chỗ dùng biến, đủ để hiện cho người dùng nhận ra.
 */
export type VariableUse = { place: SearchPlace, 
/**
 * JSON pointer của ô trong tài liệu, ví dụ `/headers/0/value`.
 */
pointer: string, 
/**
 * Vị trí của tên trong ô, tính theo đơn vị UTF-16. Trống khi ô là bí mật.
 */
from: number, to: number, 
/**
 * Tên dòng chứa nó, như tên header hoặc tên ví dụ.
 */
names: Array<string>, 
/**
 * Dòng trong ô, tính từ 1. `null` khi ô chỉ có một dòng.
 */
line: number | null, before: string, after: string, };

export type VariableUses = { items: Array<UsedItem>, total: number, 
/**
 * Số giá trị trên máy này nhắc tới biến. Chúng không nằm trong file.
 */
local: number, 
/**
 * Những nơi khác có biến cùng tên và có chung chỗ dùng. Chúng không tự đổi theo.
 */
others: Array<SameName>, 
/**
 * Tên những nơi đang đổi mà đã có biến mang tên mới. Có thì không đổi được.
 */
taken: Array<string>, 
/**
 * Tên những nơi khác đã có biến mang tên mới.
 */
clashes: Array<string>, 
/**
 * Tên những phần tử có script gọi biến bằng tên chỉ biết lúc chạy.
 */
unsure: Array<string>, 
/**
 * Tên những phần tử có file hỏng nên không tìm được.
 */
unread: Array<string>, };

export type VaultAction = "read" | "write" | "remove";

/**
 * Ô để trống là dùng mặc định của Vault.
 */
export type VaultAuth = { "method": "oidc", mount: string, role: string, redirect: string, } | { "method": "token", fromFile: boolean, } | { "method": "appRole", mount: string, roleId: string, } | { "method": "password", engine: PasswordKind, mount: string, username: string, } | { "method": "jwt", issuer: string, clientId: string, scope: string, mount: string, role: string, redirect: string, };

export type VaultGrantView = { workspace: string, 
/**
 * `null` khi app không còn nhớ workspace đó.
 */
workspaceName: string | null, owner: string, name: string, at: number, };

export type VaultImport = { 
/**
 * File đã mã hóa, phải có mật khẩu mới xem được bên trong.
 */
needsPassword: boolean, items: Array<ImportedSecret>, 
/**
 * Những dòng không nhận được, kèm lý do.
 */
skipped: Array<SkippedSecret>, };

export type VaultImported = { added: number, replaced: number, kept: number, };

export type VaultItemId = { id: string, };

export type VaultItemIds = { ids: Array<string>, };

export type VaultItemView = { id: string, name: string, note: string, 
/**
 * Trống là gửi tới máy nào cũng được.
 */
domains: Array<string>, enabled: boolean, hasValue: boolean, usedAt: number | null, updatedAt: number, 
/**
 * ID của kho ngoài mà mục lấy giá trị. `null` khi mục tự giữ giá trị.
 */
store: string | null, 
/**
 * Chỗ lấy trong kho đó.
 */
place: string | null, 
/**
 * `null` khi kho đã bị xóa.
 */
storeName: string | null, 
/**
 * Lúc lấy giá trị đang giữ trong bộ nhớ, mili giây từ 1970.
 */
fetchedAt: number | null, };

export type VaultScript = { 
/**
 * ID collection, hoặc ID request đứng riêng: quyền được cho theo nơi này.
 */
owner: string, owner_name: string, 
/**
 * Tên collection, folder hoặc request chứa script.
 */
place: string, 
/**
 * Những mục két script nhắc tới. Rỗng khi tên được ghép lúc chạy.
 */
names: Array<string>, 
/**
 * Cả script, để người dùng đọc rồi mới quyết.
 */
source: string, allowed: boolean, };

export type VaultScripts = "ask" | "never";

export type VaultSettings = { 
/**
 * Số phút không dùng tới thì tự khóa, 0 là không tự khóa. Chỉ có nghĩa khi két có mật khẩu.
 */
lockAfterMin: number, lockOnSleep: boolean, scripts: VaultScripts, 
/**
 * Số phút giữ giá trị lấy từ kho ngoài trong bộ nhớ, tối đa 60. 0 là mỗi request lấy lại.
 */
storeCacheMin: number, };

export type VaultState = { 
/**
 * Phải gõ mật khẩu mới mở được.
 */
password: boolean, 
/**
 * Có mã khôi phục để dùng khi quên mật khẩu.
 */
recovery: boolean, locked: boolean, inConsole: boolean, };

export type VaultUse = { 
/**
 * Tên mục trong két.
 */
name: string, item: string, kind: Kind, 
/**
 * Tên collection, folder, request hoặc environment.
 */
label: string, 
/**
 * Trường chứa nó, ví dụ `headers`.
 */
place: string, };

export type VersionItem = { item: string, name: string, kind: Kind | null, action: HistoryAction, 
/**
 * Khác gì so với bản ngay trước.
 */
parts: Array<PartChange>, };

/**
 * Một lần lưu của app, hoặc một commit.
 */
export type VersionView = { 
/**
 * Để mở hay đưa về bản này: `local:<số>` hoặc `git:<mã commit>`.
 */
reference: string, 
/**
 * Mili giây từ 1970.
 */
at: number, 
/**
 * Người commit. `null` là thay đổi trên máy này.
 */
author: string | null, 
/**
 * Lời nhắn của commit.
 */
title: string | null, items: Array<VersionItem>, };

export type ViewDoc = { id: string, name: string, description: string, query: string, 
/**
 * ID của nguồn CSDL khi câu này là SQL gốc của CSDL đó.
 */
source?: string, };

export type ViewInfo = { kind: ContentKind, 
/**
 * Loại app tự nhận, dù người dùng có chọn loại khác.
 */
detected: ContentKind, 
/**
 * Tên chuẩn, ví dụ `windows-1258`.
 */
charset: string, charsetSource: CharsetSource, 
/**
 * Chữ là bản đã làm đẹp.
 */
pretty: boolean, problem: ViewProblem | null, 
/**
 * Có byte không hợp với bộ mã, đã thay bằng `�`.
 */
broken: boolean, 
/**
 * Số phần của chữ, xin bằng `response.part`. 0 khi trống hoặc khi nội dung không phải là chữ.
 */
parts: number, 
/**
 * Số đơn vị UTF-16, tức `length` trong JavaScript.
 */
length: number, lines: number, 
/**
 * Số kết quả lọc. `null` khi không lọc.
 */
results: number | null, 
/**
 * Hiện được như một ảnh SVG.
 */
svg: boolean, 
/**
 * Giá trị trong chữ này có đường dẫn trong response.
 */
hasPaths: boolean, 
/**
 * Phim hoặc tiếng này chỉ là một đoạn, đứng riêng thì không phát được.
 */
piece: MediaPiece | null, };

export type ViewOf = { 
/**
 * Tên của response trong bộ nhớ.
 */
id: string, 
/**
 * Nguyên giá trị của header `Content-Type`.
 */
contentType: string, 
/**
 * Loại người dùng chọn. Thiếu thì app tự nhận.
 */
kind?: ContentKind, 
/**
 * Bộ mã người dùng chọn. Thiếu thì app tự nhận.
 */
charset?: string, 
/**
 * Phần thụt vào của mỗi cấp. Có thì chữ được làm đẹp nếu app làm được với loại này.
 */
indent?: string, filter?: Filter, 
/**
 * Thử đọc như JSON trước, bất kể server khai loại gì.
 */
jsonFirst: boolean, 
/**
 * Chữ là byte của body viết bằng base64, không đọc theo bộ mã và không làm đẹp.
 */
base64?: boolean, };

/**
 * Chỗ đầu tiên không làm đẹp được.
 */
export type ViewProblem = { message: string, line: number, column: number, };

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
 * Tên mục trong két mà biến bí mật này lấy giá trị từ đó.
 */
fromVault: string | null, 
/**
 * Có biến cùng tên ở nơi được ưu tiên hơn, nên biến này không được dùng.
 */
shadowed: boolean, 
/**
 * Chưa có giá trị trên máy này, ví dụ biến bí mật của một workspace vừa tải về.
 */
empty: boolean, };

export type VisualizerParams = { template: string, data: JsonValue, options: JsonValue, theme: PageTheme, 
/**
 * Để viết số và ngày.
 */
language: string, words: PageWords, };

export type VisualizerView = { template: string, data: JsonValue, options: JsonValue, };

export type WatchedEnvFile = { environment: string, path: string, state: EnvFileState, };

/**
 * Một kết nối WebSocket như người dùng soạn, còn nguyên `{{biến}}`.
 */
export type WebSocketDoc = { name: string, description: string, tags: Array<string>, 
/**
 * Như `RequestDoc::url`.
 */
url: string, params: Array<Field>, pathParams: Array<Field>, headers: Array<Field>, auth: AuthDoc | null, 
/**
 * Tin đang soạn.
 */
message: SocketMessage, 
/**
 * Các tin đã đặt tên để gửi lại.
 */
messages: Array<SavedMessage>, 
/**
 * `timeoutMs` là hạn cho lúc bắt tay.
 */
settings: SendSettings, connection: SocketConnection, };

export type Who = { "who": "you" } | { "who": "person", name: string, } | { "who": "had" } | { "who": "unknown" };

export type WorkspaceAt = { 
/**
 * Thư mục của workspace.
 */
path: string, };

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
ownLook: Look | null, 
/**
 * Khu nháp: giao diện tự đặt tên theo ngôn ngữ và mời chuyển sang một workspace thật.
 */
scratch: boolean, };

export type WriteExport = { 
/**
 * File sẽ ghi. Có nhiều file mà không nén thì đây là thư mục chứa chúng.
 */
path: string, asZip?: boolean, 
/**
 * Người dùng đã đồng ý thay những file đang có.
 */
overwrite?: boolean, 
/**
 * ID của collection, folder, request và môi trường (`globals` là biến toàn cục). Bỏ trống là cả
 * workspace.
 */
items?: Array<string>, format: string, options?: Record<string, JsonValue>, 
/**
 * Ghi cả giá trị của biến bí mật.
 */
secrets?: boolean, 
/**
 * Ghi giá trị riêng của máy này thay cho giá trị chung.
 */
localValues?: boolean, };

export type WriteTerminal = { id: string, data: string, };

export type Written = { 
/**
 * Những file đang có sẽ bị thay. Khác rỗng thì chưa ghi gì.
 */
clashes: Array<string>, };

/** Tham số và kết quả của từng phương thức. */
export interface Api {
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
  'history.peek': { params: HistoryId; result: PeekedSend };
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
  'remote.forget': { params: ServerId; result: null };
  'remote.list': { params: Nothing; result: Array<ServerView> };
  'remote.peek': { params: Peek; result: Peeked };
  'remote.signIn': { params: SignIn; result: ServerView };
  'remote.signOut': { params: ServerId; result: null };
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
  'state.all': { params: Nothing; result: States };
  'state.set': { params: SetState; result: null };
  'suggest.request': { params: TakeSuggestion; result: SuggestedRequest };
  'suggest.urls': { params: SuggestUrls; result: Array<UrlSuggestion> };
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

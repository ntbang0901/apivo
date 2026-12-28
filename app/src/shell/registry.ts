import type { LucideIcon } from 'lucide-react';
import type { ComponentType } from 'react';
import { addTextActions, type TextAction } from '@/editor/textActions';
import type {
  AuthDoc,
  Compose,
  Doc,
  HistoryEntry,
  Kind,
  RequestDoc,
  RunConfig,
  SearchHit,
  SearchPlace,
  SendReport,
  TreeNode,
  VisibleVariable,
} from '@/engine/api';
import { addVietnamese, type Dictionary } from '@/i18n';
import { useSession } from '@/state/session';
import type { TabData } from '@/state/tabs';
import type { MenuAction, MenuEntry } from '@/ui/Menu';

/** Tên là hàm, vì ngôn ngữ đổi được khi app đang chạy. */
type Text = () => string;

export type MenuName = 'app' | 'file' | 'request' | 'view' | 'window' | 'help';

/** Một việc người dùng làm được bằng phím tắt, bảng lệnh hoặc menu. */
export interface Command {
  id: string;
  title: Text;
  /** Dạng `Mod+Shift+P`. Người dùng đổi được trong Cài đặt. */
  shortcut?: string;
  icon?: LucideIcon;
  /** Không hiện trong bảng lệnh, ví dụ chuyển sang tab thứ ba. */
  hidden?: boolean;
  /** Dùng được cả khi chưa mở workspace nào. */
  anywhere?: boolean;
  /** Dùng được cả khi một hộp thoại đang đợi trả lời. */
  inDialogs?: boolean;
  /** Giữ phím thì vẫn chỉ chạy một lần. */
  once?: boolean;
  /**
   * Chỗ trên thanh menu của macOS: tên menu rồi tới thứ tự. Hai lệnh khác nhau ở hàng trăm thì có
   * đường kẻ ở giữa.
   */
  menu?: [menu: MenuName, order: number];
  enabled?: () => boolean;
  run: () => unknown;
  /** Cho thấy trước kết quả khi bảng lệnh đang chỉ vào dòng này. Trả về việc trả lại như cũ. */
  preview?: () => () => void;
}

export interface SidebarView {
  id: string;
  title: Text;
  icon: LucideIcon;
  order: number;
  /** `section` là một mục gập trong tab Mục, `tab` là một biểu tượng riêng trên hàng đầu. */
  place: 'section' | 'tab';
  /** Thiếu khi mục chưa có danh sách trong thanh bên, lúc đó đầu mục gọi `run`. */
  component?: ComponentType;
  run?: () => unknown;
  /** Chữ báo bên phải đầu mục đang gập, khi có chuyện đáng biết. */
  note?: ComponentType;
  /** Đầu mục đang gập ghi bao nhiêu dòng khớp chữ đang lọc. */
  useMatches?: (query: string) => number;
}

/** Một loại tab trong khung chính. */
export interface TabKind {
  type: string;
  component: ComponentType<{ tab: TabData }>;
  /** Biểu tượng và tên hiện trên tab. */
  label: ComponentType<{ tab: TabData }>;
  /** Tên bằng chữ, để tìm trong danh sách tab. */
  name?: (tab: TabData) => string;
  menu?: (tab: TabData) => MenuEntry[];
  /** Hỏi trước khi những tab này đóng lại. Trả về `false` để giữ chúng. */
  leave?: (tabs: TabData[]) => Promise<boolean>;
}

/** Khung bên phải nói thêm về thứ đang mở: code, tài liệu, thông tin. */
export interface SidePanel {
  id: string;
  title: Text;
  icon: LucideIcon;
  order: number;
  accepts: (tab: TabData | null) => boolean;
  component: ComponentType<{ tab: TabData }>;
  /** Tên trên đầu khung, khi cần nói rõ hơn `title` là tên của biểu tượng. */
  heading?: Text;
  /** Nằm cạnh tên khung, ví dụ ô tìm. */
  tools?: ComponentType<{ tab: TabData }>;
}

/** Khung kéo lên từ dưới cửa sổ. */
export interface Drawer {
  id: string;
  title: Text;
  icon: LucideIcon;
  order: number;
  component: ComponentType;
}

/** Một mục của khung soạn request, khung response, hoặc khung sửa collection và folder. */
export interface EditorSection {
  id: string;
  title: Text;
  order: number;
  component: ComponentType<{ id: string }>;
  icon?: LucideIcon;
  /** Mục mở ra khi người dùng chưa chọn gì. Không có mục nào đánh dấu thì là mục đứng đầu. */
  first?: boolean;
  /** Các phần của tài liệu sửa ở mục này, như `headers`. Nhờ vậy kết quả tìm mở được đúng mục. */
  holds?: string[];
  /**
   * Mục dành cho loại phần tử nào. Thiếu thì mục của khung request chỉ dành cho request HTTP, còn
   * mục của khung collection và folder dành cho cả hai.
   */
  accepts?: (kind: Kind) => boolean;
  /** Mục chỉ hiện khi có gì để xem, ví dụ biểu đồ do script dựng. Thiếu nghĩa là luôn hiện. */
  useShown?: (id: string) => boolean;
  /** Số, chữ ngắn hoặc chấm nhỏ cạnh tên mục. */
  useMark?: (id: string) => number | string | boolean;
  /** Mục đang báo có chuyện, nên số cạnh tên được tô màu lỗi. */
  useFailing?: (id: string) => boolean;
  /** Tên ngắn của mục còn đứng riêng khi hàng hẹp và các mục đã gom lại. */
  brief?: Text;
  /** Có đó để hàng mục không đổi chỗ, nhưng chưa mở được: lời giải thích hiện khi trỏ vào. */
  notYet?: Text;
  /** Không đứng trên hàng mục mà là một nút ở hàng thứ hai của mục này. */
  under?: string;
}

/** Một loại mục lá của collection, do tính năng soạn được nó khai. */
export interface ItemKind {
  kind: Kind;
  title: Text;
  /** Nhãn ngắn trong cây, trên tab và trong kết quả tìm. */
  label: string;
  blank: () => Doc;
  /** Đổi từ một request HTTP chưa lưu. Thiếu nghĩa là không đổi được. */
  from?: (request: RequestDoc) => Doc;
  /** Việc chính của khung soạn: gửi, nối, gọi. */
  go: {
    title: (id: string) => string;
    enabled: (id: string) => boolean;
    run: (id: string) => unknown;
  };
  stop: { enabled: (id: string) => boolean; run: (id: string) => unknown };
  /** Dấu cạnh tên tab, ví dụ đang giữ kết nối. */
  tabMark?: ComponentType<{ id: string }>;
  /** Mục chưa lưu vừa được lưu và mang ID mới, còn việc đang chạy của nó thì đi theo. */
  moved?: (from: string, to: string) => void;
  /** Câu báo khi `url` gõ ở loại mục khác thật ra là của loại này. `null` khi không phải. */
  claims?: (url: string) => string | null;
}

export interface SettingsPage {
  id: string;
  title: Text;
  icon: LucideIcon;
  order: number;
  component: ComponentType;
  /**
   * Tên các dòng trong trang, để bảng lệnh tìm tới từng dòng. Dòng trên trang phải mang đúng tên này
   * trong `data-setting`.
   */
  rows?: () => string[];
}

export interface StatusItem {
  id: string;
  side: 'left' | 'right';
  order: number;
  /** Tên trong danh sách chọn mục nào hiện trên thanh. */
  title?: Text;
  component: ComponentType;
}

/** Một thứ tạo mới được từ nút dấu cộng và từ khung trống. */
export interface Creator {
  id: string;
  title: Text;
  icon: LucideIcon;
  order: number;
  /** Tên ngắn của một loại request. Menu tạo mới gom những loại này vào mục Request. */
  requestKind?: string;
  /** Những từ khác cũng tìm ra mục này trong menu tạo mới. */
  keywords?: string;
  /** Lệnh làm cùng việc này, để hiện phím tắt. */
  command?: string;
  run: () => unknown;
}

/** Mục thêm vào menu của phần tử trong cây, dùng chung cho cây, tab và khung soạn. */
export interface ItemMenu {
  id: string;
  order: number;
  /** Trả về danh sách trống khi không áp dụng cho những phần tử này. */
  entries: (nodes: TreeNode[]) => MenuEntry[];
}

/** Chỗ menu của ví dụ được mở ra, để không lặp lại thứ đã có ngay đó. */
export interface ExampleMenuPlace {
  hasTryButton?: boolean;
}

/** Mục thêm vào menu của những ví dụ đang chọn trong một request. */
export interface WorkspaceMenu {
  id: string;
  order: number;
  /** `current`: đúng workspace đang mở ở cửa sổ này. */
  entries: (current: boolean) => MenuEntry[];
}

export interface ExampleMenu {
  id: string;
  order: number;
  entries: (request: string, ids: string[], place?: ExampleMenuPlace) => MenuEntry[];
}

/** Mục thêm vào menu của những lần gửi đang chọn trong lịch sử. */
export interface SendMenu {
  id: string;
  order: number;
  entries: (sends: HistoryEntry[]) => MenuAction[];
}

/** Mục thêm vào menu của khung response. */
export interface ResponseMenu {
  id: string;
  order: number;
  /** Nhận ID của request và kết quả đang xem. Trả về danh sách trống khi không áp dụng. */
  entries: (id: string, report: SendReport) => MenuEntry[];
}

/** Phần chen vào khung response. Nhận ID của request; không có gì để nói thì vẽ ra `null`. */
export interface ResponsePart {
  id: string;
  order: number;
  component: ComponentType<{ id: string }>;
  /** Đầu nào của hàng công cụ. Thiếu là bên phải. */
  side?: 'left' | 'right';
}

/** Chiếm chỗ các gợi ý của khung response còn trống, khi tính năng có thứ đáng xem hơn. */
export interface ResponsePlaceholder extends ResponsePart {
  /** `null` khi chưa biết: khung để trống một nhịp, kẻo gợi ý nháy lên rồi bị thay. */
  useShown: (id: string) => boolean | null;
}

/** Khung sửa riêng cho một phần của phần tử, nằm ở tab khác với phần tử đó. */
export interface PartEditor {
  id: string;
  /** Chỗ này có do khung sửa đó giữ không. `pointer` là địa chỉ của ô trong phần tử. */
  holds: (kind: Kind, pointer: string) => boolean;
  /** Mở khung sửa. Trả về ID của phần tử mà nó đang sửa, vì phần tử theo bản gốc thì sửa ở bản gốc. */
  open: (id: string, pointer: string, options: { preview: boolean }) => string | null;
}

/** Cách sửa ngay được khi một lần gửi hỏng, hiện thành nút dưới lời báo lỗi. */
export interface FixStep {
  label: string;
  /** Đây là việc phải làm, gửi lại suông thì vẫn hỏng. */
  primary?: boolean;
  run: () => void;
}

/** Một dòng lỗi của lần chạy collection, sửa xong thì chạy lại đúng dòng đó. */
export interface RowRedo {
  run: () => Promise<unknown>;
  /** Request của dòng này, trong môi trường của lần chạy. */
  compose: () => Promise<Compose>;
}

export interface SendFix {
  id: string;
  order: number;
  /** Trả về danh sách trống khi không giúp được với lỗi này. */
  steps: (id: string, report: SendReport) => FixStep[];
  rowSteps?: (report: SendReport, row: RowRedo) => FixStep[];
}

export interface AuthPanelProps {
  auth: AuthDoc;
  onChange: (auth: AuthDoc) => void;
  variables: VisibleVariable[];
  /** Phần tử chứa nơi đang sửa, để tìm biến và cất biến bí mật. */
  place: string | null;
}

/** Khung sửa riêng cho một kiểu xác thực, khi vài ô điền chưa đủ. */
export interface AuthPanel {
  /** Kiểu xác thực, ví dụ `oauth2`. */
  id: string;
  order: number;
  component: ComponentType<AuthPanelProps>;
  /** Hiện ở request nhận kiểu này từ cấp trên. */
  inherited?: ComponentType<{ auth: AuthDoc; place: string | null }>;
}

/** Nhận file kéo từ ngoài vào bất cứ đâu trong cửa sổ, khi chỗ dưới con trỏ không tự nhận. */
export interface FileDrop {
  id: string;
  order: number;
  /** Lúc này có nhận không, ví dụ không nhận khi một hộp thoại khác đang chờ trả lời. */
  accepts: () => boolean;
  /** Lời phủ lên cửa sổ trong lúc đang kéo. */
  overlay: ComponentType;
  /** `DataTransfer` chỉ đọc được ngay trong lúc gọi, nên phải lấy các file ra trước khi chờ gì khác. */
  take: (data: DataTransfer) => unknown;
}

/** Một dòng trong phần thông tin ở đầu khung sửa môi trường. */
export interface EnvironmentFact {
  id: string;
  order: number;
  component: ComponentType<{ id: string }>;
}

/**
 * Một loại chỗ mà Tìm trong workspace đọc được. Loại phần tử mới khai thêm ở đây, cùng với phần
 * `Searchable` của nó ở phần ruột.
 */
export interface SearchPlaceInfo {
  id: SearchPlace;
  /** Tên trong bộ lọc. */
  title: Text;
  order: number;
  /** Nói rõ chỗ khớp nằm ở đâu, ví dụ `Header · Authorization`. */
  describe: (hit: Pick<SearchHit, 'place' | 'pointer' | 'names' | 'line'>) => string[];
}

/** Dòng mà bảng lệnh dựng từ chính chữ vừa gõ hay dán. */
export interface TypedRow {
  title: string;
  detail?: string;
  icon: LucideIcon;
  /** Việc mà Enter làm, hiện ở chân bảng. */
  action: string;
  /** Chắc chắn đây là thứ người dùng muốn, nên đứng trên mọi dòng tìm được. */
  first: boolean;
  /** Thiếu khi hiểu ý nhưng chưa làm được, lúc đó `detail` nói lý do. */
  run?: () => unknown;
}

/** Nhận ra một kiểu chữ được dán vào bảng lệnh, ví dụ địa chỉ web. Không phải thì trả về `null`. */
export interface PaletteReader {
  id: string;
  order: number;
  read: (text: string) => TypedRow | null | Promise<TypedRow | null>;
}

/** Dòng cuối bảng lệnh, cho người chưa tìm thấy thứ mình cần. */
export interface PaletteFallback {
  id: string;
  order: number;
  icon: LucideIcon;
  title: (text: string) => string;
  run: (text: string) => unknown;
}

/** Phần thêm vào khung sửa. Nhận ID của phần tử đang mở. */
export interface Extra {
  id: string;
  order: number;
  component: ComponentType<{ id: string }>;
}

/** Phần thêm vào cuối cấu hình của một lần chạy nhiều request. */
export interface RunOption {
  id: string;
  order: number;
  component: ComponentType<{
    /** ID của những thứ được chạy. */
    targets: string[];
    config: RunConfig;
    onChange: (change: Partial<RunConfig>) => void;
  }>;
}

/** Một phần tự đứng được, không gắn với phần tử nào. */
export interface Part {
  id: string;
  order: number;
  component: ComponentType;
}

/** Ô gửi thử, hiện ở màn chào và ở bước cuối của phần giới thiệu. */
export interface TryPart {
  id: string;
  order: number;
  component: ComponentType<{
    /** Địa chỉ điền sẵn. */
    initial?: string;
    /** Gọi khi request đã được mở trong app. */
    onSent?: () => void;
  }>;
}

/** Một cách chạy nhiều request. Có từ hai cách trở lên thì người dùng chọn ở đầu phần cấu hình. */
export interface RunWay {
  id: string;
  title: Text;
  order: number;
  /** Các ô cấu hình riêng của cách này. Nhận ID của tab chạy. */
  options: ComponentType<{ id: string }>;
  run: (tab: string, what: { targets: string[]; config: RunConfig }) => unknown;
}

/** Nơi lấy dòng dữ liệu cho các vòng chạy, ngoài file. */
export interface RunSource {
  id: string;
  title: Text;
  /** Cấu hình này có đang lấy dữ liệu từ đây không. */
  uses: (config: RunConfig) => boolean;
  component: ComponentType<{
    config: RunConfig;
    change: (patch: Partial<RunConfig>) => void;
    /** Số dòng sẽ có, `null` khi chưa biết. */
    onRows: (rows: number | null) => void;
  }>;
}

/** Phần thêm vào thanh tiêu đề, bên trái hoặc bên phải ô tìm. */
export interface TitleItem {
  id: string;
  side: 'left' | 'right';
  order: number;
  component: ComponentType;
}

/** Phần nằm cuối hàng tab của khung ở góc trên bên phải. */
export interface TabTool {
  id: string;
  order: number;
  component: ComponentType;
}

/** Một dòng trong menu Công cụ ở thanh dưới, cho việc thỉnh thoảng mới cần. */
export interface ToolEntry {
  id: string;
  order: number;
  title: Text;
  icon: LucideIcon;
  run: () => unknown;
  /** Lệnh làm cùng việc này, để hiện phím tắt và biết lúc nào chưa dùng được. */
  command?: string;
  /** Chữ nhỏ cạnh tên, ví dụ việc này đang bị tắt. */
  note?: () => string | undefined;
}

/** Soát những gì sắp commit, ví dụ tìm khóa bí mật viết thẳng trong file. */
export interface CommitCheck {
  id: string;
  order: number;
  /**
   * `keys` là các mục sắp commit. Trả về `false` để không commit. `quiet` là việc máy tự làm, không ai
   * đang xem.
   */
  allows: (keys: string[], quiet?: boolean) => Promise<boolean>;
  /** Nói trong khung Git về những gì sắp commit. `reads` tăng khi file có thể đã đổi. */
  component?: ComponentType<{ keys: string[]; reads: number }>;
}

/** Mọi thứ một tính năng góp vào cửa sổ. Khung cửa sổ không biết tên tính năng nào. */
export interface Feature {
  id: string;
  vietnamese?: Dictionary;
  /** Phần nằm ngay dưới tên app ở màn chào, khi chưa mở workspace nào. */
  welcome?: TryPart[];
  /** Phần luôn được vẽ, kể cả khi chưa mở workspace, như lời giới thiệu lần đầu. */
  hosts?: Part[];
  commands?: Command[];
  sidebar?: SidebarView[];
  /** Hàng đầu của tab Mục, trên các mục gập. */
  sidebarHead?: Part[];
  tabs?: TabKind[];
  sidePanels?: SidePanel[];
  drawers?: Drawer[];
  itemKinds?: ItemKind[];
  requestSections?: EditorSection[];
  responseSections?: EditorSection[];
  /** Mục của khung sửa collection và folder. */
  groupSections?: EditorSection[];
  settings?: SettingsPage[];
  status?: StatusItem[];
  title?: TitleItem[];
  tabTools?: TabTool[];
  tools?: ToolEntry[];
  creators?: Creator[];
  itemMenus?: ItemMenu[];
  /** Mục thêm vào menu của một dataset ở thanh Dữ liệu. */
  datasetMenus?: ItemMenu[];
  responseMenus?: ResponseMenu[];
  exampleMenus?: ExampleMenu[];
  /** Mục thêm vào menu của một workspace ở mọi danh sách. */
  workspaceMenus?: WorkspaceMenu[];
  sendMenus?: SendMenu[];
  partEditors?: PartEditor[];
  /** Dải nhắc nằm ngay trên nội dung đang soạn. */
  editorNotices?: Extra[];
  /** Nút nằm cạnh các mục của khung sửa collection và folder. */
  groupTools?: Extra[];
  runWays?: RunWay[];
  runSources?: RunSource[];
  runOptions?: RunOption[];
  /** Dải báo nằm trên nội dung response, hiện cả khi chưa có response nào. */
  responseNotices?: ResponsePart[];
  /** Việc làm được khi khung response còn trống. */
  emptyResponses?: ResponsePart[];
  responsePlaceholders?: ResponsePlaceholder[];
  /** Nút nằm cạnh trạng thái của response. */
  responseTools?: ResponsePart[];
  sendFixes?: SendFix[];
  authPanels?: AuthPanel[];
  fileDrops?: FileDrop[];
  commitChecks?: CommitCheck[];
  environmentFacts?: EnvironmentFact[];
  searchPlaces?: SearchPlaceInfo[];
  paletteReaders?: PaletteReader[];
  paletteFallbacks?: PaletteFallback[];
  /** Việc làm với đoạn chữ đang bôi chọn trong những ô nhận `{{biến}}`. */
  textActions?: TextAction[];
  /** Khung sửa cho từng loại phần tử của cây. */
  editors?: Partial<Record<Kind, ComponentType<{ id: string }>>>;
}

type ListKey = {
  [K in keyof Feature]-?: NonNullable<Feature[K]> extends unknown[] ? K : never;
}[keyof Feature];
type ItemOf<K extends ListKey> = NonNullable<Feature[K]>[number];

const features: Feature[] = [];

export function register(...list: Feature[]): void {
  for (const feature of list) {
    if (features.some(({ id }) => id === feature.id)) continue;
    features.push(feature);
    if (feature.vietnamese) addVietnamese(feature.vietnamese);
    if (feature.textActions) addTextActions(feature.textActions);
  }
}

/** Gom một loại đóng góp của mọi tính năng, theo `order` nếu có. */
export function contributions<K extends ListKey>(kind: K): ItemOf<K>[] {
  const all = features.flatMap((feature) => (feature[kind] ?? []) as ItemOf<K>[]);
  const order = (item: ItemOf<K>) => ('order' in item ? item.order : 0);
  return all.toSorted((a, b) => order(a) - order(b));
}

/** Mỗi tính năng góp một nhóm, các nhóm cách nhau bằng một đường kẻ. */
const grouped = (groups: MenuEntry[][]): MenuEntry[] =>
  groups.flatMap((group) => (group.length ? ['-' as const, ...group] : []));

export function itemMenu(nodes: TreeNode[]): MenuEntry[] {
  return grouped(contributions('itemMenus').map(({ entries }) => entries(nodes)));
}

export function workspaceExtras(current: boolean): MenuEntry[] {
  return grouped(contributions('workspaceMenus').map(({ entries }) => entries(current)));
}

export function datasetMenu(node: TreeNode): MenuEntry[] {
  return grouped(contributions('datasetMenus').map(({ entries }) => entries([node])));
}

/** Các dòng một tính năng góp vào menu của cây, cho nút chỉ cần đúng những dòng đó. */
export const itemEntries = (id: string, nodes: TreeNode[]): MenuEntry[] =>
  contributions('itemMenus')
    .filter((menu) => menu.id === id)
    .flatMap(({ entries }) => entries(nodes));

export function responseMenu(id: string, report: SendReport): MenuEntry[] {
  // Đứng một mình trong menu nên không cần đường kẻ ở đầu.
  return grouped(contributions('responseMenus').map(({ entries }) => entries(id, report))).slice(1);
}

export function exampleMenu(request: string, ids: string[], place?: ExampleMenuPlace): MenuEntry[] {
  return grouped(contributions('exampleMenus').map(({ entries }) => entries(request, ids, place)));
}

export const sendMenu = (sends: HistoryEntry[]): MenuAction[] =>
  contributions('sendMenus').flatMap(({ entries }) => entries(sends));

export const itemKindOf = (kind: Kind | undefined): ItemKind | undefined =>
  contributions('itemKinds').find((one) => one.kind === kind);

/** Các mục của khung soạn hoặc khung trả lời mà loại mục này dùng được. */
export const sectionsFor = (
  point: 'requestSections' | 'responseSections',
  kind: Kind,
): EditorSection[] =>
  contributions(point).filter(({ accepts }) => accepts?.(kind) ?? kind === 'request');

export function editorFor(kind: Kind): ComponentType<{ id: string }> | undefined {
  return features.map((feature) => feature.editors?.[kind]).find(Boolean);
}

export function findCommand(id: string): Command | undefined {
  return contributions('commands').find((command) => command.id === id);
}

/** Lệnh làm được việc của nó ngay lúc này. */
export const isUsable = ({ anywhere = false, enabled }: Command): boolean =>
  (anywhere || useSession.getState().phase === 'open') && (enabled?.() ?? true);

export function runCommand(id: string): void {
  const command = findCommand(id);
  if (command && isUsable(command)) command.run();
}

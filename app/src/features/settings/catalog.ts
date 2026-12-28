import type { AppSettings, ClientCertificate } from '@/engine/api';
import { fieldOf } from '@/features/parts/SettingsEditor';
import { SETTING_GROUPS, URL_RULES } from '@/features/parts/sendSettings';
import { formatNumber, t } from '@/i18n';
import { equal } from '@/state/equal';
import { themeById, themeName } from '@/styles/themes';

/** Tên của từng cài đặt. Dấu chấm là mục nằm trong một nhóm của `AppSettings`. */
const TITLES = {
  theme: () => t('Cách dùng theme'),
  fixedTheme: () => t('Theme luôn dùng'),
  dayTheme: () => t('Theme ban ngày'),
  nightTheme: () => t('Theme ban đêm'),
  language: () => t('Ngôn ngữ'),
  zoom: () => t('Cỡ giao diện'),
  requestLayout: () => t('Chỗ hiện response'),
  variableColumns: () => t('Bảng biến'),
  tabIcons: () => t('Hiện method hoặc biểu tượng cạnh tên tab'),
  wrapTabs: () => t('Hết chỗ thì xếp tab thành nhiều hàng'),
  previewTabs: () => t('Bấm một lần chỉ mở tạm'),
  confirmClose: () => t('Hỏi trước khi đóng tab còn thay đổi chưa lưu'),
  autoSave: () => t('Tự lưu'),
  'editor.fontFamily': () => t('Font chữ'),
  'editor.fontSize': () => t('Cỡ chữ'),
  'editor.indent': () => t('Mỗi cấp thụt vào'),
  'editor.useTabs': () => t('Thụt dòng bằng ký tự Tab'),
  'editor.wordWrap': () => t('Xuống dòng khi hết chỗ'),
  'editor.lineNumbers': () => t('Hiện số dòng'),
  'editor.closeBrackets': () => t('Tự đóng ngoặc'),
  'editor.closeQuotes': () => t('Tự đóng dấu nháy'),
  'editor.variableSuggestions': () => t('Gợi ý biến khi gõ'),
  'editor.vim': () => t('Dùng phím của Vim'),
  sendNoCache: () => 'Cache-Control: no-cache',
  requestIdHeader: () => t('Mã riêng cho mỗi lần gửi'),
  maxResponseMb: () => t('Response lớn nhất'),
  scriptTimeoutMs: () => t('Script chạy lâu nhất'),
  'files.allowOutside': () => t('Cho request gửi file nằm ngoài thư mục workspace'),
  grpcReflection: () => t('Tự hỏi server danh sách method'),
  'response.jsonFirst': () => t('Nhận dạng response'),
  'response.keepLinkHeaders': () => t('Giữ header khi mở link từ response'),
  'proxy.mode': () => t('Đi qua proxy'),
  'proxy.kind': () => t('Loại proxy'),
  'proxy.host': () => t('Máy chủ của proxy'),
  'proxy.port': () => t('Cổng của proxy'),
  'proxy.username': () => t('Tên đăng nhập proxy'),
  'proxy.bypass': () => t('Địa chỉ đi thẳng, không qua proxy'),
  'proxy.tunnel': () => t('Mở đường hầm cả với http://'),
  certificates: () => t('Chứng chỉ của bạn'),
  caFiles: () => t('CA được tin thêm'),
  tlsKeyLog: () => t('Ghi khóa phiên TLS ra file'),
  'history.enabled': () => t('Ghi lại mỗi lần gửi'),
  'history.saveResponses': () => t('Giữ cả body của response'),
  'history.maxResponseMb': () => t('Body lớn nhất được giữ'),
  'history.keep': () => t('Số lần gửi được giữ'),
  'runs.keep': () => t('Số lần chạy collection được giữ'),
  'monitors.keepRuns': () => t('Số lượt chạy gần nhất của mỗi monitor còn giữ chi tiết'),
  'monitors.keepBad': () => t('Số lượt hỏng của mỗi monitor còn giữ chi tiết'),
  'monitors.keepDays': () => t('Số ngày giữ kết quả monitor'),
  'datasets.cacheGb': () => t('Bản đệm của dataset được chiếm nhiều nhất'),
  'changes.keep': () => t('Số bản cũ được giữ cho mỗi phần tử'),
  'changes.days': () => t('Giữ bản cũ trong'),
  'mocks.keep': () => t('Số lần chạy mock được giữ'),
  'vault.lockAfterMin': () => t('Tự khóa két khi không dùng'),
  'vault.lockOnSleep': () => t('Khóa két khi máy ngủ'),
  'vault.scripts': () => t('Khi script dùng két'),
  'vault.storeCacheMin': () => t('Giữ giá trị lấy từ kho ngoài'),
  trashDays: () => t('Giữ thứ đã xóa trong thùng rác'),
  shortcuts: () => t('Bộ phím'),
  shortcutsOn: () => t('Dùng phím tắt'),
  syncListen: () => t('Cách nghe tin từ server'),
  checkUpdates: () => t('Tự tìm bản mới'),
};

export type SettingPath = keyof typeof TITLES;

export const titleOf = (path: SettingPath): string => TITLES[path]();

type Group = Record<string, unknown>;

export function valueAt(settings: AppSettings, path: string): unknown {
  const [group = '', key] = path.split('.');
  const value = settings[group as keyof AppSettings];
  return key ? (value as Group | undefined)?.[key] : value;
}

/** Phần cần đổi của `AppSettings` để mục này có giá trị mới. */
export function withValue(
  settings: AppSettings,
  path: string,
  value: unknown,
): Partial<AppSettings> {
  const [group = '', key] = path.split('.');
  if (!key) return { [group]: value };
  return { [group]: { ...(settings[group as keyof AppSettings] as Group), [key]: value } };
}

export interface Difference {
  path: string;
  title: string;
  /** Cả hai đều trống khi giá trị không tự nói lên điều gì, ví dụ một bộ phím. */
  before: string;
  after: string;
}

/** Hai bộ cài đặt khác nhau ở những mục nào, theo thứ tự trong trang cài đặt. */
export function differences(before: AppSettings, after: AppSettings): Difference[] {
  const send = SETTING_GROUPS.flatMap(({ rows }) => rows).map((row): [string, string] => [
    `send.${fieldOf(row)}`,
    row.title(),
  ]);
  const own = Object.entries(TITLES).map(([path, title]): [string, string] => [path, title()]);
  return [...own, ...send].flatMap(([path, title]) => {
    const [old, next] = [valueAt(before, path), valueAt(after, path)];
    if (equal(old, next)) return [];
    return { path, title, before: describe(path, old), after: describe(path, next) };
  });
}

/** Tên theme là chữ tự do trong file cài đặt, có thể tới từ một bản app mới hơn. */
function nameOfTheme(id: string): string {
  if (!id) return t('Mặc định');
  const theme = themeById(id);
  return theme ? themeName(theme) : t('{name} (bản app này không có)', { name: id });
}

/** Tên hiện trong trang cài đặt của những giá trị mà app gọi bằng một mã ngắn. */
const NAMES: Partial<Record<string, Record<string, () => string>>> = {
  theme: {
    system: () => t('Theo máy sáng tối'),
    light: () => t('Một theme sáng'),
    dark: () => t('Một theme tối'),
  },
  language: { system: () => t('Theo hệ thống'), vi: () => 'Tiếng Việt', en: () => 'English' },
  requestLayout: {
    rows: () => t('Bên dưới'),
    columns: () => t('Bên phải'),
    auto: () => t('Tùy bề ngang'),
  },
  'send.urlRules': Object.fromEntries(URL_RULES.map(({ value, label }) => [value, label])),
  variableColumns: { one: () => t('Một cột giá trị'), two: () => t('Initial và Current') },
  'vault.scripts': { ask: () => t('Hỏi trước'), never: () => t('Luôn từ chối') },
  'proxy.mode': {
    system: () => t('Theo hệ thống'),
    custom: () => t('Tự đặt'),
    off: () => t('Không§đi qua proxy'),
  },
};

function describe(path: string, value: unknown): string {
  if (typeof value === 'boolean') return value ? t('Bật') : t('Tắt');
  if (typeof value === 'number') return formatNumber(value);
  if (path.endsWith('Theme')) return nameOfTheme(String(value));
  if (typeof value === 'string') return NAMES[path]?.[value]?.() ?? (value || t('Để trống'));
  if (Array.isArray(value)) return value.map(nameOfEntry).join(', ') || t('Để trống');
  return '';
}

/** Chứng chỉ thì nói file nào, dùng cho địa chỉ nào. */
function nameOfEntry(entry: string | ClientCertificate): string {
  if (typeof entry === 'string') return entry;
  return entry.host ? `${entry.cert} (${entry.host})` : entry.cert;
}

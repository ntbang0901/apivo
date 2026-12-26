import type { AppSettings } from '@/engine/api';
import { fieldOf } from '@/features/parts/SettingsEditor';
import { SETTING_GROUPS } from '@/features/parts/sendSettings';
import { formatNumber, t } from '@/i18n';
import { equal } from '@/state/equal';

/** Tên của từng cài đặt. Dấu chấm là mục nằm trong một nhóm của `AppSettings`. */
const TITLES = {
  theme: () => t('Nền'),
  language: () => t('Ngôn ngữ'),
  zoom: () => t('Cỡ giao diện'),
  requestLayout: () => t('Chỗ hiện response'),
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
  'editor.vim': () => t('Dùng phím của Vim'),
  sendNoCache: () => 'Cache-Control: no-cache',
  requestIdHeader: () => t('Mã riêng cho mỗi lần gửi'),
  maxResponseMb: () => t('Response lớn nhất'),
  scriptTimeoutMs: () => t('Script chạy lâu nhất'),
  'files.allowOutside': () => t('Cho request gửi file nằm ngoài thư mục workspace'),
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
  'history.saveResponses': () => t('Giữ cả response'),
  'history.keep': () => t('Số lần gửi được giữ'),
  shortcuts: () => t('Bộ phím'),
  shortcutsOn: () => t('Dùng phím tắt'),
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
  /** Trống khi giá trị không tự nói lên điều gì, ví dụ một danh sách chứng chỉ. */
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
    return { path, title, before: describe(old), after: describe(next) };
  });
}

function describe(value: unknown): string {
  if (typeof value === 'boolean') return value ? t('Bật') : t('Tắt');
  if (typeof value === 'number') return formatNumber(value);
  return '';
}

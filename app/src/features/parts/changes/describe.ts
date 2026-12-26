import {
  ArrowRightLeft,
  CircleDot,
  FolderDown,
  type LucideIcon,
  Pencil,
  Plus,
  RotateCcw,
  Trash2,
  TriangleAlert,
} from 'lucide-react';
import type { ChangeAction, HistoryAction, PartChange } from '@/engine/api';
import { t } from '@/i18n';

/** Khóa trong file và tên mà người dùng thấy ở khung sửa. */
const PARTS: Record<string, () => string> = {
  name: () => t('Tên§phần'),
  method: () => t('Method§phần'),
  url: () => t('URL§phần'),
  headers: () => t('Header'),
  params: () => t('Tham số§phần'),
  pathVariables: () => t('Biến đường dẫn'),
  body: () => t('Body§phần'),
  auth: () => t('Xác thực§phần'),
  scripts: () => t('Script§phần'),
  variables: () => t('Biến§phần'),
  examples: () => t('Ví dụ§phần'),
  settings: () => t('Cài đặt§phần'),
  docs: () => t('Tài liệu§phần'),
  link: () => t('Request gốc'),
  order: () => t('Thứ tự§phần'),
  environments: () => t('Môi trường đi kèm'),
  runs: () => t('Cách chạy§đã lưu'),
  tags: () => t('Nhãn§phần'),
  extends: () => t('Kế thừa§phần'),
  color: () => t('Màu§phần'),
};

export const partName = (part: string): string => PARTS[part]?.() ?? part;

/** "Header: thêm X-Trace", "Body: đổi 3 dòng". */
export function describePart({ part, kind, name, lines }: PartChange): string {
  const values = { part: partName(part) };
  if (lines) return t('{part}: đổi {count} dòng', { ...values, count: lines });
  // `text` là chữ của body hay script, tên đó không nói thêm được gì.
  if (name === 'text') return t('{part}: đổi nội dung', values);
  if (name) {
    const named = { ...values, name };
    if (kind === 'added') return t('{part}: thêm {name}', named);
    if (kind === 'removed') return t('{part}: bỏ {name}', named);
    return t('{part}: đổi {name}', named);
  }
  if (kind === 'added') return t('{part}: thêm mới', values);
  if (kind === 'removed') return t('{part}: đã bỏ', values);
  return t('{part}: đã đổi', values);
}

export interface Look {
  icon: LucideIcon;
  label: () => string;
  tone: 'ok' | 'info' | 'error' | 'warn';
}

const added: Look = { icon: Plus, label: () => t('Thêm§việc'), tone: 'ok' };
const changed: Look = { icon: Pencil, label: () => t('Đổi§việc'), tone: 'info' };
const removed: Look = { icon: Trash2, label: () => t('Xóa§việc'), tone: 'error' };
const moved: Look = { icon: ArrowRightLeft, label: () => t('Chuyển chỗ'), tone: 'info' };

export const LOOKS: Record<ChangeAction | HistoryAction, Look> = {
  added,
  created: added,
  changed,
  edited: changed,
  removed,
  moved,
  conflict: { icon: TriangleAlert, label: () => t('Xung đột'), tone: 'warn' },
  restored: { icon: RotateCcw, label: () => t('Đưa về§việc'), tone: 'info' },
  imported: { icon: FolderDown, label: () => t('Nhập§việc'), tone: 'ok' },
  baseline: { icon: CircleDot, label: () => t('Bản đầu'), tone: 'info' },
};

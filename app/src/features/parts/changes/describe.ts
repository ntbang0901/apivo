import {
  ArrowRightLeft,
  CircleDot,
  FolderDown,
  type LucideIcon,
  Pencil,
  Plus,
  RefreshCw,
  RotateCcw,
  Trash2,
  TriangleAlert,
} from 'lucide-react';
import type {
  ChangeAction,
  GrpcDefinition,
  GrpcOptions,
  HistoryAction,
  MockMatch,
  PartChange,
  SocketConnection,
} from '@/engine/api';
import { settingTitle } from '@/features/parts/sendSettings';
import { t } from '@/i18n';
import { partName } from '@/shell/partNames';
import { nodeOf } from '@/state/tree';

const CONNECTION: Record<keyof SocketConnection, () => string> = {
  protocols: () => 'Subprotocol',
  reconnectAttempts: () => t('Số lần nối lại khi đứt'),
  reconnectIntervalMs: () => t('Đợi giữa hai lần'),
  maxMessageMb: () => t('Cỡ tin lớn nhất'),
};

const MATCHING: Record<keyof MockMatch, () => string> = {
  body: () => t('So cả body'),
  headers: () => t('So cả các header này'),
  loose: () => t('Chấp nhận đường dẫn gõ sai chút ít'),
};

const DEFINITION: Record<keyof GrpcDefinition, () => string> = {
  reflection: () => t('Hỏi server (reflection)'),
  files: () => t('File .proto'),
  importPaths: () => t('Đường import'),
};

const CALLING: Record<keyof GrpcOptions, () => string> = {
  deadlineMs: () => t('Hạn chờ'),
  serverName: () => t('Tên server trong chứng chỉ'),
  showDefaults: () => t('Hiện cả trường có giá trị mặc định'),
  maxMessageMb: () => t('Tin nhận lớn nhất'),
};

/** Khóa app không biết thì giữ nguyên. */
const own = (names: Partial<Record<string, () => string>>, name: string): string =>
  names[name]?.() ?? name;

/** Tên của một mục con như người dùng thấy, hoặc `null` khi nói ra cũng không thêm được gì. */
export function nameIn(part: string, name: string): string | null {
  switch (part) {
    case 'settings':
      return settingTitle(name) ?? name;
    case 'scripts':
      return name === 'beforeRequest' ? t('Trước khi gửi') : t('Sau khi nhận');
    case 'environments':
      return nodeOf(name)?.name ?? null;
    case 'connection':
      return own(CONNECTION, name);
    case 'match':
      return own(MATCHING, name);
    case 'definition':
      return own(DEFINITION, name);
    case 'options':
      return own(CALLING, name);
    case 'grpc':
    case 'link':
    case 'address':
      return null;
    default:
      return name;
  }
}

/** "Headers: thêm X-Trace", "Body: đổi 3 dòng". */
export function describePart(change: PartChange): string {
  const { kind, lines } = change;
  const values = { part: partName(change.part) };
  if (lines) return t('{part}: đổi {count} dòng', { ...values, count: lines });
  // `text` là chữ của body hay của tin, tên đó không nói thêm được gì.
  if (change.name === 'text') return t('{part}: đổi nội dung', values);
  const name = change.name && nameIn(change.part, change.name);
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
  synced: { icon: RefreshCw, label: () => t('Nhận từ server'), tone: 'info' },
  baseline: { icon: CircleDot, label: () => t('Bản đầu'), tone: 'info' },
};

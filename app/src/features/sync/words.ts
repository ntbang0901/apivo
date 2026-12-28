import {
  CircleCheck,
  CircleDashed,
  CloudOff,
  KeyRound,
  type LucideIcon,
  Pause,
  RefreshCw,
  TriangleAlert,
} from 'lucide-react';
import type { Kind, LinkState } from '@/engine/api';
import { kindName } from '@/features/parts/kindName';
import { formatDate, t } from '@/i18n';
import { partName } from '@/shell/partNames';

export interface StatusWords {
  icon: LucideIcon;
  text: string;
  /** Cần người dùng để mắt tới. */
  alert?: boolean;
  spinning?: boolean;
}

/** Loại của thứ đồng bộ nhắc tới: ngoài những loại trong cây còn có monitor và file dùng chung. */
export function partKind(kind: string): string {
  if (kind === 'monitor') return 'Monitor';
  if (kind === 'file') return 'File';
  return kindName(kind as Kind);
}

/** Khóa của monitor, file dùng chung và `s1post.yaml`, cùng những file đi theo một mock. */
const BESIDE_PARTS: Record<string, () => string> = {
  text: () => t('Nội dung'),
  data: () => t('Nội dung'),
  tooLarge: () => t('Nội dung'),
  files: () => t('Code và dữ liệu'),
  targets: () => t('Thứ được chạy'),
  known: () => t('Request đã chọn'),
  schedule: () => t('Lịch chạy'),
  run: () => t('Cách chạy§đã lưu'),
  send: () => t('Cách gửi'),
  alert: () => t('Thông báo'),
  headerPresets: () => t('Mẫu header'),
};

/** Tên một trường đang đụng, như người dùng thấy ở khung soạn. */
export const fieldName = (key: string): string => BESIDE_PARTS[key]?.() ?? partName(key);

const time = (at: number) => {
  const today = new Date(at).toDateString() === new Date().toDateString();
  return formatDate(
    at,
    today ? { hour: 'numeric', minute: '2-digit' } : { day: '2-digit', month: '2-digit' },
  );
};

const unsent = (count: number) => t('còn {count} thay đổi chưa gửi', { count });

/** Một dòng nói đang đồng bộ tới đâu, cho thanh dưới và đầu mục Đồng bộ. */
export function statusOf(state: LinkState): StatusWords {
  const { phase, pending, questions, why, held, syncedAt } = state;
  if (phase === 'stopped' && why === 'removals') {
    const count = state.removals.length;
    return { icon: TriangleAlert, text: t('{count} mục biến mất', { count }), alert: true };
  }
  if (questions > 0) {
    return {
      icon: TriangleAlert,
      text: t('{count} chỗ cần chọn', { count: questions }),
      alert: true,
    };
  }
  if (phase === 'signedOut') return { icon: KeyRound, text: t('Đã đăng xuất'), alert: true };
  if (phase === 'stopped') {
    const text = why === 'gone' ? t('Không còn workspace trên server') : t('Đồng bộ đang dừng');
    return { icon: TriangleAlert, text, alert: true };
  }
  if (phase === 'offline') {
    const text = pending > 0 ? `${t('Mất mạng')}, ${unsent(pending)}` : t('Mất mạng');
    return { icon: CloudOff, text };
  }
  if (phase === 'paused') return { icon: Pause, text: t('Đồng bộ đang tạm dừng') };
  if (phase === 'working') {
    const text =
      pending > 0 ? t('Đang gửi {count} thay đổi', { count: pending }) : t('Đang đồng bộ');
    return { icon: RefreshCw, text, spinning: true };
  }
  if (pending > 0)
    return { icon: CircleDashed, text: unsent(pending).replace(/^./, (c) => c.toUpperCase()) };
  // Còn thứ chưa ghép hay chưa gửi được thì không nói "đã đồng bộ" trống không.
  if (syncedAt && held > 0) {
    const values = { time: time(syncedAt), count: held };
    return { icon: CircleDashed, text: t('Đã đồng bộ {time}, {count} mục đang chờ', values) };
  }
  const text = syncedAt ? t('Đã đồng bộ {time}', { time: time(syncedAt) }) : t('Chưa đồng bộ');
  return { icon: syncedAt ? CircleCheck : CircleDashed, text };
}

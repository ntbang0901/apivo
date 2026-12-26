import type { ChangeAction, FileChange } from '@/engine/api';
import { t } from '@/i18n';
import { namedOr } from '@/ui/ItemName';

const ONE: Record<ChangeAction, (name: string) => string> = {
  added: (name) => t('Thêm {name}', { name }),
  changed: (name) => t('Sửa {name}', { name }),
  removed: (name) => t('Xóa {name}', { name }),
  moved: (name) => t('Chuyển {name}', { name }),
  conflict: (name) => t('Ghép {name}', { name }),
};

const MANY: Record<ChangeAction, (count: number) => string> = {
  added: (count) => t('Thêm {count} mục', { count }),
  changed: (count) => t('Sửa {count} mục', { count }),
  removed: (count) => t('Xóa {count} mục', { count }),
  moved: (count) => t('Chuyển {count} mục', { count }),
  conflict: (count) => t('Ghép {count} mục', { count }),
};

/** Lời commit gợi ý từ những gì được chọn. */
export function suggestion(changes: FileChange[]): string {
  const [first] = changes;
  if (!first) return '';
  if (changes.length === 1) return ONE[first.action](namedOr(first.name));
  const same = changes.every(({ action }) => action === first.action);
  const text = same
    ? MANY[first.action](changes.length)
    : t('Cập nhật {count} mục', { count: changes.length });
  const [group] = first.trail;
  const inOne = group && changes.every(({ trail }) => trail[0] === group);
  return inOne ? t('{what} trong {group}', { what: text, group }) : text;
}

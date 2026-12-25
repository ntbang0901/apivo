import { call } from '@/engine/client';
import { t } from '@/i18n';
import { nodeOf, pathTo } from '@/state/tree';
import { activeEnvironment } from '@/state/variables';
import { ask } from '@/ui/dialogs';
import { toast, toastError } from '@/ui/toast';

interface Move {
  name: string;
  value: string;
  /** Phần tử đang soạn. */
  place: string | null;
}

/**
 * Cất một giá trị vào biến bí mật, chỉ nằm trong kho mã hóa của máy này. Trả về `{{tên}}` để đặt
 * vào chỗ cũ, hoặc `null` khi người dùng đổi ý.
 */
export async function moveToSecret({ name, value, place }: Move): Promise<string | null> {
  const collection = place ? pathTo(place)[0]?.id : undefined;
  const scope = activeEnvironment() ?? collection ?? 'globals';
  const chosen = await ask({
    title: t('Cất vào biến bí mật'),
    label: t('Tên biến trong {scope}', { scope: nodeOf(scope)?.name ?? t('biến toàn cục') }),
    initial: name,
    submitLabel: t('Cất'),
    check: (text) =>
      /[{}\s]/.test(text.trim()) ? t('Tên không được có dấu cách hay dấu ngoặc nhọn') : null,
  });
  if (!chosen) return null;
  try {
    await call('variables.set', { scope, name: chosen, value, secret: true });
    toast(t('Đã cất vào {{{name}}}', { name: chosen }), { kind: 'ok' });
    return `{{${chosen}}}`;
  } catch (error) {
    toastError(t('Chưa cất được'), error);
    return null;
  }
}

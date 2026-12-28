import { t } from '@/i18n';
import { fold } from '@/search/match';
import { declareVariable } from '@/state/keepVariable';
import { nodeOf, pathTo } from '@/state/tree';
import { activeEnvironment } from '@/state/variables';
import { ask } from '@/ui/dialogs';
import { toast, toastError } from '@/ui/toast';
import { nameProblem } from './variableName';

/** Nơi hợp lý nhất để đặt biến mới: môi trường đang chọn, rồi collection đang soạn. */
export function nearestScope(place: string | null): string {
  const root = place ? pathTo(place)[0] : undefined;
  return activeEnvironment() ?? (root?.kind === 'collection' ? root.id : 'globals');
}

export const scopeName = (scope: string): string => nodeOf(scope)?.name ?? t('globals');

const SECRET_WORDS = /token|secret|password|passwd|matkhau|apikey|accesskey|privatekey|credential/;

/** Tên nghe như của một bí mật, dù viết kiểu `api_key`, `apiKey` hay `mật khẩu`. */
export const soundsSecret = (name: string): boolean =>
  SECRET_WORDS.test(fold(name).replace(/[^a-z0-9]/g, ''));

/** Chữ tự nó đã là một chìa khóa, dù tên không nói gì: JWT, `Bearer …`, `sk-…`. */
export const looksSecret = (value: string): boolean =>
  /^\s*((bearer|basic)\s+\S{8,}|eyJ[\w-]+\.[\w-]+\.[\w-]*|(sk|pk|ghp|gho|xox[abp])[-_][\w-]{12,})\s*$/i.test(
    value,
  );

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
  const scope = nearestScope(place);
  const chosen = await ask({
    title: t('Move to a secret variable'),
    label: t('Variable name in {scope}', { scope: scopeName(scope) }),
    initial: name,
    submitLabel: t('Store'),
    check: nameProblem,
  });
  if (!chosen) return null;
  try {
    await declareVariable({ scope, name: chosen, value, secret: true });
    toast(t('Stored in {{{name}}}', { name: chosen }), { kind: 'ok' });
    return `{{${chosen}}}`;
  } catch (error) {
    toastError(t("Couldn't store it"), error);
    return null;
  }
}

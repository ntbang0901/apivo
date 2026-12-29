import { t } from '@/i18n';
import { fold } from '@/search/match';
import { declareVariable } from '@/state/keepVariable';
import { nodeOf, pathTo } from '@/state/tree';
import { activeEnvironment } from '@/state/variables';
import { ask } from '@/ui/dialogs';
import { toast, toastError } from '@/ui/toast';
import { nameProblem } from './variableName';

/** The most sensible place for a new variable: the selected environment, then the collection being edited. */
export function nearestScope(place: string | null): string {
  const root = place ? pathTo(place)[0] : undefined;
  return activeEnvironment() ?? (root?.kind === 'collection' ? root.id : 'globals');
}

export const scopeName = (scope: string): string => nodeOf(scope)?.name ?? t('globals');

const SECRET_WORDS = /token|secret|password|passwd|matkhau|apikey|accesskey|privatekey|credential/;

/** A name that sounds like a secret, whether `api_key`, `apiKey` or `mật khẩu`. */
export const soundsSecret = (name: string): boolean =>
  SECRET_WORDS.test(fold(name).replace(/[^a-z0-9]/g, ''));

/** The text itself is a key even if the name says nothing: JWT, `Bearer …`, `sk-…`. */
export const looksSecret = (value: string): boolean =>
  /^\s*((bearer|basic)\s+\S{8,}|eyJ[\w-]+\.[\w-]+\.[\w-]*|(sk|pk|ghp|gho|xox[abp])[-_][\w-]{12,})\s*$/i.test(
    value,
  );

interface Move {
  name: string;
  value: string;
  /** The item being edited. */
  place: string | null;
}

/**
 * Stores a value in a secret variable, kept only in this machine's encrypted storage. Returns `{{name}}` to
 * put in its place, or `null` when the user changes their mind.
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

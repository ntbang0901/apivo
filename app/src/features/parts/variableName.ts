import { t } from '@/i18n';

/** Why this name cannot be a variable. The engine rejects exactly these names when renaming. */
export function nameProblem(name: string): string | null {
  if (/[{}|]/.test(name)) return t('The name cannot contain braces or a pipe');
  return /^[$?]/.test(name.trim()) ? t('The name cannot start with $ or ?') : null;
}

import type { KeyInfo, KeyLimits } from '@/engine/api';
import { t } from '@/i18n';

const DAY = 86_400_000;
export const SOON = 7 * DAY;
export const UNUSED = 90 * DAY;

export type KeyState = 'active' | 'off' | 'expired' | 'revoked';

export function stateOf(key: KeyInfo, now: number): KeyState {
  if (key.revokedAt !== null) return 'revoked';
  if (key.expiresAt !== null && key.expiresAt <= now) return 'expired';
  return key.off ? 'off' : 'active';
}

export const expiresSoon = (key: KeyInfo, now: number) =>
  stateOf(key, now) === 'active' && key.expiresAt !== null && key.expiresAt - now <= SOON;

export const isUnused = (key: KeyInfo, now: number) =>
  stateOf(key, now) === 'active' && now - (key.usedAt ?? key.createdAt) > UNUSED;

export function actsName(acts: string | undefined): string {
  if (acts === 'read') return t('Read only');
  if (acts === 'run') return t('Read and run');
  if (acts === 'write') return t('Read and write');
  if (acts === 'backup') return t('Backup');
  return t('Everything its owner can do');
}

export function scopeName(limits: KeyLimits, workspaces: Map<string, string>): string {
  if (!limits.workspace) return t('All workspaces');
  const name = workspaces.get(limits.workspace) ?? t("A workspace you can't see");
  return limits.root ? t('One collection in {name}', { name }) : name;
}

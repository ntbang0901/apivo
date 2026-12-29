import type { VisibleVariable } from '@/engine/api';

export interface HostVariable {
  name: string;
  value: string;
}

/**
 * The variable that should replace a hardcoded host at the start of the address: its value contains `://` and
 * matches up to a `/`, `?` or the end. With several matches take the longest value, then the higher priority
 * variable. Secret variables are not suggested, since suggesting would reveal their value.
 */
export function hostVariable(url: string, variables: VisibleVariable[]): HostVariable | null {
  let found: HostVariable | null = null;
  for (const { name, value, secret, fromVault, shadowed } of variables) {
    if (secret || fromVault || shadowed || typeof value !== 'string') continue;
    if (!value.includes('://') || !url.startsWith(value)) continue;
    const next = url.charAt(value.length);
    const isWhole = next === '' || next === '/' || next === '?' || value.endsWith('/');
    if (isWhole && value.length > (found?.value.length ?? 0)) found = { name, value };
  }
  return found;
}

export const swapped = (url: string, { name, value }: HostVariable): string =>
  `{{${name}}}${url.slice(value.length)}`;

/** Only changes back the host part, keeping what was typed after. `null` when that part was edited. */
export function swappedBack(url: string, { name, value }: HostVariable): string | null {
  const token = `{{${name}}}`;
  return url.startsWith(token) ? `${value}${url.slice(token.length)}` : null;
}

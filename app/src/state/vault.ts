import { useEffect } from 'react';
import { create } from 'zustand';
import type { VaultItemView, VaultState } from '@/engine/api';
import { call, EngineError, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { dispatch, onEngine } from './events';

/** The holder of vault items when listed together with variables. */
export const VAULT = 'vault';
const PREFIX = 'vault:';

/** An item's name when listed with variables. */
export const vaultVariable = (name: string): string => PREFIX + name;

/** How an item is written in a request. */
export const vaultPlace = (name: string): string => `{{${vaultVariable(name)}}}`;

/** The item's vault name when `variable` points into it, otherwise `null`. */
export const vaultItemOf = (variable: string): string | null =>
  variable.startsWith(PREFIX) ? variable.slice(PREFIX.length).trim().normalize() : null;

interface Vault {
  /** `null` until first read. */
  state: VaultState | null;
  items: VaultItemView[] | null;
  problem: string | null;
}

/** The vault as the engine holds it. Values are never here. */
export const useVault = create<Vault>(() => ({ state: null, items: null, problem: null }));

let run = 0;

export async function readVault(): Promise<void> {
  const mine = ++run;
  try {
    const [state, items] = await Promise.all([call('vault.state'), call('vault.list')]);
    if (mine === run) useVault.setState({ state, items, problem: null });
  } catch (error) {
    if (mine === run) useVault.setState({ problem: errorMessage(error) });
  }
}

const follow = () => void readVault();
onEngine('vaultChanged', follow);
onEngine('resync', follow);

/** `s1post secret create` in a terminal can add items the running engine does not know about. */
async function lookOutside(): Promise<void> {
  const { items } = useVault.getState();
  if (!items) return;
  const now = await call('vault.list').catch(() => null);
  if (!now || JSON.stringify(now) === JSON.stringify(items)) return;
  // Suggestions and `{{vault:…}}` highlighting listen to this too.
  dispatch({ workspace: null, event: { type: 'vaultChanged' } }, null);
}
window.addEventListener('focus', () => void lookOutside());

const NONE: VaultItemView[] = [];

export function useVaultItems(): VaultItemView[] {
  const items = useVault((vault) => vault.items);
  const isUnread = items === null;
  useEffect(() => {
    if (isUnread) void readVault();
  }, [isUnread]);
  return items ?? NONE;
}

/** Why this item is not usable yet, or `null` when it is. */
export function vaultTrouble(name: string, items: VaultItemView[]): string | null {
  const item = items.find((one) => one.name === name);
  if (!item) return t('Not in the vault');
  if (!item.enabled) return t('Turned off in the vault');
  if (item.store !== null && item.storeName === null) return t('The store was deleted');
  return item.hasValue ? null : t('No value in the vault');
}

export interface VaultDraft {
  name?: string;
  value?: string;
  /** Opens at the external store part. */
  external?: boolean;
}

/** The dialogs live in the vault feature, while every input may need them. */
interface Prompts {
  /** `false` when the user changes their mind. */
  unlock: () => Promise<boolean>;
  /** The name of the item just added. */
  add: (draft: VaultDraft) => Promise<string | null>;
}

let prompts: Prompts = { unlock: async () => false, add: async () => null };

export function setVaultPrompts(next: Prompts): void {
  prompts = next;
}

export const askForVaultItem = (draft: VaultDraft = {}): Promise<string | null> =>
  prompts.add(draft);

/**
 * Does work needing an open vault. Locked, asks the password and retries. `undefined` when the user does not
 * unlock.
 */
export async function withVault<T>(work: () => Promise<T>): Promise<T | undefined> {
  for (;;) {
    try {
      return await work();
    } catch (error) {
      if (!(error instanceof EngineError) || error.code !== 'vaultLocked') throw error;
      if (!(await prompts.unlock())) return undefined;
    }
  }
}

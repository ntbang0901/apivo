import { useEffect } from 'react';
import { create } from 'zustand';
import type { VaultItemView, VaultState } from '@/engine/api';
import { call, EngineError, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { dispatch, onEngine } from './events';

/** Nơi giữ của các mục trong két, khi chúng đứng chung danh sách với biến. */
export const VAULT = 'vault';
const PREFIX = 'vault:';

/** Tên của một mục khi nó đứng chung danh sách với biến. */
export const vaultVariable = (name: string): string => PREFIX + name;

/** Cách viết một mục trong request. */
export const vaultPlace = (name: string): string => `{{${vaultVariable(name)}}}`;

/** Tên mục như trong két khi `variable` trỏ vào đó, không thì `null`. */
export const vaultItemOf = (variable: string): string | null =>
  variable.startsWith(PREFIX) ? variable.slice(PREFIX.length).trim().normalize() : null;

interface Vault {
  /** `null` khi chưa đọc lần nào. */
  state: VaultState | null;
  items: VaultItemView[] | null;
  problem: string | null;
}

/** Két như phần ruột đang giữ. Giá trị không bao giờ nằm ở đây. */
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

/** `s1post secret create` ở terminal thêm được mục mà phần ruột đang chạy không hay biết. */
async function lookOutside(): Promise<void> {
  const { items } = useVault.getState();
  if (!items) return;
  const now = await call('vault.list').catch(() => null);
  if (!now || JSON.stringify(now) === JSON.stringify(items)) return;
  // Gợi ý và cách tô màu `{{vault:…}}` cũng đang nghe tin này.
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

/** Vì sao mục này chưa dùng được, hoặc `null` khi dùng được. */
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
  /** Mở sẵn ở phần lấy từ kho ngoài. */
  external?: boolean;
}

/** Hộp thoại nằm ở tính năng két, còn nơi cần tới chúng là cả ô nhập. */
interface Prompts {
  /** `false` khi người dùng đổi ý. */
  unlock: () => Promise<boolean>;
  /** Tên của mục vừa thêm. */
  add: (draft: VaultDraft) => Promise<string | null>;
}

let prompts: Prompts = { unlock: async () => false, add: async () => null };

export function setVaultPrompts(next: Prompts): void {
  prompts = next;
}

export const askForVaultItem = (draft: VaultDraft = {}): Promise<string | null> =>
  prompts.add(draft);

/**
 * Làm một việc cần két đang mở. Két khóa thì hỏi mật khẩu rồi làm lại. `undefined` khi người dùng
 * không mở.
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

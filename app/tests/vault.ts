import type { ErrorCode, VaultItemView, VaultState } from '@/engine/api';
import { EngineError } from '@/engine/client';
import { useVault } from '@/state/vault';
import { type FakeEngine, fakeEngine } from './engine';

export const vaultItem = (name: string, change: Partial<VaultItemView> = {}): VaultItemView => ({
  id: `id ${name}`,
  name,
  note: '',
  domains: [],
  enabled: true,
  hasValue: true,
  usedAt: null,
  updatedAt: 0,
  store: null,
  place: null,
  storeName: null,
  fetchedAt: null,
  ...change,
});

export const OPEN: VaultState = {
  password: false,
  recovery: false,
  locked: false,
  inConsole: false,
};

export const PASSWORD = 'mat khau dung';

export interface FakeVault extends FakeEngine {
  names(): string[];
}

const failure = (code: ErrorCode, message: string) =>
  new EngineError({ code, message, detail: null });

type Answers = Parameters<typeof fakeEngine>[0];

/** A fake vault: locked it gives no values, and reports changes like the real engine. */
export function fakeVault(
  start: VaultItemView[],
  state: Partial<VaultState> = {},
  more: Answers = {},
): FakeVault {
  let items = start;
  let now = { ...OPEN, ...state };
  const removed = new Map<string, VaultItemView>();
  const changed = () => engine.emit({ type: 'vaultChanged' });
  const opened = () => {
    if (now.locked) throw failure('vaultLocked', 'két đang khóa');
  };
  const engine: FakeEngine = fakeEngine({
    'vault.state': () => now,
    'vault.list': () => items,
    'vault.uses': () => [],
    'vault.grants': () => [],
    'vault.reveal': ({ id }) => {
      opened();
      return `gia-tri-cua-${items.find((item) => item.id === id)?.name}`;
    },
    'vault.unlock': ({ words }) => {
      if (words !== PASSWORD) throw failure('invalid', 'mật khẩu chưa đúng');
      now = { ...now, locked: false };
      changed();
      return null;
    },
    'vault.add': ({ name, value }) => {
      opened();
      const item = vaultItem(name, { hasValue: Boolean(value) });
      items = [...items, item];
      changed();
      return item;
    },
    'vault.change': () => {
      changed();
      return null;
    },
    'vault.remove': ({ ids }) => {
      for (const item of items) if (ids.includes(item.id)) removed.set(item.id, item);
      items = items.filter(({ id }) => !ids.includes(id));
      changed();
      return null;
    },
    'vault.restore': ({ ids }) => {
      items = [...items, ...ids.flatMap((id) => removed.get(id) ?? [])];
      changed();
      return null;
    },
    ...more,
  });
  useVault.setState({ state: now, items, problem: null });
  return { ...engine, names: () => items.map(({ name }) => name).toSorted() };
}

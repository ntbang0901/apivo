import { useEffect, useState } from 'react';
import type { VaultItemView } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { withKeystore } from '@/state/keystore';
import { useVault, withVault } from '@/state/vault';
import { attempt } from './items';

/** `null` when the item is empty, or the vault is locked or unreadable. */
export async function readValue({ id }: VaultItemView): Promise<string | null> {
  const value = await attempt(t("Couldn't read the value"), () =>
    withKeystore(() => withVault(() => call('vault.reveal', { id }))),
  );
  return value ?? null;
}

/** Shows a value at most this many milliseconds, then masks it again. */
export const SEEN_FOR = 30_000;

/** The value being viewed. It lives only here; once masked it is gone from the interface. */
export function useSeen(item: VaultItemView | undefined) {
  const [value, setValue] = useState<string | null>(null);
  const isLocked = useVault(({ state }) => state?.locked ?? false);
  // Only when locking. When the vault was just unlocked to view this very value, the unlock event arrives
  // after the value.
  useEffect(() => {
    if (isLocked) setValue(null);
  }, [isLocked]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: the value was just replaced
  useEffect(() => setValue(null), [item?.id, item?.updatedAt]);
  useEffect(() => {
    if (value === null) return;
    const timer = setTimeout(() => setValue(null), SEEN_FOR);
    return () => clearTimeout(timer);
  }, [value]);
  return {
    value,
    toggle: async () => setValue(value === null && item ? await readValue(item) : null),
  };
}

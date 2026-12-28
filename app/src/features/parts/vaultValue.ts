import { useEffect, useState } from 'react';
import type { VaultItemView } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { withKeystore } from '@/state/keystore';
import { useVault, withVault } from '@/state/vault';
import { attempt } from './items';

/** `null` khi mục trống, két vẫn khóa hoặc không đọc được. */
export async function readValue({ id }: VaultItemView): Promise<string | null> {
  const value = await attempt(t("Couldn't read the value"), () =>
    withKeystore(() => withVault(() => call('vault.reveal', { id }))),
  );
  return value ?? null;
}

/** Hiện một giá trị lâu nhất chừng này mili giây rồi tự che lại. */
export const SEEN_FOR = 30_000;

/** Giá trị đang được xem. Nó chỉ sống ở đây, che lại là không còn trong giao diện. */
export function useSeen(item: VaultItemView | undefined) {
  const [value, setValue] = useState<string | null>(null);
  const isLocked = useVault(({ state }) => state?.locked ?? false);
  // Chỉ lúc khóa lại. Két vừa mở để xem đúng giá trị này thì tin mở két tới sau giá trị.
  useEffect(() => {
    if (isLocked) setValue(null);
  }, [isLocked]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: giá trị vừa bị thay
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

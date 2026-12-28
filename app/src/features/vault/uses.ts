import { useEffect, useState } from 'react';
import type { VaultUse } from '@/engine/api';
import { call, whileHere } from '@/engine/client';
import { t } from '@/i18n';
import { openPlace } from '@/shell/openPlace';
import { onEngine } from '@/state/events';

/** Các chỗ trong workspace đang mở có nhắc tới một mục, theo bản đã lưu. */
export function useVaultUses(isShown: boolean): VaultUse[] {
  const [uses, setUses] = useState<VaultUse[]>([]);
  useEffect(() => {
    // Mỗi lần đọc là đi qua cả workspace, nên tab đang khuất thì để tới lúc quay lại.
    if (!isShown) return;
    let isGone = false;
    const read = () => {
      const isHere = whileHere();
      // Không đếm được chỗ dùng thì trang két vẫn làm được mọi việc khác.
      call('vault.uses').then(
        (uses) => !isGone && isHere() && setUses(uses ?? []),
        () => {},
      );
    };
    read();
    const stops = [
      onEngine('itemsChanged', read),
      onEngine('vaultChanged', read),
      onEngine('resync', read),
    ];
    return () => {
      isGone = true;
      for (const stop of stops) stop();
    };
  }, [isShown]);
  return uses;
}

const PLACES: Record<string, () => string> = {
  url: () => t('URL'),
  params: () => 'Params',
  pathParams: () => 'Params',
  headers: () => 'Headers',
  auth: () => t('Authorization'),
  body: () => 'Body',
  scripts: () => 'Scripts',
  variables: () => t('Variables'),
  settings: () => t('Settings'),
  description: () => t('Docs'),
};

export const placeName = (place: string): string => PLACES[place]?.() ?? place;

export const openUse = ({ item, place }: VaultUse): Promise<void> =>
  openPlace(item, { pointer: `/${place}`, from: 0, to: 0 }, false);

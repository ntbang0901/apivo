import { useEffect, useState } from 'react';
import type { VaultUse } from '@/engine/api';
import { call, whileHere } from '@/engine/client';
import { t } from '@/i18n';
import { openPlace } from '@/shell/openPlace';
import { onEngine } from '@/state/events';

/** Places in the open workspace mentioning an item, by the saved version. */
export function useVaultUses(isShown: boolean): VaultUse[] {
  const [uses, setUses] = useState<VaultUse[]>([]);
  useEffect(() => {
    // Each read walks the whole workspace, so a hidden tab waits until it is shown again.
    if (!isShown) return;
    let isGone = false;
    const read = () => {
      const isHere = whileHere();
      // If usage cannot be counted the vault page still does everything else.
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

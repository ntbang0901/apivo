import type { BarredView } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { withVault } from '@/state/vault';
import { attempt } from './items';

/** Why a request sent by a script could not go yet. */
export const barredWords = ({ name, host }: BarredView): string =>
  t("A script couldn't send a request to {host}: “{name}” in the vault isn't allowed there.", {
    name,
    host,
  });

/** Allows the vault item to be sent to the host just blocked. `false` when nothing changed. */
export async function allowHost({ name, host }: BarredView): Promise<boolean> {
  const done = await attempt(t("Couldn't change the host list"), () =>
    withVault(async () => {
      await call('vault.allow', { name, host });
      return true;
    }),
  );
  return done === true;
}

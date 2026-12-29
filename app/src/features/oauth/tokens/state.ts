import { create } from 'zustand';
import type { TokenView } from '@/engine/api';
import { call, errorMessage, whileHere } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { t } from '@/i18n';
import { useSession } from '@/state/session';
import { confirm } from '@/ui/dialogs';
import { titleOf } from '../words';

/** The workspace's tokens. `null` means never read. */
export const useTokens = create<{ tokens: TokenView[] | null; problem: string | null }>(() => ({
  tokens: null,
  problem: null,
}));

useSession.subscribe(({ workspace }, before) => {
  if (workspace?.id !== before.workspace?.id) useTokens.setState({ tokens: null, problem: null });
});

let run = 0;

export async function readTokens(): Promise<void> {
  const mine = ++run;
  const isHere = whileHere();
  try {
    const tokens = await call('token.list');
    if (mine === run && isHere()) useTokens.setState({ tokens, problem: null });
  } catch (error) {
    if (mine === run && isHere()) useTokens.setState({ problem: errorMessage(error) });
  }
}

export const isOver = ({ expiresAt, canRefresh }: TokenView): boolean =>
  expiresAt !== null && expiresAt <= Date.now() && !canRefresh;

/** A token only lives on this machine, so deleting cannot be undone and must ask first. */
export async function removeTokens(tokens: TokenView[]): Promise<void> {
  const [first] = tokens;
  if (!first) return;
  const agreed = await confirm({
    title:
      tokens.length === 1
        ? t('Delete token “{name}”?', { name: titleOf(first) })
        : t('Delete {count} {count:token|tokens}?', { count: tokens.length }),
    message: t("Requests using a deleted token will need a new one. This can't be undone."),
    confirmLabel: t('Delete'),
    danger: true,
  });
  if (!agreed) return;
  await attempt(t("Couldn't delete the token"), () =>
    call('token.remove', { ids: tokens.map(({ id }) => id) }),
  );
}

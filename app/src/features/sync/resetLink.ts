import { call } from '@/engine/client';
import { t } from '@/i18n';
import { toast, toastError } from '@/ui/toast';
import { openConnect } from './ConnectDialog';
import { openForgot } from './ForgotPassword';

/** A link mailed to choose a new password: the address of the server, then its one-time code. */
const RESET = /^<?((https:\/\/[^\s?#]+?)\/reset\?code=s1p_[\w-]{43})>?$/;

/** The server a pasted reset link is for. `null` for any other text. */
export const serverOfReset = (text: string): string | null => RESET.exec(text.trim())?.[2] ?? null;

const bare = (address: string) => address.replace(/\/$/, '');

/**
 * Chooses a new password with a pasted link, over the connection to a server this machine knows: a
 * browser would stop at its self-signed certificate.
 */
export async function openReset(text: string): Promise<void> {
  const [, link = '', address = ''] = RESET.exec(text.trim()) ?? [];
  try {
    const known = (await call('remote.list')).find((one) => bare(one.address) === address);
    if (known) {
      const { id: server, address: at, pin } = known;
      return void openForgot({ server, address: at, pin }, link);
    }
    const found = await call('remote.peek', { text: address });
    if (!found.unconfirmed && !found.moved) return void openForgot(found, link);
    // Someone has to compare the fingerprint, or hear that the server moved, before a password
    // goes there.
    toast(t('Connect to this server first, then choose “Forgot password?” and paste the link.'), {
      timeout: 12_000,
    });
    void openConnect(address);
  } catch (error) {
    toastError(t("Couldn't open the reset link"), error);
  }
}

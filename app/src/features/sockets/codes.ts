import { t } from '@/i18n';

/** The meaning of a close code by RFC 6455. */
export function meaningOf(code: number): string | null {
  if (code >= 4000 && code <= 4999) return t("The server's own code, see its documentation");
  if (code >= 3000 && code <= 3999) return t("A code of the server's library or framework");
  const known: Record<number, () => string> = {
    1000: () => t('Normal close'),
    1001: () => t('One side is going away, such as a server shutting down'),
    1002: () => t('One side received a frame that breaks the protocol'),
    1003: () => t('Received a kind of data it cannot handle'),
    1005: () => t('The closing side sent no code'),
    1006: () => t('The connection dropped without a closing message'),
    1007: () => t('The message content does not match its type, such as text that is not UTF-8'),
    1008: () => t("The message breaks the server's rules"),
    1009: () => t('The message is larger than the other side accepts'),
    1010: () => t('The client requires an extension the server does not have'),
    1011: () => t('The server hit an internal error'),
    1012: () => t('The server is restarting'),
    1013: () => t('The server is overloaded, try again later'),
    1014: () => t('A proxy got a bad reply from the server behind it'),
    1015: () => t('TLS handshake failed'),
  };
  return known[code]?.() ?? null;
}

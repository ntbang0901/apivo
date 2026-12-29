import { t } from '@/i18n';

/** Headers the app always sets when opening a WebSocket; a typed row of the same name is not sent. */
export const HANDSHAKE: Record<string, () => string> = {
  connection: () => t('Asks to switch protocols'),
  upgrade: () => t('Asks to switch protocols'),
  'sec-websocket-key': () => t('Lets the server prove it speaks WebSocket'),
  'sec-websocket-version': () => t('WebSocket version'),
};

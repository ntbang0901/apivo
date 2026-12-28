import { t } from '@/i18n';

/** Những header app luôn đặt khi xin mở WebSocket, dòng người dùng gõ trùng tên không được gửi. */
export const HANDSHAKE: Record<string, () => string> = {
  connection: () => t('Asks to switch protocols'),
  upgrade: () => t('Asks to switch protocols'),
  'sec-websocket-key': () => t('Lets the server prove it speaks WebSocket'),
  'sec-websocket-version': () => t('WebSocket version'),
};

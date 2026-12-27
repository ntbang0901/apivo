import { t } from '@/i18n';

/** Những header app luôn đặt khi xin mở WebSocket, dòng người dùng gõ trùng tên không được gửi. */
export const HANDSHAKE: Record<string, () => string> = {
  connection: () => t('Xin đổi giao thức'),
  upgrade: () => t('Xin đổi giao thức'),
  'sec-websocket-key': () => t('Để server chứng minh nó hiểu WebSocket'),
  'sec-websocket-version': () => t('Phiên bản WebSocket'),
};

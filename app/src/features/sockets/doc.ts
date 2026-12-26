import type { Doc, RequestDoc, WebSocketDoc } from '@/engine/api';
import { t } from '@/i18n';
import { blankSettings } from '@/state/blank';

export const isSocketAddress = (url: string): boolean => /^\s*wss?:\/\//i.test(url);

const blank = (): WebSocketDoc => ({
  name: t('WebSocket mới'),
  description: '',
  tags: [],
  url: '',
  params: [],
  pathParams: [],
  headers: [],
  auth: null,
  message: { type: 'text', text: '' },
  messages: [],
  settings: blankSettings(),
  connection: {
    protocols: [],
    reconnectAttempts: null,
    reconnectIntervalMs: null,
    maxMessageMb: null,
  },
});

export const blankSocket = (): Doc & WebSocketDoc => ({ kind: 'websocket', ...blank() });

/** Giữ những gì request và WebSocket cùng có: địa chỉ, xác thực, header, cài đặt. */
export function socketFrom(request: RequestDoc): Doc {
  const { name, description, tags, url, params, pathParams, headers, auth, settings } = request;
  const shared = { description, tags, url, params, pathParams, headers, auth, settings };
  return { ...blankSocket(), ...shared, ...(name !== t('Request mới') && { name }) };
}

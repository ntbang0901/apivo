import type { Doc, RequestDoc, WebSocketDoc } from '@/engine/api';
import { t } from '@/i18n';
import { blankSettings, isUnnamed } from '@/state/blank';

export const isSocketAddress = (url: string): boolean => /^\s*wss?:\/\//i.test(url);

export const blankSocket = (): Doc & WebSocketDoc => ({
  kind: 'websocket',
  name: t('New WebSocket§name'),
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

/** Keeps what requests and WebSockets share: address, authorization, headers, settings. */
export function socketFrom(request: RequestDoc): Doc {
  const { name, description, tags, url, params, pathParams, headers, auth, settings } = request;
  const shared = { description, tags, url, params, pathParams, headers, auth, settings };
  return { ...blankSocket(), ...shared, ...(!isUnnamed(name) && { name }) };
}

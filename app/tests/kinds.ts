import type { Doc, RequestDoc, WebSocketDoc } from '@/engine/api';
import type { ItemKind } from '@/shell/registry';
import { blankSettings } from '@/state/blank';

/** A WebSocket file as the engine reads it. */
export const socket = (change: Partial<WebSocketDoc> = {}): Doc & { kind: 'websocket' } => ({
  kind: 'websocket',
  name: 'Request mới',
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
  ...change,
});

/** An item kind already editable, to test what the window frame does with a new kind. */
export const fakeSocketKind = (calls: string[] = []): ItemKind => ({
  kind: 'websocket',
  title: () => 'WebSocket',
  label: 'WS',
  blank: () => socket(),
  from: ({ name, description, tags, url, params, pathParams, headers, auth }: RequestDoc) =>
    socket({ name, description, tags, url, params, pathParams, headers, auth }),
  go: { title: () => 'Nối', enabled: () => true, run: (id) => calls.push(`go ${id}`) },
  stop: { enabled: () => false, run: (id) => calls.push(`stop ${id}`) },
});

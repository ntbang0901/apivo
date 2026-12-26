import type { Doc, RequestDoc, WebSocketDoc } from '@/engine/api';
import type { ItemKind } from '@/shell/registry';
import { blankSettings } from '@/state/blank';

/** Một file WebSocket như phần ruột đọc ra. */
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

/** Một loại mục đã soạn được, để thử những gì khung cửa sổ làm với loại mới. */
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

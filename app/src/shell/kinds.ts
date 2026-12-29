import type { Kind } from '@/engine/api';
import { type ItemKind, itemKindOf } from './registry';

/** An item kind no feature can edit yet, though its file still shows in the tree. */
const UNCOMPOSED: Partial<Record<Kind, Pick<ItemKind, 'title' | 'label'>>> = {
  websocket: { title: () => 'WebSocket', label: 'WS' },
};

export const kindTitle = (kind: Kind): string =>
  (itemKindOf(kind) ?? UNCOMPOSED[kind])?.title() ?? 'Request';

export const kindLabel = (kind: Kind): string =>
  (itemKindOf(kind) ?? UNCOMPOSED[kind])?.label ?? kind.toUpperCase();

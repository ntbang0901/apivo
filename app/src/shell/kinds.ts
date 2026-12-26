import type { Kind } from '@/engine/api';
import { type ItemKind, itemKindOf } from './registry';

/** Loại mục mà chưa tính năng nào soạn được, nhưng file của nó vẫn hiện trong cây. */
const UNCOMPOSED: Partial<Record<Kind, Pick<ItemKind, 'title' | 'label'>>> = {
  websocket: { title: () => 'WebSocket', label: 'WS' },
};

export const kindTitle = (kind: Kind): string =>
  (itemKindOf(kind) ?? UNCOMPOSED[kind])?.title() ?? 'Request';

export const kindLabel = (kind: Kind): string =>
  (itemKindOf(kind) ?? UNCOMPOSED[kind])?.label ?? kind.toUpperCase();

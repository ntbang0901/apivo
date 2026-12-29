import {
  Database,
  Folder,
  FolderOpen,
  Globe,
  Layers,
  Library,
  type LucideIcon,
  Server,
} from 'lucide-react';
import type { Kind, TreeNode } from '@/engine/api';
import type { OpenDoc } from '@/state/docs';
import { GLOBALS, isItem } from '@/state/tree';
import { MethodLabel } from '@/ui/Labels';
import { kindLabel } from './kinds';

const KIND_ICONS: Partial<Record<Kind, LucideIcon>> = {
  collection: Library,
  folder: Folder,
  environment: Layers,
  dataset: Database,
  mock: Server,
};

type Shown = Pick<TreeNode, 'id' | 'kind' | 'method' | 'color'>;

/**
 * To draw the icon of an item being edited: a draft is not in the tree, and a just changed method is not
 * saved.
 */
export const iconNode = ({ id, doc }: OpenDoc): Shown => ({
  id,
  kind: doc.kind,
  method: doc.kind === 'request' ? doc.method : null,
  color: null,
});

interface Props {
  node: Shown;
  open?: boolean;
  /** Sits in a vertical list, so names must line up in a column. */
  column?: boolean;
}

/** An icon identifying the item kind: a request's method name, another kind's label, or an icon. */
export function ItemIcon({ node, open, column = false }: Props) {
  if (isItem(node.kind)) {
    const method = node.kind === 'request' ? (node.method ?? 'GET') : kindLabel(node.kind);
    return <MethodLabel method={method} short column={column} />;
  }
  if (node.id === GLOBALS) return <Globe size={14} aria-hidden />;
  const Icon = (open && node.kind === 'folder' ? FolderOpen : KIND_ICONS[node.kind]) ?? Folder;
  return <Icon size={14} aria-hidden style={node.color ? { color: node.color } : undefined} />;
}

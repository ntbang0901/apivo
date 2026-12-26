import {
  Database,
  Folder,
  FolderOpen,
  Globe,
  Layers,
  Library,
  type LucideIcon,
} from 'lucide-react';
import type { Kind, TreeNode } from '@/engine/api';
import { GLOBALS } from '@/state/tree';
import { MethodLabel } from '@/ui/Labels';

export const KIND_ICONS: Record<Exclude<Kind, 'request'>, LucideIcon> = {
  collection: Library,
  folder: Folder,
  environment: Layers,
  dataset: Database,
};

interface Props {
  node: Pick<TreeNode, 'id' | 'kind' | 'method' | 'color'>;
  open?: boolean;
  /** Đang nằm trong một danh sách dọc, nên các tên phải thẳng cột. */
  column?: boolean;
}

/** Hình nhận ra loại phần tử: tên method của request, hoặc biểu tượng. */
export function ItemIcon({ node, open, column = false }: Props) {
  if (node.kind === 'request') {
    return <MethodLabel method={node.method ?? 'GET'} short column={column} />;
  }
  if (node.id === GLOBALS) return <Globe size={14} aria-hidden />;
  const Icon = open && node.kind === 'folder' ? FolderOpen : KIND_ICONS[node.kind];
  return <Icon size={14} aria-hidden style={node.color ? { color: node.color } : undefined} />;
}

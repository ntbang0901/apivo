import { GitMerge, History, type LucideIcon, Play } from 'lucide-react';
import type { ChatItem } from '@/engine/api';
import { ItemIcon } from '@/shell/ItemIcon';
import { useTree } from '@/state/tree';

const PAST: Partial<Record<ChatItem['kind'], LucideIcon>> = {
  send: History,
  run: Play,
  conflict: GitMerge,
};

/** Tells what an attached thing is, with the same mark it has in the sidebar. */
export function ItemMark({ item }: { item: ChatItem }) {
  const node = useTree(({ nodes }) => nodes[item.id]);
  if (node) return <ItemIcon node={node} />;
  const Icon = PAST[item.kind];
  return Icon ? <Icon size={13} strokeWidth={1.2} absoluteStrokeWidth aria-hidden /> : null;
}

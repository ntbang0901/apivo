import { Link2 } from 'lucide-react';
import type { TreeNode } from '@/engine/api';
import { linkMenu } from '@/features/parts/linked';
import { t } from '@/i18n';
import { useLinked } from '@/state/linked';
import { openItem } from '@/state/tabs';
import { useTree } from '@/state/tree';
import { Button } from '@/ui/Button';
import { namedOr } from '@/ui/ItemName';
import { Menu, type MenuEntry } from '@/ui/Menu';
import { reuse } from './actions';
import styles from './LinkChip.module.css';
import { partName } from './parts';

/** Cạnh tên request: nó theo bản gốc nào, hoặc có những bản nào theo nó. */
export function LinkChip({ id }: { id: string }) {
  const linked = useLinked(id);
  const nodes = useTree((state) => state.nodes);
  const node = nodes[id];
  if (!node) return null;
  return (
    <>
      {linked?.origin && (
        <Chip
          text={t('Theo “{name}”', { name: namedOr(linked.origin.name) })}
          items={() => [
            ...linkMenu(node),
            ...(linked.own.length ? ['-' as const, { heading: t('Đang viết riêng') }] : []),
            ...linked.own.map((part) => ({
              label: t('Dùng lại “{part}” của bản gốc', { part: partName(part) }),
              onSelect: () => void reuse(id, part),
            })),
          ]}
        />
      )}
      <Copies copies={Object.values(nodes).filter(({ link }) => link?.to === id && !link.lost)} />
    </>
  );
}

function Copies({ copies }: { copies: TreeNode[] }) {
  if (!copies.length) return null;
  return (
    <Chip
      text={t('{count} bản theo request này', { count: copies.length })}
      items={() => [
        { heading: t('Đổi ở đây là đổi cả ở') },
        ...copies.map((copy) => ({
          label: namedOr(copy.name),
          icon: Link2,
          onSelect: () => openItem(copy.id),
        })),
      ]}
    />
  );
}

function Chip({ text, items }: { text: string; items: () => MenuEntry[] }) {
  return (
    <Menu items={items}>
      <Button size="sm" variant="ghost" icon={Link2} className={styles.chip}>
        <span className={styles.text}>{text}</span>
      </Button>
    </Menu>
  );
}

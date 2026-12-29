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

/** Beside the request name: which original it follows, or which copies follow it. */
export function LinkChip({ id }: { id: string }) {
  const linked = useLinked(id);
  const nodes = useTree((state) => state.nodes);
  const node = nodes[id];
  if (!node) return null;
  return (
    <>
      {linked?.origin && (
        <Chip
          text={t('Follows “{name}”', { name: namedOr(linked.origin.name) })}
          items={() => [
            ...linkMenu(node),
            ...(linked.own.length ? ['-' as const, { heading: t('Written here') }] : []),
            ...linked.own.map((part) => ({
              label: t('Use “{part}” from the original', { part: partName(part) }),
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
      text={t('{count} {count:copy follows|copies follow} this request', { count: copies.length })}
      items={() => [
        { heading: t('Changes here also apply to') },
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

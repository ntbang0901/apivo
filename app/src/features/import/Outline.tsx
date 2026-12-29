import { ChevronDown, ChevronRight, Folder } from 'lucide-react';
import { useState } from 'react';
import type { OutlineNode } from '@/engine/api';
import { t } from '@/i18n';
import { ItemIcon } from '@/shell/ItemIcon';
import { isItem } from '@/state/tree';
import { ItemName } from '@/ui/ItemName';
import styles from './Outline.module.css';

interface Props {
  nodes: OutlineNode[];
  /** Number of items not sent along because the collection is too large. */
  more: number;
  isOpen: boolean;
}

/** A condensed tree, so the user can tell this is what they want to import. */
export function Outline({ nodes, more, isOpen }: Props) {
  const [open, setOpen] = useState(isOpen);
  if (!nodes.length) return <p className={styles.more}>{t('No requests')}</p>;
  if (!open) {
    return (
      <button type="button" className={styles.toggle} onClick={() => setOpen(true)}>
        <ChevronRight size={13} aria-hidden />
        {t('Look inside')}
      </button>
    );
  }
  return (
    <div className={styles.outline}>
      <Nodes nodes={nodes} depth={0} />
      {more > 0 && <p className={styles.more}>{t('and {count} more', { count: more })}</p>}
    </div>
  );
}

function Nodes({ nodes, depth }: { nodes: OutlineNode[]; depth: number }) {
  return nodes.map((node, index) => <Node key={index} node={node} depth={depth} />);
}

function Node({ node, depth }: { node: OutlineNode; depth: number }) {
  // Two outer levels are enough to recognize a collection; deeper ones open on demand.
  const [open, setOpen] = useState(depth < 1);
  const style = { paddingLeft: 8 + depth * 16 };
  if (isItem(node.kind)) {
    return (
      <div className={styles.row} style={style}>
        <ItemIcon node={{ ...node, id: '', color: null }} column />
        <span className={styles.name}>
          <ItemName name={node.name} />
        </span>
      </div>
    );
  }
  const Arrow = open ? ChevronDown : ChevronRight;
  return (
    <>
      <button
        type="button"
        aria-expanded={open}
        className={styles.row}
        style={style}
        onClick={() => setOpen(!open)}
      >
        <Arrow size={13} aria-hidden />
        <Folder size={14} aria-hidden />
        <span className={styles.name}>
          <ItemName name={node.name} />
        </span>
      </button>
      {open && <Nodes nodes={node.children} depth={depth + 1} />}
    </>
  );
}

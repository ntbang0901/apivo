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
  /** Số phần tử không gửi kèm vì collection quá lớn. */
  more: number;
  isOpen: boolean;
}

/** Cây rút gọn, để người dùng nhận ra đây có đúng là thứ mình muốn nhập không. */
export function Outline({ nodes, more, isOpen }: Props) {
  const [open, setOpen] = useState(isOpen);
  if (!nodes.length) return <p className={styles.more}>{t('Chưa có request nào')}</p>;
  if (!open) {
    return (
      <button type="button" className={styles.toggle} onClick={() => setOpen(true)}>
        <ChevronRight size={13} aria-hidden />
        {t('Xem bên trong')}
      </button>
    );
  }
  return (
    <div className={styles.outline}>
      <Nodes nodes={nodes} depth={0} />
      {more > 0 && <p className={styles.more}>{t('và {count} mục nữa', { count: more })}</p>}
    </div>
  );
}

function Nodes({ nodes, depth }: { nodes: OutlineNode[]; depth: number }) {
  return nodes.map((node, index) => <Node key={index} node={node} depth={depth} />);
}

function Node({ node, depth }: { node: OutlineNode; depth: number }) {
  // Hai cấp ngoài đủ để nhận ra collection; sâu hơn thì ai cần sẽ mở.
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

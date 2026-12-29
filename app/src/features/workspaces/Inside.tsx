import { ChevronRight, Folders, TriangleAlert } from 'lucide-react';
import { useState } from 'react';
import type { TreeNode, TreeView } from '@/engine/api';
import { t } from '@/i18n';
import { ItemIcon } from '@/shell/ItemIcon';
import { ItemName } from '@/ui/ItemName';
import { EmptyState } from '@/ui/Notice';
import { Checkbox } from '@/ui/Toggle';
import styles from './TakeDialog.module.css';
import { nodesIn, requestsIn } from './taking';

/** Expanding a large collection is only to recognize it, not to see everything. */
const SHOWN_INSIDE = 60;

interface InsideProps {
  tree: TreeView;
  chosen: string[];
  onToggle: (id: string, on: boolean) => void;
}

/** What can be taken from another workspace. */
export function Inside({ tree, chosen, onToggle }: InsideProps) {
  if (tree.collections.length + tree.environments.length === 0) {
    return (
      <EmptyState icon={Folders} title={t('This workspace is empty')}>
        {t('No collections or environments to take.')}
      </EmptyState>
    );
  }
  const groups = [
    { title: t('Collections'), ids: tree.collections },
    { title: t('Environments'), ids: tree.environments },
  ];
  return groups
    .filter(({ ids }) => ids.length > 0)
    .map(({ title, ids }) => (
      <section key={title}>
        <h3 className={styles.heading}>{title}</h3>
        <ul className={styles.list} aria-label={title}>
          {nodesIn(tree, ids).map((node) => (
            <Row
              key={node.id}
              tree={tree}
              node={node}
              chosen={chosen.includes(node.id)}
              onToggle={(on) => onToggle(node.id, on)}
            />
          ))}
        </ul>
      </section>
    ));
}

interface RowProps {
  tree: TreeView;
  node: TreeNode;
  chosen: boolean;
  onToggle: (on: boolean) => void;
}

function Row({ tree, node, chosen, onToggle }: RowProps) {
  const [open, setOpen] = useState(false);
  const { name, problem } = node;
  const base = node.kind === 'environment' ? null : requestsIn(tree, node.id);
  return (
    <li>
      <div className={styles.row}>
        <button
          type="button"
          aria-expanded={open}
          aria-label={t('Show what is in {name}', { name })}
          className={styles.expand}
          disabled={!node.children.length}
          onClick={() => setOpen(!open)}
        >
          {node.children.length > 0 && <ChevronRight size={14} aria-hidden />}
        </button>
        <Checkbox label={name} checked={chosen} disabled={problem !== null} onChange={onToggle} />
        {problem ? (
          <span className={styles.broken}>
            <TriangleAlert size={13} aria-hidden />{' '}
            {t("The file is broken, so it can't be taken yet")}
          </span>
        ) : (
          base !== null && (
            <span className={styles.count}>
              {t('{count} {count:request|requests}', { count: base })}
            </span>
          )
        )}
      </div>
      {open && <Contents tree={tree} id={node.id} />}
    </li>
  );
}

function Contents({ tree, id }: { tree: TreeView; id: string }) {
  const lines = linesIn(tree, id, 0);
  return (
    <ul className={styles.contents}>
      {lines.slice(0, SHOWN_INSIDE).map(({ node, depth }) => (
        <li key={node.id} style={{ paddingLeft: depth * 16 }}>
          <ItemIcon node={node} />
          <span>
            <ItemName name={node.name} />
          </span>
        </li>
      ))}
      {lines.length > SHOWN_INSIDE && (
        <li>{t('and {count} more', { count: lines.length - SHOWN_INSIDE })}</li>
      )}
    </ul>
  );
}

function linesIn(tree: TreeView, id: string, depth: number): { node: TreeNode; depth: number }[] {
  return nodesIn(tree, tree.nodes[id]?.children ?? []).flatMap((node) => [
    { node, depth },
    ...linesIn(tree, node.id, depth + 1),
  ]);
}

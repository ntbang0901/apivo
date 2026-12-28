import { FolderInput, RotateCcw, Trash2 } from 'lucide-react';
import type { TrashItem, TreeNode } from '@/engine/api';
import { call } from '@/engine/client';
import { ContentPreview, type PreviewNode } from '@/features/parts/ContentPreview';
import { useLoaded } from '@/features/parts/useLoaded';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { ItemName } from '@/ui/ItemName';
import { Banner } from '@/ui/Notice';
import { purge, restore, restoreElsewhere } from './actions';
import { canGoTogether, TrashIcon } from './TrashList';
import styles from './TrashPreview.module.css';
import { formatMoment, kindName, oldPlace } from './when';

/** Nội dung của thứ đang chọn, và những việc làm được với nó. */
export function TrashPreview({ items }: { items: TrashItem[] }) {
  const [first] = items;
  if (!first) return null;
  const isOne = items.length === 1;
  return (
    <section aria-label={t('Preview')} className={styles.preview}>
      <header className={styles.head}>
        {isOne && <TrashIcon item={first} />}
        <h2>
          {isOne ? (
            <ItemName name={first.name} />
          ) : (
            t('{count} {count:item|items} selected', { count: items.length })
          )}
        </h2>
      </header>
      <div className={styles.actions}>
        <Button variant="primary" icon={RotateCcw} onClick={() => void restore(items)}>
          {t('Restore')}
        </Button>
        {canGoTogether(items) && (
          <Button icon={FolderInput} onClick={() => void restoreElsewhere(items)}>
            {t('Restore elsewhere…')}
          </Button>
        )}
        <Button icon={Trash2} onClick={() => void purge(items)}>
          {t('Delete forever…')}
        </Button>
      </div>
      {isOne && <Facts item={first} />}
      {isOne && <Content key={first.id} id={first.id} />}
    </section>
  );
}

function Facts({ item }: { item: TrashItem }) {
  const facts = [
    [t('Type'), kindName(item.kind)],
    [t('Old place'), oldPlace(item)],
    [t('Deleted'), formatMoment(item.removedAt)],
    [t('Deleted permanently'), item.expiresAt ? formatMoment(item.expiresAt) : t('Never')],
  ];
  return (
    <>
      <dl className={styles.facts}>
        {facts.map(([name, value]) => (
          <div key={name}>
            <dt>{name}</dt>
            <dd>{value}</dd>
          </div>
        ))}
      </dl>
      {!item.workspacePath && (
        <Banner kind="warn">
          {t("The old workspace folder can't be found, so pick another workspace to restore into.")}
        </Banner>
      )}
    </>
  );
}

function Content({ id }: { id: string }) {
  const { value, problem } = useLoaded(id, () => call('trash.peek', { id }));
  if (problem) return <Banner kind="error">{problem}</Banner>;
  if (!value) return null;
  return (
    <ContentPreview
      nodes={withDepth(value.root, value.nodes)}
      read={(item) => call('trash.read', { id, item })}
    />
  );
}

/** Các phần tử đã theo đúng thứ tự trong cây, chỉ còn thiếu độ sâu. */
function withDepth(root: string, nodes: TreeNode[]): PreviewNode[] {
  const depths = new Map([[root, 0]]);
  return nodes.map((node) => {
    const depth = depths.get(node.id) ?? 0;
    for (const child of node.children) depths.set(child, depth + 1);
    return { ...node, depth };
  });
}

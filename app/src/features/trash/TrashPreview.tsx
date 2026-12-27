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
    <section aria-label={t('Xem trước')} className={styles.preview}>
      <header className={styles.head}>
        {isOne && <TrashIcon item={first} />}
        <h2>
          {isOne ? (
            <ItemName name={first.name} />
          ) : (
            t('Đang chọn {count} mục', { count: items.length })
          )}
        </h2>
      </header>
      <div className={styles.actions}>
        <Button variant="primary" icon={RotateCcw} onClick={() => void restore(items)}>
          {t('Khôi phục')}
        </Button>
        {canGoTogether(items) && (
          <Button icon={FolderInput} onClick={() => void restoreElsewhere(items)}>
            {t('Khôi phục vào chỗ khác…')}
          </Button>
        )}
        <Button icon={Trash2} onClick={() => void purge(items)}>
          {t('Xóa hẳn…')}
        </Button>
      </div>
      {isOne && <Facts item={first} />}
      {isOne && <Content key={first.id} id={first.id} />}
    </section>
  );
}

function Facts({ item }: { item: TrashItem }) {
  const facts = [
    [t('Loại'), kindName(item.kind)],
    [t('Chỗ cũ'), oldPlace(item)],
    [t('Đã xóa'), formatMoment(item.removedAt)],
    [t('Tự xóa hẳn'), item.expiresAt ? formatMoment(item.expiresAt) : t('Không bao giờ')],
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
          {t('Không còn thấy thư mục của workspace cũ, nên phải chọn workspace khác để khôi phục.')}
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

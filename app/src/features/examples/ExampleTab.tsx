import { BookmarkX } from 'lucide-react';
import { useEffect, useRef } from 'react';
import { ItemContext, PlaceWithin } from '@/editor/place';
import { t } from '@/i18n';
import { OutsideNotice } from '@/shell/ItemTab';
import { useDocs } from '@/state/docs';
import { itemOf, openOwner, useExample } from '@/state/examples';
import { removeTab, type TabData } from '@/state/tabs';
import { useTree } from '@/state/tree';
import { Button } from '@/ui/Button';
import { StatusBadge } from '@/ui/Labels';
import { EmptyState } from '@/ui/Notice';
import { SplitPane, useAcross } from '../parts/SplitPane';
import { ExampleHead } from './ExampleHead';
import styles from './ExampleTab.module.css';
import { Address, RequestHalf } from './RequestHalf';
import { ResponseHalf } from './ResponseHalf';

/** Khung sửa một ví dụ. Chữ sửa ở đây là chữ chưa lưu của request chứa nó. */
export function ExampleTab({ tab }: { tab: TabData }) {
  const { id } = tab;
  const owned = useExample(id);
  const owner = useOwner(tab);
  const box = useRef<HTMLDivElement>(null);
  const across = useAcross(box);
  // Request theo bản gốc có thể vừa có ví dụ riêng, lúc đó nơi giữ ví dụ này là request khác.
  // biome-ignore lint/correctness/useExhaustiveDependencies: đọc lại khi request chứa nó đổi
  useEffect(() => void openOwner(id), [id, owner]);
  const problem = useDocs(({ problems }) => problems[owner ?? '']);
  if (!owned) return owner && !problem ? null : <Gone tab={tab} problem={problem} />;
  const { request, index } = owned;
  return (
    <ItemContext value={request}>
      <PlaceWithin at={`/examples/${index}`}>
        <div className={styles.tab}>
          <OutsideNotice id={request} />
          <ExampleHead owned={owned} />
          <Address owned={owned} />
          <div ref={box} className={styles.halves}>
            <SplitPane
              across={across}
              request={<RequestHalf owned={owned} />}
              response={<ResponseHalf owned={owned} />}
            />
          </div>
        </div>
      </PlaceWithin>
    </ItemContext>
  );
}

function useOwner(tab: TabData): string | null {
  const read = () => itemOf(tab);
  useTree(read);
  return useDocs(read);
}

function Gone({ tab, problem }: { tab: TabData; problem: string | undefined }) {
  return (
    <EmptyState
      icon={BookmarkX}
      title={
        problem
          ? t("Couldn't read the request that holds this example")
          : t('This example no longer exists')
      }
      actions={<Button onClick={() => removeTab(tab)}>{t('Close tab')}</Button>}
    >
      <span className="selectable">
        {problem ?? t('It may have been deleted along with its request.')}
      </span>
    </EmptyState>
  );
}

/** Tên trong cây dùng được ngay cả khi request chưa đọc xong. */
const nodeOfExample = (id: string) =>
  Object.values(useTree.getState().nodes)
    .flatMap(({ examples }) => examples)
    .find((one) => one.id === id);

export function ExampleLabel({ tab: { id } }: { tab: TabData }) {
  const open = useExample(id)?.example;
  const node = useTree(() => nodeOfExample(id));
  const status = open?.response.status ?? node?.status ?? 0;
  return (
    <>
      {status > 0 && <StatusBadge status={status} />}
      <span className={styles.label}>{open?.name ?? node?.name ?? t('Examples')}</span>
    </>
  );
}

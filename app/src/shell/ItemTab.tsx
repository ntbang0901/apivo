import { FileWarning } from 'lucide-react';
import { useEffect } from 'react';
import { ItemContext } from '@/editor/place';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { forgetDoc, openDoc, useDocs } from '@/state/docs';
import { shownName } from '@/state/drafts';
import { useSettings } from '@/state/settings';
import { removeTab, type TabData } from '@/state/tabs';
import { isItem, useTree } from '@/state/tree';
import { Button } from '@/ui/Button';
import { Banner, EmptyState } from '@/ui/Notice';
import { openConflict } from './conflict';
import { ItemIcon, iconNode } from './ItemIcon';
import styles from './ItemTab.module.css';
import { NodeName } from './NodeName';
import { contributions, editorFor, itemKindOf } from './registry';
import { Safe } from './Safe';
import { keepAsNew } from './saving';
import { useTwinPlace } from './tabNames';

/** Tab của một phần tử trong cây, hoặc của request chưa lưu. */
export function ItemTab({ tab: { id } }: { tab: TabData }) {
  const open = useDocs(({ docs }) => docs[id]);
  const problem = useDocs(({ problems }) => problems[id]);
  useEffect(() => void openDoc(id), [id]);
  if (problem) return <Broken id={id} problem={problem} />;
  // Đọc file chỉ mất vài mili giây, hiện vòng quay lúc này sẽ thành nháy màn hình.
  if (!open) return null;
  const Editor = editorFor(open.doc.kind);
  return (
    <div className={styles.item}>
      <OutsideNotice id={id} />
      {contributions('itemNotices').map(({ id: own, component: Notice }) => (
        <Safe key={own} place={`notice:${own}`} of={id}>
          <Notice id={id} />
        </Safe>
      ))}
      {Editor && (
        <ItemContext value={id}>
          <Editor id={id} />
        </ItemContext>
      )}
    </div>
  );
}

export function ItemLabel({ tab }: { tab: TabData }) {
  const { id } = tab;
  const node = useTree(({ nodes }) => nodes[id]);
  const open = useDocs(({ docs }) => docs[id]);
  const place = useTwinPlace(tab);
  const hasIcon = useSettings(({ tabIcons }) => tabIcons);
  const shown = open && isItem(open.doc.kind) ? iconNode(open) : node;
  const name = open ? shownName(open) : node?.name;
  const Mark = itemKindOf(shown?.kind)?.tabMark;
  return (
    <>
      {hasIcon && shown && <ItemIcon node={shown} />}
      {Mark && <Mark id={id} />}
      <span className={styles.name}>
        <NodeName id={id} name={name} />
      </span>
      {place && <span className={styles.place}>{place}</span>}
    </>
  );
}

/** File đã đổi hay mất ở ngoài app trong lúc còn chữ chưa lưu ở đây. */
export function OutsideNotice({ id }: { id: string }) {
  const outside = useDocs(({ docs }) => docs[id]?.outside);
  if (outside === 'changed') return <Changed id={id} />;
  return outside === 'removed' ? <Removed id={id} /> : null;
}

function Changed({ id }: { id: string }) {
  return (
    <Banner
      kind="warn"
      actions={
        <Button size="sm" onClick={() => openConflict(id)}>
          {t('Xem hai bản và chọn')}
        </Button>
      }
    >
      {t('File này vừa bị sửa ở ngoài app, đúng vào chỗ bạn đang sửa.')}
    </Banner>
  );
}

function Removed({ id }: { id: string }) {
  const kind = useDocs(({ docs }) => docs[id]?.doc.kind);
  const close = () => {
    forgetDoc(id);
    removeTab({ type: 'item', id });
  };
  return (
    <Banner
      kind="warn"
      actions={
        <>
          <Button size="sm" onClick={close}>
            {t('Bỏ đi')}
          </Button>
          {kind && isItem(kind) && (
            <Button size="sm" onClick={() => keepAsNew(id)}>
              {kind === 'request' ? t('Giữ thành request chưa lưu') : t('Giữ thành mục chưa lưu')}
            </Button>
          )}
        </>
      }
    >
      {t('File này không còn nữa, trong khi ở đây còn thay đổi chưa lưu.')}
    </Banner>
  );
}

function Broken({ id, problem }: { id: string; problem: string }) {
  const known = useTree(({ nodes }) => nodes[id]?.problem);
  const retry = async () => {
    await call('workspace.reload');
    await openDoc(id);
  };
  return (
    <EmptyState
      icon={FileWarning}
      title={t('Không đọc được file này')}
      actions={
        <>
          {known && (
            <Button onClick={() => void platform.reveal(known.path)}>{t('Hiện file')}</Button>
          )}
          <Button variant="primary" onClick={() => void retry()}>
            {t('Đọc lại')}
          </Button>
        </>
      }
    >
      <span className="selectable">{known?.message ?? problem}</span>
      {known?.line && (
        <span className="mono selectable">
          {known.path}:{known.line}
        </span>
      )}
    </EmptyState>
  );
}

import { FileWarning } from 'lucide-react';
import { useEffect } from 'react';
import { ItemContext } from '@/editor/place';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { forgetDoc, openDoc, revertDoc, saveDoc, useDocs } from '@/state/docs';
import { removeTab, type TabData } from '@/state/tabs';
import { nameOf, useTree } from '@/state/tree';
import { Button } from '@/ui/Button';
import { MethodLabel } from '@/ui/Labels';
import { Banner, EmptyState } from '@/ui/Notice';
import { ItemIcon } from './ItemIcon';
import styles from './ItemTab.module.css';
import { editorFor } from './registry';
import { keepAsNew, shownName } from './saving';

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
      {open.outside === 'changed' && <Changed id={id} />}
      {open.outside === 'removed' && <Removed id={id} />}
      {Editor && (
        <ItemContext value={id}>
          <Editor id={id} />
        </ItemContext>
      )}
    </div>
  );
}

export function ItemLabel({ tab: { id } }: { tab: TabData }) {
  const node = useTree(({ nodes }) => nodes[id]);
  const open = useDocs(({ docs }) => docs[id]);
  const request = open?.doc.kind === 'request' ? open.doc : null;
  const name = nameOf({ id, name: open ? shownName(open) : (node?.name ?? '') });
  return (
    <>
      {request ? <MethodLabel method={request.method} short /> : node && <ItemIcon node={node} />}
      <span className={styles.name} title={name}>
        {name}
      </span>
    </>
  );
}

function Changed({ id }: { id: string }) {
  return (
    <Banner
      kind="warn"
      actions={
        <>
          <Button size="sm" onClick={() => void revertDoc(id)}>
            {t('Lấy bản trong file')}
          </Button>
          <Button size="sm" onClick={() => void saveDoc(id, true)}>
            {t('Ghi đè bằng bản của tôi')}
          </Button>
        </>
      }
    >
      {t('File này vừa bị sửa ở ngoài app, trong khi ở đây còn thay đổi chưa lưu.')}
    </Banner>
  );
}

function Removed({ id }: { id: string }) {
  const request = useDocs(({ docs }) => docs[id]?.doc.kind === 'request');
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
          {request && (
            <Button size="sm" onClick={() => keepAsNew(id)}>
              {t('Giữ thành request chưa lưu')}
            </Button>
          )}
        </>
      }
    >
      {t('File này đã bị xóa ở ngoài app, trong khi ở đây còn thay đổi chưa lưu.')}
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

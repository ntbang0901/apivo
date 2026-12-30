import clsx from 'clsx';
import { FileWarning } from 'lucide-react';
import { useEffect, useRef } from 'react';
import { ItemContext } from '@/editor/place';
import { call } from '@/engine/client';
import { sentence, t } from '@/i18n';
import { platform } from '@/platform';
import { isUnnamed } from '@/state/blank';
import { forgetDoc, openDoc, useDocs } from '@/state/docs';
import { shownName, tailName } from '@/state/drafts';
import { useSettings } from '@/state/settings';
import { removeTab, type TabData } from '@/state/tabs';
import { isItem, useTree } from '@/state/tree';
import { Button } from '@/ui/Button';
import { Banner, EmptyState } from '@/ui/Notice';
import { toast } from '@/ui/toast';
import { openConflict } from './conflict';
import { takeOver } from './handover';
import { ItemIcon, iconNode } from './ItemIcon';
import styles from './ItemTab.module.css';
import { NodeName } from './NodeName';
import { Parts } from './Parts';
import { PathText } from './PathText';
import { editorFor, itemKindOf } from './registry';
import { keepAsNew } from './saving';
import { TailName } from './TailName';
import { useTwinPlace } from './tabNames';

/** The tab of an item in the tree, or of an unsaved request. */
export function ItemTab({ tab: { id } }: { tab: TabData }) {
  const open = useDocs(({ docs }) => docs[id]);
  const problem = useDocs(({ problems }) => problems[id]);
  useEffect(() => void openDoc(id), [id]);
  const box = useRef<HTMLDivElement>(null);
  const wasBroken = useRef(false);
  // The button that read the file again leaves with the message, so the item takes the keyboard. Its
  // first button does, as a focusable frame would swallow the focus of every click inside it.
  useEffect(() => {
    if (wasBroken.current && open && document.activeElement === document.body) {
      box.current?.querySelector<HTMLElement>('button:enabled, input:enabled')?.focus();
    }
    wasBroken.current = problem !== undefined;
  }, [problem, open]);
  const isOpen = open !== undefined;
  useEffect(() => {
    if (isOpen) takeOver(id, box.current);
  }, [id, isOpen]);
  if (problem) return <Broken id={id} problem={problem} />;
  // Reading a file takes only milliseconds; a spinner now would flash.
  if (!open) return null;
  const Editor = editorFor(open.doc.kind);
  return (
    <div ref={box} data-item={id} className={styles.item}>
      <OutsideNotice id={id} />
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
  // Unnamed, many tabs carry one name, so show the end of the address.
  const doc = open?.doc;
  const url = doc ? ('url' in doc ? doc.url : '') : (node?.url ?? '');
  const given = doc ? doc.name : (node?.name ?? '');
  const tail = isUnnamed(given) ? tailName(url) : '';
  return (
    <>
      {hasIcon && shown && <ItemIcon node={shown} />}
      {Mark && <Mark id={id} />}
      {tail ? (
        <TailName tail={tail} full={name ?? tail} />
      ) : (
        <span className={styles.name}>
          <NodeName id={id} name={name} />
        </span>
      )}
      {place && <span className={styles.place}>{place}</span>}
      <Parts of="itemMarks" id={id} />
    </>
  );
}

/** The file changed or vanished outside the app while there is unsaved text here. */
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
          {t('Compare and choose')}
        </Button>
      }
    >
      {t('This file was just changed outside the app, right where you are editing.')}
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
            {t('Discard')}
          </Button>
          {kind && isItem(kind) && (
            <Button size="sm" onClick={() => keepAsNew(id)}>
              {kind === 'request' ? t('Keep as an unsaved request') : t('Keep as an unsaved item')}
            </Button>
          )}
        </>
      }
    >
      {t('This file was deleted outside the app while you have unsaved changes here.')}
    </Banner>
  );
}

function Broken({ id, problem }: { id: string; problem: string }) {
  const known = useTree(({ nodes }) => nodes[id]?.problem);
  const hide = useRef(() => {});
  const retry = async () => {
    hide.current();
    await call('workspace.reload');
    await openDoc(id);
    // The same message stays on screen, which looks as if the button did nothing.
    if (useDocs.getState().problems[id]) {
      hide.current = toast(t("This file still can't be read"), { kind: 'warn' });
    }
  };
  return (
    <EmptyState
      icon={FileWarning}
      title={t("This file can't be read")}
      actions={
        <>
          {known && (
            <Button onClick={() => void platform.reveal(known.path)}>{t('Show file')}</Button>
          )}
          <Button variant="primary" onClick={() => void retry()}>
            {t('Reload')}
          </Button>
        </>
      }
    >
      <p className={clsx(styles.reason, 'selectable')}>{sentence(known?.message ?? problem)}</p>
      {known?.line && (
        <PathText path={`${known.path}:${known.line}`} className={clsx(styles.where, 'mono')} />
      )}
    </EmptyState>
  );
}

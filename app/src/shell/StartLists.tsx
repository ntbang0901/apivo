import { Star } from 'lucide-react';
import type { ReactNode } from 'react';
import type { TreeNode } from '@/engine/api';
import { t } from '@/i18n';
import { formatAgo } from '@/i18n/ago';
import { type OpenDoc, useDocs } from '@/state/docs';
import { isUnfinished, shownName } from '@/state/drafts';
import { useRecentItems } from '@/state/recent';
import { useSession } from '@/state/session';
import { openItem } from '@/state/tabs';
import { isItem, nameOf, pathTo, useTree } from '@/state/tree';
import { inUse, lastPart, useKnown } from '@/state/workspaces';
import { Button } from '@/ui/Button';
import { ContextMenu } from '@/ui/Menu';
import { ItemIcon, iconNode } from './ItemIcon';
import { NodeName } from './NodeName';
import { runCommand } from './registry';
import styles from './StartPage.module.css';
import { WorkspaceMark } from './WorkspaceMark';
import { troubleOf, visit, workspaceMenu } from './workspaceActions';

const RECENT = 10;
const OTHERS = 5;

interface RowProps {
  picture: ReactNode;
  name: ReactNode;
  detail: string;
  when?: string;
  onOpen: () => void;
}

function Row({ picture, name, detail, when, onOpen }: RowProps) {
  return (
    <li>
      <button type="button" className={styles.row} onClick={onOpen}>
        <span className={styles.picture}>{picture}</span>
        <span className={styles.name}>{name}</span>
        <span className={styles.detail}>{detail}</span>
        {when && <span className={styles.when}>{when}</span>}
      </button>
    </li>
  );
}

/** Những gì đang làm dở, để quay lại chỉ bằng một lần bấm. */
export function Continue() {
  const docs = useDocs((state) => state.docs);
  const nodes = useTree((state) => state.nodes);
  const items = useRecentItems();
  const drafts = Object.values(docs).filter(isUnfinished);
  const recent = items
    .filter(({ id }) => nodes[id] && !drafts.some((draft) => draft.id === id))
    .slice(0, RECENT);
  const where = (id: string | null) => (id ? pathTo(id, nodes).map(nameOf).join(' › ') : '');
  return (
    <div className={styles.main}>
      {drafts.length > 0 && (
        <section>
          <h2 className={styles.heading}>{t('Unsaved')}</h2>
          <ul className={styles.list} aria-label={t('Unsaved')}>
            {drafts.map((open) => (
              <Row
                key={open.id}
                picture={<DraftIcon open={open} node={nodes[open.id]} />}
                name={<NodeName id={open.id} name={shownName(open)} />}
                detail={where(nodes[open.id]?.parent ?? open.parent)}
                onOpen={() => openItem(open.id)}
              />
            ))}
          </ul>
        </section>
      )}
      <section>
        <h2 className={styles.heading}>{t('Pick up where you left off')}</h2>
        {recent.length > 0 ? (
          <ul className={styles.list} aria-label={t('Pick up where you left off')}>
            {recent.map(({ id, at }) => {
              const node = nodes[id] as TreeNode;
              return (
                <Row
                  key={id}
                  picture={<ItemIcon node={node} column />}
                  name={<NodeName id={id} name={node.name} />}
                  detail={where(node.parent)}
                  when={formatAgo(at)}
                  onOpen={() => openItem(id)}
                />
              );
            })}
          </ul>
        ) : (
          <p className={styles.none}>
            {t(
              'Requests, collections and environments you open show up here so you can get back to them.',
            )}
          </p>
        )}
      </section>
    </div>
  );
}

function DraftIcon({ open, node }: { open: OpenDoc; node: TreeNode | undefined }) {
  const shown = isItem(open.doc.kind) ? iconNode(open) : node;
  return shown && <ItemIcon node={shown} column />;
}

export function OtherWorkspaces() {
  const current = useSession((state) => state.workspace?.id);
  const others = inUse(useKnown((state) => state.list)).filter(({ id }) => id !== current);
  return (
    <section>
      <h2 className={styles.heading}>{t('Other workspaces')}</h2>
      {others.length > 0 && (
        <ul className={styles.list} aria-label={t('Other workspaces')}>
          {others.slice(0, OTHERS).map((known) => (
            <li key={known.id}>
              <ContextMenu items={() => workspaceMenu(known)}>
                <button
                  type="button"
                  className={styles.row}
                  title={known.path}
                  onClick={() => void visit(known)}
                >
                  <WorkspaceMark name={known.name} look={known.look} />
                  <span className={styles.name}>{known.name}</span>
                  {known.starred && (
                    <Star size={12} aria-label={t('Starred')} className={styles.star} />
                  )}
                  <span className={styles.detail}>{troubleOf(known) ?? lastPart(known.path)}</span>
                </button>
              </ContextMenu>
            </li>
          ))}
        </ul>
      )}
      <div className={styles.more}>
        {others.length > 0 && (
          <Button size="sm" variant="ghost" onClick={() => runCommand('workspace.manage')}>
            {t('All workspaces')}
          </Button>
        )}
        <Button size="sm" variant="ghost" onClick={() => runCommand('workspace.create')}>
          {t('Create workspace…')}
        </Button>
        <Button size="sm" variant="ghost" onClick={() => runCommand('workspace.open')}>
          {t('Open folder…')}
        </Button>
      </div>
    </section>
  );
}

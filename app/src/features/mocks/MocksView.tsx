import clsx from 'clsx';
import { Play, Plus, Server, Square, TriangleAlert } from 'lucide-react';
import { useEffect } from 'react';
import type { TreeNode } from '@/engine/api';
import { rename } from '@/features/parts/items';
import { t } from '@/i18n';
import { score } from '@/search/match';
import { SidebarFrame } from '@/shell/SidebarFrame';
import { useSettings } from '@/state/settings';
import { useSidebarQuery } from '@/state/sidebarQuery';
import { openItem, useTabs } from '@/state/tabs';
import { nameOf, useTree } from '@/state/tree';
import { Button, IconButton } from '@/ui/Button';
import { ContextMenu } from '@/ui/Menu';
import { EmptyState } from '@/ui/Notice';
import { RenameInput } from '@/ui/RenameInput';
import styles from './MocksView.module.css';
import { menuFor } from './menu';
import { newMock } from './NewMock';
import { refresh, startMock, stopMock, useMocks, useRunningMock } from './state';

const open = (id: string, preview = false) =>
  openItem(id, { preview: preview && useSettings.getState().previewTabs });

export const useMockMatches = (query: string): number =>
  useTree(
    ({ mocks, nodes }) => mocks.filter((id) => score(query, nodes[id]?.name ?? '') > 0).length,
  );

/** A collapsed section heading still shows which mock is running. */
export function RunningNote() {
  const count = useMocks((state) => state.running.length);
  if (!count) return null;
  return (
    <>
      <span className={styles.live} aria-hidden />
      {t('{count} running', { count })}
    </>
  );
}

export function MocksView() {
  const { collections, mocks, nodes } = useTree();
  const query = useSidebarQuery((state) => state.query);
  // Running a mock from the in-app terminal never blurs and refocuses the window.
  useEffect(() => void refresh(), []);
  const shown = mocks
    .map((id) => nodes[id])
    .filter((node) => node !== undefined)
    .filter((node) => !query || score(query, node.name) > 0);
  return (
    <SidebarFrame
      title={t('Mocks')}
      actions={
        <IconButton label={t('New mock')} icon={Plus} size="sm" onClick={() => void newMock()} />
      }
    >
      <ContextMenu
        items={(target) => {
          const id = target.closest<HTMLElement>('[data-id]')?.dataset.id;
          return id ? menuFor(id) : [];
        }}
      >
        <div className={styles.content}>
          <ul className={styles.list} aria-label={t('Mocks')} onKeyDown={moveInList}>
            {shown.map((node) => (
              <Row key={node.id} node={node} />
            ))}
          </ul>
          {mocks.length === 0 && (
            <EmptyState
              icon={Server}
              title={t('No mocks yet')}
              actions={
                <>
                  {collections.length > 0 && (
                    <Button icon={Server} onClick={() => void newMock('collection')}>
                      {t('Build from a collection…')}
                    </Button>
                  )}
                  <Button icon={Plus} onClick={() => void newMock()}>
                    {t('New mock…')}
                  </Button>
                </>
              }
            >
              {t(
                'A mock is a fake server on this machine that answers with saved examples. Use it when the real API does not exist yet, or to try a slow or failing server.',
              )}
            </EmptyState>
          )}
        </div>
      </ContextMenu>
    </SidebarFrame>
  );
}

/** Arrows move between rows, Enter opens. */
function moveInList(event: React.KeyboardEvent<HTMLUListElement>) {
  if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return;
  const rows = [...event.currentTarget.querySelectorAll<HTMLElement>('[data-row]')];
  const at = rows.indexOf(document.activeElement as HTMLElement);
  if (at < 0) return;
  event.preventDefault();
  rows[at + (event.key === 'ArrowDown' ? 1 : -1)]?.focus();
}

function Row({ node }: { node: TreeNode }) {
  const { id } = node;
  const running = useRunningMock(id);
  const isRenaming = useMocks((state) => state.renaming === id);
  const isOpen = useTabs(({ active }) => active?.type === 'item' && active.id === id);
  const name = nameOf(node);
  const port = running?.port ?? node.mock?.port;
  const state = running
    ? t('running on port {port}', { port: String(port) })
    : t('stopped, port {port}', { port: String(port) });
  return (
    <li data-id={id} className={clsx(styles.row, isOpen && styles.current)}>
      {isRenaming ? (
        <RenameInput
          name={node.name}
          onDone={(next) => {
            useMocks.setState({ renaming: null });
            if (next) void rename(id, next);
          }}
        />
      ) : (
        <>
          <button
            type="button"
            data-row
            className={styles.open}
            aria-current={isOpen || undefined}
            aria-label={`${name}, ${state}`}
            onClick={() => open(id, true)}
            onDoubleClick={() => open(id)}
            onKeyDown={(event) => event.key === 'Enter' && open(id)}
          >
            {node.problem ? (
              <TriangleAlert size={13} aria-label={t('Broken file')} className={styles.broken} />
            ) : (
              <span className={clsx(styles.dot, running && styles.on)} aria-hidden />
            )}
            <span className={styles.name}>{name}</span>
            <span className={styles.port}>{running ? `:${port}` : t('stopped')}</span>
          </button>
          <IconButton
            label={running ? t('Stop {name}', { name }) : t('Run {name}', { name })}
            icon={running ? Square : Play}
            size="sm"
            onClick={() => void (running ? stopMock(id) : startMock(id))}
          />
        </>
      )}
    </li>
  );
}

import { ArrowDown, ArrowUp, MoreHorizontal, Star } from 'lucide-react';
import type { KnownWorkspace } from '@/engine/api';
import { formatNumber, sentence, t } from '@/i18n';
import { formatAgo } from '@/i18n/ago';
import { formatBytes } from '@/i18n/units';
import { PathText } from '@/shell/PathText';
import { WorkspaceMark } from '@/shell/WorkspaceMark';
import { locate, setStar, troubleOf, visit, workspaceMenu } from '@/shell/workspaceActions';
import { useSession } from '@/state/session';
import { useDetails } from '@/state/workspaces';
import { Button, IconButton } from '@/ui/Button';
import { ContextMenu, Menu } from '@/ui/Menu';
import type { Column, TableView } from './table';
import styles from './WorkspacesPage.module.css';

const COLUMNS: { id: Column; title: () => string }[] = [
  { id: 'name', title: () => t('Name') },
  { id: 'path', title: () => t('Folder') },
  { id: 'branch', title: () => 'Git' },
  { id: 'openedAt', title: () => t('Last used') },
  { id: 'size', title: () => t('Size') },
];

interface TableProps {
  rows: KnownWorkspace[];
  view: TableView;
  onSort: (next: Pick<TableView, 'by' | 'down'>) => void;
}

export function WorkspacesTable({ rows, view: { by, down }, onSort }: TableProps) {
  const Arrow = down ? ArrowDown : ArrowUp;
  return (
    <div className={styles.scroll}>
      <table className={styles.table} aria-label={t('Workspaces')}>
        <thead>
          <tr>
            {COLUMNS.map(({ id, title }) => {
              const sorted = id === by;
              const next = sorted ? !down : id === 'openedAt' || id === 'size';
              return (
                <th
                  key={id}
                  className={styles[id]}
                  aria-sort={sorted ? (down ? 'descending' : 'ascending') : undefined}
                >
                  <button type="button" onClick={() => onSort({ by: id, down: next })}>
                    {title()}
                    {sorted && <Arrow size={12} aria-hidden />}
                  </button>
                </th>
              );
            })}
            <th className={styles.more}>
              <span className="sr-only">{t('More actions')}</span>
            </th>
          </tr>
        </thead>
        <tbody>
          {rows.map((known) => (
            <Row key={known.id} known={known} />
          ))}
        </tbody>
      </table>
    </div>
  );
}

function Row({ known }: { known: KnownWorkspace }) {
  const { id, name, path, look, starred, presence, openedAt } = known;
  const isCurrent = useSession((state) => state.workspace?.id === id);
  const isMissing = presence === 'missing';
  return (
    <ContextMenu items={() => workspaceMenu(known)}>
      <tr className={styles.row}>
        <td className={styles.name}>
          <div className={styles.who}>
            <IconButton
              label={starred ? t('Unstar {name}', { name }) : t('Star {name}', { name })}
              icon={Star}
              size="sm"
              className={starred ? styles.starred : styles.unstarred}
              onClick={() => void setStar(known, !starred)}
            />
            <WorkspaceMark name={name} look={look} />
            {isCurrent || isMissing ? (
              <span className={styles.words} title={name}>
                {name}
              </span>
            ) : (
              <button
                type="button"
                className={styles.words}
                title={t('Open {name}', { name })}
                onClick={() => void visit(known)}
              >
                {name}
              </button>
            )}
            {isCurrent && <span className={styles.now}>{t('open')}</span>}
          </div>
          <PathText path={path} className={styles.under} />
        </td>
        <td className={styles.path}>
          <PathText path={path} className="selectable" />
        </td>
        <td className={styles.branch}>
          {isMissing ? (
            <span className={styles.missing}>
              {t('Folder is missing')}
              <Button size="sm" onClick={() => void locate(known)}>
                {t('Locate…')}
              </Button>
            </span>
          ) : (
            <Git known={known} />
          )}
        </td>
        <td className={styles.openedAt}>{formatAgo(openedAt)}</td>
        <td className={styles.size}>
          <Size known={known} />
        </td>
        <td className={styles.more}>
          <Menu align="end" items={() => workspaceMenu(known)}>
            <IconButton
              label={t('More actions for {name}', { name })}
              icon={MoreHorizontal}
              size="sm"
            />
          </Menu>
        </td>
      </tr>
    </ContextMenu>
  );
}

function Git({ known }: { known: KnownWorkspace }) {
  const { id, branch, presence, problem } = known;
  const changes = useDetails((state) => state[id]?.changes);
  if (problem) {
    return (
      <span className={styles.missing} title={sentence(problem)}>
        {troubleOf(known)}
      </span>
    );
  }
  if (presence === 'slow') return t('The disk is not responding');
  if (!branch) return '—';
  return (
    <>
      <div className={styles.line} title={branch}>
        {branch}
      </div>
      {changes !== null && changes !== undefined && (
        <div className={styles.changes} data-some={changes > 0 || undefined}>
          {changes > 0
            ? t('Uncommitted files: {count}', { count: formatNumber(changes) })
            : t('Everything committed')}
        </div>
      )}
    </>
  );
}

function Size({ known: { id, presence } }: { known: KnownWorkspace }) {
  const details = useDetails((state) => state[id]);
  if (details) return formatBytes(details.size);
  return details === null || presence !== 'ready' ? '—' : '…';
}

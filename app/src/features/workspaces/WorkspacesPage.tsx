import { Archive, FolderGit2, FolderOpen, Folders, Plus, SearchX } from 'lucide-react';
import { useEffect, useState } from 'react';
import type { KnownWorkspace } from '@/engine/api';
import { t } from '@/i18n';
import { pickAndOpen, startCreating } from '@/shell/workspaces';
import { useMemory } from '@/state/memory';
import { useTabs } from '@/state/tabs';
import { loadDetails, loadKnown, useDetails, useKnown } from '@/state/workspaces';
import { Button } from '@/ui/Button';
import { EmptyState } from '@/ui/Notice';
import { SectionTabs } from '@/ui/SectionTabs';
import { SearchField } from '@/ui/TextField';
import { arrange, pick, type Shown, type TableView } from './table';
import styles from './WorkspacesPage.module.css';
import { WorkspacesTable } from './WorkspacesTable';

const INITIAL: TableView = { shown: 'all', by: 'openedAt', down: true };
const NO_DETAILS = {};
/** Each workspace means reading a whole folder and asking Git, so not all at once. */
const AT_ONCE = 3;

export function WorkspacesPage() {
  const list = useKnown((state) => state.list);
  const [view, setView] = useMemory('workspaces table', INITIAL, 'app');
  // Each row listens for its own figures; the page only needs to listen when sorting by size.
  const details = useDetails((all) => (view.by === 'size' ? all : NO_DETAILS));
  const [query, setQuery] = useState('');
  useFreshNumbers(list);
  const rows = arrange(list, view, query, details);
  const count = (shown: Shown) => pick(list, shown).length;
  return (
    <div className={styles.page}>
      <header className={styles.header}>
        <h2 className={styles.title}>{t('Workspaces')}</h2>
        <SearchField
          label={t('Search by name or folder')}
          value={query}
          onChange={setQuery}
          className={styles.search}
        />
        <Button icon={FolderOpen} onClick={() => void pickAndOpen()}>
          {t('Open folder')}
        </Button>
        <Button icon={Plus} variant="primary" onClick={() => void startCreating()}>
          {t('Create workspace')}
        </Button>
      </header>
      <SectionTabs
        label={t('Kind of workspace')}
        value={view.shown}
        sections={[
          { id: 'all', label: t('All'), count: count('all') },
          { id: 'git', label: t('In Git'), count: count('git') },
          { id: 'archived', label: t('Archived'), count: count('archived') },
        ]}
        onChange={(shown) => setView((old) => ({ ...old, shown: shown as Shown }))}
      />
      {rows.length > 0 ? (
        <WorkspacesTable
          rows={rows}
          view={view}
          onSort={(next) => setView((old) => ({ ...old, ...next }))}
        />
      ) : (
        <Nothing shown={view.shown} query={query} onClear={() => setQuery('')} />
      )}
    </div>
  );
}

/** The user may have committed or edited elsewhere, so returning to this page asks again. */
function useFreshNumbers(list: KnownWorkspace[]): void {
  const isShown = useTabs(({ active }) => active?.type === 'workspaces');
  const [visit, setVisit] = useState(0);
  useEffect(() => {
    if (!isShown) return;
    const refresh = () => {
      void loadKnown().catch(() => {});
      setVisit((times) => times + 1);
    };
    refresh();
    window.addEventListener('focus', refresh);
    return () => window.removeEventListener('focus', refresh);
  }, [isShown]);
  const ready = list
    .filter(({ presence }) => presence === 'ready')
    .map(({ id }) => id)
    .toSorted()
    .join(' ');
  useEffect(() => {
    let stale = false;
    const waiting = visit > 0 ? ready.split(' ') : [];
    const work = async () => {
      for (let id = waiting.shift(); id && !stale; id = waiting.shift()) await loadDetails(id);
    };
    for (let worker = 0; worker < AT_ONCE; worker++) void work();
    return () => {
      stale = true;
    };
  }, [ready, visit]);
}

interface NothingProps {
  shown: Shown;
  query: string;
  onClear: () => void;
}

function Nothing({ shown, query, onClear }: NothingProps) {
  if (query) {
    return (
      <EmptyState
        icon={SearchX}
        title={t('No matching workspace')}
        actions={<Button onClick={onClear}>{t('Clear search')}</Button>}
      />
    );
  }
  if (shown === 'archived') {
    return (
      <EmptyState icon={Archive} title={t('Nothing archived yet')}>
        {t('Archive workspaces you no longer use to keep the lists short. Files are not touched.')}
      </EmptyState>
    );
  }
  if (shown === 'git') {
    return (
      <EmptyState
        icon={FolderGit2}
        title={t('No workspace is in Git yet')}
        actions={
          <Button icon={FolderGit2} onClick={() => void startCreating('git')}>
            {t('Clone from Git…')}
          </Button>
        }
      >
        {t(
          'A workspace is a folder, so keeping it in a code repository shares it with the whole team.',
        )}
      </EmptyState>
    );
  }
  return (
    <EmptyState icon={Folders} title={t('Every workspace is archived')}>
      {t('Create a new workspace, or bring one back from Archived.')}
    </EmptyState>
  );
}

export function WorkspacesLabel() {
  return (
    <>
      <Folders size={14} aria-hidden />
      <span>{t('Workspaces')}</span>
    </>
  );
}

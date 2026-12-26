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
/** Mỗi workspace phải đọc cả thư mục và hỏi Git, nên không đọc tất cả cùng lúc. */
const AT_ONCE = 3;

export function WorkspacesPage() {
  const list = useKnown((state) => state.list);
  const [view, setView] = useMemory('workspaces table', INITIAL, 'app');
  // Từng dòng tự nghe số liệu của nó; cả trang chỉ cần nghe khi xếp theo dung lượng.
  const details = useDetails((all) => (view.by === 'size' ? all : NO_DETAILS));
  const [query, setQuery] = useState('');
  useFreshNumbers(list);
  const rows = arrange(list, view, query, details);
  const count = (shown: Shown) => pick(list, shown).length;
  return (
    <div className={styles.page}>
      <header className={styles.header}>
        <h2 className={styles.title}>{t('Workspace§nhiều cái')}</h2>
        <SearchField
          label={t('Tìm theo tên hoặc thư mục')}
          value={query}
          onChange={setQuery}
          className={styles.search}
        />
        <Button icon={FolderOpen} onClick={() => void pickAndOpen()}>
          {t('Mở thư mục')}
        </Button>
        <Button icon={Plus} variant="primary" onClick={() => void startCreating()}>
          {t('Tạo workspace')}
        </Button>
      </header>
      <SectionTabs
        label={t('Loại workspace')}
        value={view.shown}
        sections={[
          { id: 'all', label: t('Tất cả'), count: count('all') },
          { id: 'git', label: t('Có Git'), count: count('git') },
          { id: 'archived', label: t('Đã lưu trữ'), count: count('archived') },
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

/** Người dùng có thể vừa commit hay sửa file ở nơi khác, nên quay lại trang này là hỏi lại. */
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
        title={t('Không có workspace nào khớp')}
        actions={<Button onClick={onClear}>{t('Xóa ô tìm')}</Button>}
      />
    );
  }
  if (shown === 'archived') {
    return (
      <EmptyState icon={Archive} title={t('Chưa lưu trữ workspace nào')}>
        {t(
          'Lưu trữ những workspace không còn dùng để các danh sách gọn lại. File không bị đụng tới.',
        )}
      </EmptyState>
    );
  }
  if (shown === 'git') {
    return (
      <EmptyState
        icon={FolderGit2}
        title={t('Chưa có workspace nào nằm trong Git')}
        actions={
          <Button icon={FolderGit2} onClick={() => void startCreating('git')}>
            {t('Lấy từ Git…')}
          </Button>
        }
      >
        {t('Workspace là một thư mục, nên để trong repo code là cả nhóm dùng chung được.')}
      </EmptyState>
    );
  }
  return (
    <EmptyState icon={Folders} title={t('Mọi workspace đều đã được lưu trữ')}>
      {t('Tạo workspace mới, hoặc mở lại một cái trong mục Đã lưu trữ.')}
    </EmptyState>
  );
}

export function WorkspacesLabel() {
  return (
    <>
      <Folders size={14} aria-hidden />
      <span>{t('Workspace§nhiều cái')}</span>
    </>
  );
}

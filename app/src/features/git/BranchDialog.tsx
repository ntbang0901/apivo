import { Check, GitBranch, Plus, Trash2 } from 'lucide-react';
import { type KeyboardEvent, useState } from 'react';
import { call } from '@/engine/client';
import { useLoaded } from '@/features/parts/useLoaded';
import { t } from '@/i18n';
import { score } from '@/search/match';
import { Button, IconButton } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { SearchField } from '@/ui/TextField';
import { toast } from '@/ui/toast';
import { during } from './actions';
import { deleteBranch } from './deleteBranch';
import styles from './git.module.css';
import { useGit } from './state';

export function chooseBranch(): void {
  void openDialog((close) => <BranchDialog close={() => close()} />);
}

async function switchTo(name: string, create: boolean): Promise<boolean> {
  const done = await during('switch', t('Chưa chuyển được nhánh'), () =>
    call('git.switch', { name, create }),
  );
  if (done) {
    toast(create ? t('Đã tạo nhánh {name}', { name }) : t('Đã sang nhánh {name}', { name }), {
      kind: 'ok',
    });
  }
  return done !== null;
}

function BranchDialog({ close }: { close: () => void }) {
  const [query, setQuery] = useState('');
  const [at, setAt] = useState(0);
  const busy = useGit((state) => state.busy !== null);
  const problem = useGit(({ problem }) =>
    problem?.step === 'switch' || problem?.step === 'branch' ? problem : null,
  );
  const [read, setRead] = useState(0);
  const branches = useLoaded(`branches ${read}`, () => call('git.branches'));
  const all = branches.value ?? [];
  const name = query.trim();
  // Gõ "main" rồi Enter phải vào đúng "main", dù "domain" đứng trước trong danh sách.
  const shown = name
    ? all
        .map((branch) => ({ branch, points: score(name, branch.name) }))
        .filter(({ points }) => points > 0)
        .toSorted((a, b) => b.points - a.points)
        .map(({ branch }) => branch)
    : all;
  const canCreate = name !== '' && !all.some((branch) => branch.name === name);
  const count = shown.length + (canCreate ? 1 : 0);
  const cursor = Math.min(at, Math.max(0, count - 1));

  const pick = async (index: number) => {
    const branch = shown[index];
    if (branch?.current) return close();
    const done = branch
      ? await switchTo(branch.name, false)
      : canCreate && (await switchTo(name, true));
    if (done) close();
  };
  const key = (event: KeyboardEvent) => {
    if (event.nativeEvent.isComposing) return;
    const by = event.key === 'ArrowDown' ? 1 : event.key === 'ArrowUp' ? -1 : 0;
    if (by) {
      event.preventDefault();
      setAt((cursor + by + count) % Math.max(1, count));
    } else if (event.key === 'Enter') {
      event.preventDefault();
      void pick(cursor);
    }
  };
  return (
    <Dialog title={t('Chuyển hoặc tạo nhánh')} onClose={close} size="md">
      <SearchField
        label={t('Tìm nhánh, hoặc gõ tên nhánh mới')}
        value={query}
        onChange={(next) => {
          setQuery(next);
          setAt(0);
        }}
        onKeyDown={key}
        autoFocus
      />
      {problem && <p className={styles.error}>{problem.message}</p>}
      {branches.problem && <p className={styles.error}>{branches.problem}</p>}
      <ul className={styles.branches}>
        {shown.map((branch, index) => (
          <li key={`${branch.remote} ${branch.name}`} className={styles.branch}>
            <Button
              variant="ghost"
              icon={branch.current ? Check : GitBranch}
              disabled={busy}
              data-cursor={index === cursor || undefined}
              onClick={() => void pick(index)}
            >
              <span className={styles.name}>{branch.name}</span>
              {branch.remote && <span className={styles.tag}>{t('chỉ có ở remote')}</span>}
              {branch.current && <span className={styles.tag}>{t('đang ở đây')}</span>}
            </Button>
            {!branch.current && !branch.remote && (
              <IconButton
                label={t('Xóa nhánh {name}', { name: branch.name })}
                icon={Trash2}
                size="sm"
                disabled={busy}
                onClick={async () => {
                  if (await deleteBranch(branch.name)) setRead((one) => one + 1);
                }}
              />
            )}
          </li>
        ))}
        {canCreate && (
          <li>
            <Button
              variant="ghost"
              icon={Plus}
              disabled={busy}
              data-cursor={cursor === shown.length || undefined}
              onClick={() => void pick(shown.length)}
            >
              <span className={styles.name}>{t('Tạo nhánh {name}', { name })}</span>
            </Button>
          </li>
        )}
      </ul>
    </Dialog>
  );
}

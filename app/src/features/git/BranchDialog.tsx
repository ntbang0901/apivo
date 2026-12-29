import { Check, GitBranch, Plus, Trash2 } from 'lucide-react';
import { type KeyboardEvent, useEffect, useRef, useState } from 'react';
import type { BranchView } from '@/engine/api';
import { call } from '@/engine/client';
import { useRefreshed } from '@/features/parts/useLoaded';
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
import { StepLine } from './StepLine';
import { useGit } from './state';

/** A slower answer than this is waited for inside the dialog. */
const PATIENCE = 200;

/** Opens with the list already there, or the dialog would jump to its full height right after. */
export async function chooseBranch(): Promise<void> {
  if (isOpening) return;
  isOpening = true;
  const first = call('git.branches');
  const known = await Promise.race([
    first.catch(() => null),
    new Promise<null>((done) => setTimeout(() => done(null), PATIENCE)),
  ]);
  isOpening = false;
  void openDialog((close) => <BranchDialog first={first} known={known} close={() => close()} />);
}

let isOpening = false;

async function switchTo(name: string, create: boolean): Promise<boolean> {
  const done = await during('switch', t('Could not switch branches'), () =>
    call('git.switch', { name, create }),
  );
  if (done) {
    toast(create ? t('Created branch {name}', { name }) : t('Switched to {name}', { name }), {
      kind: 'ok',
    });
  }
  return done !== null;
}

const NONE: BranchView[] = [];

/** The last failure was about another branch, or another try. */
function forget(): void {
  const step = useGit.getState().problem?.step;
  if (step === 'switch' || step === 'branch') useGit.setState({ problem: null });
}

/** Nothing the user chose holds the keyboard. */
const isAdrift = () => {
  const now = document.activeElement;
  return !now || now === document.body || now.matches('[data-dialog]');
};

interface Props {
  /** The first reading of the list, already on its way. */
  first: Promise<BranchView[]>;
  /** What it answered, unless it takes long. */
  known: BranchView[] | null;
  close: () => void;
}

function BranchDialog({ first, known, close }: Props) {
  const [query, setQuery] = useState('');
  const [at, setAt] = useState(0);
  const problem = useGit(({ problem }) =>
    problem?.step === 'switch' || problem?.step === 'branch' ? problem : null,
  );
  const [read, setRead] = useState(0);
  // Undo in the notice brings a branch back while this list is open.
  const reads = useGit((state) => state.reads);
  const opening = useRef(`${read} ${reads}`);
  const key = `${read} ${reads}`;
  const branches = useRefreshed(key, () =>
    key === opening.current ? first : call('git.branches'),
  );
  const list = useRef<HTMLUListElement>(null);
  const [leaving, setLeaving] = useState<{ name: string; index: number } | null>(null);
  const all = branches.value ?? known ?? NONE;
  const name = query.trim();
  // Typing "main" and Enter must go to exactly "main", even if "domain" is listed first.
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

  useEffect(() => {
    useGit.setState({ isTold: true });
    forget();
    return () => useGit.setState({ isTold: false });
  }, []);
  // The row that had the keyboard is gone, so the one that took its place gets it.
  useEffect(() => {
    if (!leaving || all.some((branch) => branch.name === leaving.name && !branch.remote)) return;
    setLeaving(null);
    if (!isAdrift()) return;
    const rows = list.current?.children ?? [];
    const row = rows[Math.min(leaving.index, rows.length - 1)];
    const buttons = row?.querySelectorAll('button');
    buttons?.[buttons.length - 1]?.focus();
  }, [leaving, all]);
  useEffect(() => {
    list.current?.children[cursor]?.scrollIntoView({ block: 'nearest' });
  }, [cursor]);

  const pick = async (index: number) => {
    const branch = shown[index];
    if (branch?.current) return close();
    const done = branch
      ? await switchTo(branch.name, false)
      : canCreate && (await switchTo(name, true));
    if (done) close();
  };
  const press = (event: KeyboardEvent) => {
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
    <Dialog title={t('Switch or create a branch')} onClose={close} size="md">
      <SearchField
        label={t('Search branches, or type a new name')}
        value={query}
        onChange={(next) => {
          forget();
          setQuery(next);
          setAt(0);
        }}
        onKeyDown={press}
        autoFocus
      />
      <ul ref={list} className={styles.branches}>
        {shown.map((branch, index) => (
          <li key={`${branch.remote} ${branch.name}`} className={styles.option}>
            <Button
              variant="ghost"
              icon={branch.current ? Check : GitBranch}
              data-cursor={index === cursor || undefined}
              onClick={() => void pick(index)}
            >
              <span className={styles.name}>{branch.name}</span>
              {branch.remote && <span className={styles.tag}>{t('remote only')}</span>}
              {branch.current && <span className={styles.tag}>{t('current')}</span>}
            </Button>
            {!branch.current && !branch.remote && (
              <IconButton
                label={t('Delete branch {name}', { name: branch.name })}
                icon={Trash2}
                size="sm"
                onClick={async () => {
                  if (!(await deleteBranch(branch.name))) return;
                  setLeaving({ name: branch.name, index });
                  setRead((one) => one + 1);
                }}
              />
            )}
          </li>
        ))}
        {canCreate && (
          <li className={styles.option}>
            <Button
              variant="ghost"
              icon={Plus}
              data-cursor={cursor === shown.length || undefined}
              onClick={() => void pick(shown.length)}
            >
              <span className={styles.name}>{t('Create branch {name}', { name })}</span>
            </Button>
          </li>
        )}
      </ul>
      <StepLine className={styles.told} />
      {problem && (
        <p role="alert" className={styles.error}>
          {problem.message}
        </p>
      )}
      {branches.problem && <p className={styles.error}>{branches.problem}</p>}
    </Dialog>
  );
}

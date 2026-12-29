import { GitBranch } from 'lucide-react';
import { type KeyboardEvent, useEffect, useRef, useState } from 'react';
import type { RepoAddress } from '@/engine/api';
import { call } from '@/engine/client';
import { useLoaded } from '@/features/parts/useLoaded';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { SearchSelect } from '@/ui/SearchSelect';
import { Field, TextField } from '@/ui/TextField';
import styles from './InputStep.module.css';
import { type RepoPick, readRepo, useImport } from './state';

interface Props {
  address: string;
  /** The branch and folder already written in the address. */
  found: RepoAddress;
}

const pick = (change: RepoPick) =>
  useImport.setState(({ picked }) => ({ picked: { ...picked, ...change } }));

const enter = ({ key, nativeEvent }: KeyboardEvent) => {
  // Enter while composing accents commits the composition.
  if (key === 'Enter' && !nativeEvent.isComposing) void readRepo();
};

/** Choose branch and folder before cloning the repository. */
export function RepoFields({ address, found }: Props) {
  const picked = useImport((state) => state.picked);
  const branch = picked.branch ?? found.branch;
  const folder = picked.folder ?? found.folder;
  return (
    <div className={styles.repo}>
      <p className={styles.repoNote}>
        {t(
          'This is a Git repository. The app copies it with git and the sign-in keys already on this machine.',
        )}
      </p>
      <Branch address={address} value={branch} />
      <TextField
        label={t('Folder in the repository')}
        value={folder}
        placeholder={t('the whole repository')}
        onChange={(next) => pick({ folder: next })}
        onKeyDown={enter}
      />
      <Button variant="primary" onClick={() => void readRepo()}>
        {t('Download')}
      </Button>
    </div>
  );
}

/** Type a branch name, or ask the remote and pick from the list. */
function Branch({ address, value }: { address: string; value: string }) {
  // Counted, so asking again after a failure is a new question.
  const [asked, setAsked] = useState({ address: '', times: 0 });
  const isAsked = asked.address === address;
  const { value: listed, problem } = useLoaded(isAsked ? `${asked.times} ${address}` : null, () =>
    call('import.branches', { text: address }),
  );
  const field = useRef<HTMLDivElement>(null);
  const isListed = listed !== null;
  // The button that asked is replaced by the list, so the list takes the keyboard from it.
  useEffect(() => {
    const now = document.activeElement;
    const isAdrift = !now || now === document.body || now.matches('[data-dialog]');
    if (isListed && isAdrift) field.current?.querySelector('button')?.focus();
  }, [isListed]);
  if (listed) {
    const byDefault = listed.default
      ? t('Default branch ({name})', { name: listed.default })
      : t('default branch');
    const options = [
      { value: '', label: byDefault },
      ...listed.branches.map((name) => ({ value: name, label: name })),
    ];
    return (
      <Field id="import-branch" label={t('Branch')}>
        <div ref={field} className={styles.branch}>
          <SearchSelect
            label={t('Branch')}
            search={t('Search branches')}
            nothing={t('No branch found')}
            value={value}
            groups={[{ label: t('Branch'), options }]}
            onChange={(branch) => pick({ branch })}
            display={value || byDefault}
          />
        </div>
      </Field>
    );
  }
  return (
    <>
      <TextField
        label={t('Branch')}
        value={value}
        placeholder={t('default branch')}
        aria-invalid={problem ? true : undefined}
        aria-describedby={problem ? 'import-branch-problem' : undefined}
        onChange={(next) => pick({ branch: next })}
        onKeyDown={enter}
        action={
          <Button
            icon={GitBranch}
            busy={isAsked && !problem}
            onClick={() => setAsked(({ times }) => ({ address, times: times + 1 }))}
          >
            {t('List branches')}
          </Button>
        }
      />
      {/* As wide as the row: under its own field it would push the fields out of line. */}
      {problem && (
        <p id="import-branch-problem" role="alert" className={styles.repoProblem}>
          {problem}
        </p>
      )}
    </>
  );
}

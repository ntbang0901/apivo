import { FolderOpen } from 'lucide-react';
import { useEffect, useState } from 'react';
import type { ScratchContents } from '@/engine/api';
import { useOtherWorkspaces } from '@/features/parts/otherWorkspaces';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { loadScratch, useScratch } from '@/state/scratch';
import { lastPart } from '@/state/workspaces';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { Select } from '@/ui/Select';
import { Checkbox } from '@/ui/Toggle';
import { toastError } from '@/ui/toast';
import styles from './AbsorbDialog.module.css';
import { absorbScratch } from './scratch';

type Part = 'collections' | 'environments' | 'datasets' | 'history' | 'drafts';

interface Choice {
  id: Part;
  count: (contents: ScratchContents) => number;
  label: (count: number, contents: ScratchContents) => string;
}

const PARTS: Choice[] = [
  {
    id: 'collections',
    count: ({ collections, mocks }) => collections + mocks,
    label: (_, { collections: count, mocks }) =>
      mocks
        ? t('Collections ({count}) and mocks ({mocks})', { count, mocks })
        : t('Collections ({count})', { count }),
  },
  {
    id: 'environments',
    count: ({ environments }) => environments,
    label: (count) => t('Environments ({count})', { count }),
  },
  {
    id: 'datasets',
    count: ({ datasets }) => datasets,
    label: (count) => t('Datasets ({count})', { count }),
  },
  {
    id: 'history',
    count: ({ sends }) => sends,
    label: (count) => t('Send history ({count})', { count }),
  },
  {
    id: 'drafts',
    count: ({ drafts }) => drafts,
    label: (count) => t('Unsaved work and open tabs ({count})', { count }),
  },
];

/** Choose the receiving workspace and what in the scratch area moves there. */
export function AbsorbDialog({ close }: { close: () => void }) {
  const known = useOtherWorkspaces();
  const [picked, setPicked] = useState<string | null>(null);
  const [path, setPath] = useState(known[0]?.path ?? '');
  const [off, setOff] = useState<Part[]>([]);
  const contents = useScratch((state) => state.contents);
  useEffect(
    () => void loadScratch().catch((error) => toastError(t('Could not read it'), error)),
    [],
  );
  const options = known.map(({ name, path }) => ({ value: path, label: name, description: path }));
  if (picked && !known.some((one) => one.path === picked)) {
    options.push({ value: picked, label: lastPart(picked), description: picked });
  }
  const pick = async () => {
    const folder = await platform.pickFolder({ title: t("Choose the workspace's folder") });
    if (!folder) return;
    setPicked(folder);
    setPath(folder);
  };
  const moves = (part: Part) => !off.includes(part);
  const filled = PARTS.filter(({ count }) => contents !== null && count(contents) > 0);
  // A scratch area with only global variables, cookies or header presets can still be moved, since they
  // always go along.
  const hasNone = filled.length > 0 && filled.every(({ id }) => off.includes(id));
  const submit = () => {
    close();
    void absorbScratch(path, {
      collections: moves('collections'),
      environments: moves('environments'),
      datasets: moves('datasets'),
      history: moves('history'),
      drafts: moves('drafts'),
    });
  };

  return (
    <Dialog
      title={t('Move the scratch space into an existing workspace')}
      description={t(
        'Missing globals, cookies and header presets are added. Where globals share a name, the receiving workspace keeps its value.',
      )}
      size="md"
      submitLabel={t('Move')}
      submitDisabled={!path || !contents || hasNone}
      onClose={close}
      onSubmit={submit}
    >
      <div className={styles.target}>
        <Select
          label={t('Receiving workspace')}
          className={styles.select ?? ''}
          value={path}
          options={options}
          onChange={setPath}
        />
        <Button icon={FolderOpen} onClick={() => void pick()}>
          {t('Choose a folder…')}
        </Button>
      </div>
      {contents && (
        <fieldset className={styles.parts}>
          <legend>{t('What moves')}</legend>
          {PARTS.map(({ id, count, label }) => (
            <Checkbox
              key={id}
              label={label(count(contents), contents)}
              checked={count(contents) > 0 && moves(id)}
              disabled={count(contents) === 0}
              onChange={(on) =>
                setOff((old) => (on ? old.filter((one) => one !== id) : [...old, id]))
              }
            />
          ))}
        </fieldset>
      )}
    </Dialog>
  );
}

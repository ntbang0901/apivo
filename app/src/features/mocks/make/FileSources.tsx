import { X } from 'lucide-react';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { useTree } from '@/state/tree';
import { Button, IconButton } from '@/ui/Button';
import { namedOr } from '@/ui/ItemName';
import { Banner } from '@/ui/Notice';
import { Select } from '@/ui/Select';
import { Field, TextField } from '@/ui/TextField';
import { Segmented } from '@/ui/Toggle';
import { copiesData } from '../make';
import styles from '../NewMock.module.css';

/** Data for the mock: a file on the machine, or a dataset of the workspace. */
export function DataSource({
  datasets,
  dataset,
  paths,
  onDataset,
  onPaths,
}: {
  datasets: string[];
  /** `null` means a file is being chosen. */
  dataset: string | null;
  paths: string[];
  onDataset: (dataset: string | null) => void;
  onPaths: (paths: string[]) => void;
}) {
  const nodes = useTree((state) => state.nodes);
  const [first] = datasets;
  return (
    <>
      {first && (
        <Segmented
          label={t('Take the data from')}
          value={dataset === null ? 'files' : 'dataset'}
          options={[
            { value: 'files', label: t('CSV, JSON files') },
            { value: 'dataset', label: 'Dataset' },
          ]}
          onChange={(from) => onDataset(from === 'files' ? null : first)}
        />
      )}
      {dataset === null ? (
        <RowsSource paths={paths} onChange={onPaths} />
      ) : (
        <>
          <Field id="mock-dataset" label="Dataset">
            <Select
              id="mock-dataset"
              label="Dataset"
              value={dataset}
              options={datasets.map((id) => ({ value: id, label: namedOr(nodes[id]?.name) }))}
              onChange={onDataset}
            />
          </Field>
          <p className={styles.hint}>
            {t(
              'Each source of the dataset becomes a resource you can list, add, edit and delete. Its first 20 rows are the initial data.',
            )}
          </p>
        </>
      )}
      <Banner kind="warn">{copiesData()}</Banner>
    </>
  );
}

function RowsSource({ paths, onChange }: { paths: string[]; onChange: (paths: string[]) => void }) {
  const pick = async () => {
    const found = await platform.pickFiles({ title: t('Choose CSV or JSON files'), many: true });
    onChange([...new Set([...paths, ...found])]);
  };
  return (
    <>
      <p className={styles.hint}>
        {t(
          'Each file becomes a resource you can list, add, change and delete. The first 20 rows are the starting data.',
        )}
      </p>
      {paths.length > 0 && (
        <ul className={styles.files} aria-label={t('Chosen files')}>
          {paths.map((path) => (
            <li key={path}>
              <span className="mono" title={path}>
                {path}
              </span>
              <IconButton
                label={t('Remove {name}', { name: path })}
                icon={X}
                size="sm"
                onClick={() => onChange(paths.filter((one) => one !== path))}
              />
            </li>
          ))}
        </ul>
      )}
      <Button size="sm" data-first-focus onClick={() => void pick()}>
        {t('Choose a file…')}
      </Button>
    </>
  );
}

export type CodeStart = 'blank' | 'postman';

/** Write your own from a starter, or bring over an existing Postman mock folder. */
export function CodeSource({
  start,
  folder,
  onStart,
  onFolder,
}: {
  start: CodeStart;
  folder: string;
  onStart: (start: CodeStart) => void;
  onFolder: (folder: string) => void;
}) {
  const pick = async () => {
    const found = await platform.pickFolder({ title: t('Choose a postman/mocks folder') });
    if (found) onFolder(found);
  };
  return (
    <>
      <Segmented
        label={t('Start from')}
        value={start}
        options={[
          { value: 'blank', label: t('Blank code') },
          { value: 'postman', label: t('Postman mock folder') },
        ]}
        onChange={onStart}
      />
      {start === 'blank' ? (
        <p className={styles.hint}>
          {t(
            'One JavaScript file like a Node server, with one endpoint to start from. It sits next to your collections, so you can commit it.',
          )}
        </p>
      ) : (
        <>
          <div className={styles.folder}>
            <TextField
              label={t('Folder')}
              showLabel={false}
              data-first-focus
              mono
              placeholder="postman/mocks"
              value={folder}
              onChange={onFolder}
            />
            <Button size="sm" onClick={() => void pick()}>
              {t('Choose a folder…')}
            </Button>
          </div>
          <p className={styles.hint}>
            {t(
              'The code and data files are copied into a mock of the app; the original folder is left as is.',
            )}
          </p>
        </>
      )}
    </>
  );
}

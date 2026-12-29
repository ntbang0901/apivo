import clsx from 'clsx';
import { FilePlus, FolderPlus, Link2, TriangleAlert, X } from 'lucide-react';
import { type DragEvent, useState } from 'react';
import type { GrpcDefinition, GrpcProblem } from '@/engine/api';
import { formatNumber, sentence, t } from '@/i18n';
import { Button, IconButton } from '@/ui/Button';
import { ask } from '@/ui/dialogs';
import { Select } from '@/ui/Select';
import {
  addDropped,
  type Extra,
  pickFiles,
  pickFolder,
  pickImportFolder,
  pickMissing,
} from './add';
import styles from './Definition.module.css';

type Source = 'above' | 'server' | 'files';

interface Props {
  value: GrpcDefinition | null;
  onChange: (value: GrpcDefinition | null) => void;
  /** The name of the choice that sets nothing at this level. */
  unset?: string;
  /** The sentence saying what the parent level sets, shown when inheriting. */
  above: string;
  /** Problems found while reading these files. */
  problems: GrpcProblem[];
}

const sourceOf = (value: GrpcDefinition | null): Source => {
  if (!value) return 'above';
  return value.reflection ? 'server' : 'files';
};

const merged = (old: string[], more: string[]) => [...new Set([...old, ...more])];

/** Where the protobuf definition comes from: the parent, the server, or files. */
export function DefinitionEditor({ value, onChange, unset, above, problems }: Props) {
  const [isOver, setOver] = useState(false);
  const files = value?.files ?? [];
  const importPaths = value?.importPaths ?? [];
  const source = sourceOf(value);
  const add = async (found: Promise<Extra | null>) => {
    const extra = await found;
    if (!extra) return;
    onChange({
      reflection: false,
      files: merged(files, extra.files),
      importPaths: merged(importPaths, extra.importPaths),
    });
  };
  const addLink = async () => {
    const link = await ask({
      title: t('Add a link to a definition file'),
      label: t('https link to a .proto or .protoset file'),
      placeholder: 'https://example.com/api/service.proto',
      check: (text) =>
        /^https:\/\/\S+$/.test(text.trim()) ? null : t('The link must start with https://'),
    });
    if (link) await add(Promise.resolve({ files: [link], importPaths: [] }));
  };
  const choose = (next: Source) => {
    if (next === 'above') return onChange(null);
    onChange({ reflection: next === 'server', files, importPaths });
  };
  const drop = (event: DragEvent) => {
    if (!event.dataTransfer.types.includes('Files')) return;
    event.preventDefault();
    setOver(false);
    void add(addDropped(event.dataTransfer));
  };
  const missing = [...new Set(problems.flatMap((problem) => problem.missing ?? []))];
  return (
    <section
      className={clsx(styles.editor, isOver && styles.over)}
      aria-label={t('Protobuf definition')}
      onDragOver={(event) => {
        if (!event.dataTransfer.types.includes('Files')) return;
        event.preventDefault();
        setOver(true);
      }}
      onDragLeave={() => setOver(false)}
      onDrop={drop}
    >
      <div className={styles.line}>
        <Select<Source>
          label={t('Get the definition from')}
          value={source}
          options={[
            { value: 'above', label: unset ?? t('Inherit') },
            { value: 'server', label: t('Server reflection') },
            { value: 'files', label: t('.proto files') },
          ]}
          onChange={choose}
        />
        {source === 'above' && <span className={styles.hint}>{above}</span>}
      </div>
      {source !== 'server' && (
        <div className={styles.tools}>
          <Button size="sm" icon={FilePlus} onClick={() => void add(pickFiles())}>
            {t('Add file…')}
          </Button>
          <Button size="sm" icon={FolderPlus} onClick={() => void add(pickFolder())}>
            {t('Add folder…')}
          </Button>
          <Button size="sm" icon={Link2} onClick={() => void addLink()}>
            {t('Add link…')}
          </Button>
          <span className={styles.hint}>{t('or drag files and folders here')}</span>
        </div>
      )}
      {/* Problems sit above the file list, so the fix button does not drop below the edge. */}
      {!!problems.length && (
        <ul className={styles.problems} aria-label={t('Problems in the definition')}>
          {problems.map((problem, index) => (
            // Problems have nothing of their own to key on.
            <li key={index}>
              <TriangleAlert size={13} aria-hidden />
              <span className="selectable">
                {problem.file &&
                  `${problem.file}${problem.line ? `:${formatNumber(problem.line)}` : ''}: `}
                {sentence(problem.text)}
              </span>
            </li>
          ))}
        </ul>
      )}
      {/* A missing file of a parent level is fixed there; adding it here would override its definition. */}
      {source === 'files' && missing.length > 0 && (
        <div className={styles.tools}>
          <Button size="sm" variant="primary" onClick={() => void add(pickMissing(missing))}>
            {t('Choose the folder that contains {name}', { name: missing[0] ?? '' })}
          </Button>
        </div>
      )}
      {source === 'files' && (
        <>
          <List
            title={t('Definition files')}
            rows={files}
            empty={t('No file yet, so the app still asks the server.')}
            isBroken={(file) =>
              problems.some((problem) => problem.file && file.endsWith(problem.file))
            }
            onRemove={(file) =>
              onChange({
                reflection: false,
                files: files.filter((one) => one !== file),
                importPaths,
              })
            }
          />
          <List
            title={t('Import paths')}
            rows={importPaths}
            empty={t('Folders of the files above are added automatically.')}
            onRemove={(path) =>
              onChange({
                reflection: false,
                files,
                importPaths: importPaths.filter((one) => one !== path),
              })
            }
          />
          <div className={styles.tools}>
            <Button size="sm" variant="ghost" onClick={() => void add(pickImportFolder())}>
              {t('Add import folder…')}
            </Button>
          </div>
        </>
      )}
    </section>
  );
}

interface ListProps {
  title: string;
  rows: string[];
  empty: string;
  isBroken?: (row: string) => boolean;
  onRemove: (row: string) => void;
}

function List({ title, rows, empty, isBroken, onRemove }: ListProps) {
  return (
    <div>
      <h3 className={styles.title}>{title}</h3>
      {!rows.length && <p className={styles.hint}>{empty}</p>}
      <ul className={styles.files} aria-label={title}>
        {rows.map((row) => (
          <li key={row} className={clsx(isBroken?.(row) && styles.broken)}>
            {isBroken?.(row) && <TriangleAlert size={13} aria-hidden />}
            <span className={styles.path} title={row}>
              {row}
            </span>
            {/^([a-z]:)?[\\/]/i.test(row) && (
              <span className={styles.hint}>{t('other machines do not have this file')}</span>
            )}
            <IconButton
              label={t('Remove {name}', { name: row })}
              icon={X}
              size="sm"
              onClick={() => onRemove(row)}
            />
          </li>
        ))}
      </ul>
    </div>
  );
}

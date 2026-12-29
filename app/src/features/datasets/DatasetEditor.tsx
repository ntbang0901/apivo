import { Database, FilePlus2 } from 'lucide-react';
import { useEffect } from 'react';
import type { DatasetDoc } from '@/engine/api';
import { t } from '@/i18n';
import { Parts } from '@/shell/Parts';
import { useDoc } from '@/state/docs';
import { Button } from '@/ui/Button';
import { EmptyState } from '@/ui/Notice';
import { EditorHead } from '../parts/EditorHead';
import { rename } from '../parts/items';
import { addFile } from './actions';
import styles from './DatasetEditor.module.css';
import { readShape } from './follow';
import { openGenerate } from './GenerateDialog';
import { PartList } from './PartList';
import { QueryPane } from './QueryPane';
import { SourcePane } from './SourcePane';
import { type Picked, usePicked } from './state';
import { openYaml } from './yaml';

export function DatasetEditor({ id }: { id: string }) {
  const doc = useDoc<'dataset'>(id);
  const sources = JSON.stringify(doc?.sources ?? []);
  // biome-ignore lint/correctness/useExhaustiveDependencies: ask about the state again when sources change
  useEffect(() => void readShape(id), [id, sources]);
  const picked = usePicked(id);
  if (!doc) return null;
  const part = shown(doc, picked);
  return (
    <div className={styles.editor}>
      <EditorHead
        id={id}
        icon={<Database size={16} aria-hidden />}
        label={t('Dataset name')}
        onRename={(name) => void rename(id, name)}
      >
        <Button size="sm" onClick={() => void openYaml(id)}>
          {t('Edit as YAML')}
        </Button>
      </EditorHead>
      <Parts of="editorNotices" id={id} />
      <div className={styles.body}>
        <PartList id={id} doc={doc} part={part} />
        <div className={styles.main}>
          {!part ? (
            <Empty id={id} />
          ) : part.kind === 'source' ? (
            <SourcePane
              key={part.id}
              id={id}
              doc={doc}
              source={
                doc.sources.find((one) => one.id === part.id) as DatasetDoc['sources'][number]
              }
            />
          ) : (
            <QueryPane
              key={part.kind === 'view' ? part.id : 'draft'}
              id={id}
              doc={doc}
              part={part}
            />
          )}
        </div>
      </div>
    </div>
  );
}

/** The part the user chose, or the first one when it is gone. */
function shown(doc: DatasetDoc, picked: Picked | null): Picked | null {
  if (picked?.kind === 'draft') return picked;
  const list = picked?.kind === 'view' ? doc.views : doc.sources;
  if (picked && list.some((one) => one.id === picked.id)) return picked;
  const [source] = doc.sources;
  if (source) return { kind: 'source', id: source.id };
  const [view] = doc.views;
  return view ? { kind: 'view', id: view.id } : null;
}

function Empty({ id }: { id: string }) {
  return (
    <EmptyState
      icon={Database}
      title={t('This dataset has no sources')}
      actions={
        <>
          <Button icon={FilePlus2} onClick={() => void addFile(id)}>
            {t('Choose a file…')}
          </Button>
          <Button onClick={() => void openGenerate(id)}>{t('Generate data…')}</Button>
        </>
      }
    >
      {t('Each source is a table you can query with SQL.')}
    </EmptyState>
  );
}

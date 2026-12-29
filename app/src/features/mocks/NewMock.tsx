import { useState } from 'react';
import type { MakeFrom, MockTemplate } from '@/engine/api';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { useTree } from '@/state/tree';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { namedOr } from '@/ui/ItemName';
import { Select } from '@/ui/Select';
import { Field, NumberField, TextField } from '@/ui/TextField';
import { Segmented } from '@/ui/Toggle';
import { makeMock } from './make';
import { type Answers, CodeChoice } from './make/CodeChoice';
import { CodeSource, type CodeStart, DataSource } from './make/FileSources';
import styles from './NewMock.module.css';

export type Source = 'collection' | 'spec' | 'data' | 'json' | 'template' | 'code';

export async function newMock(source?: Source): Promise<void> {
  await openDialog((close) => <NewMock start={source} close={close} />);
}

/** `cart` generates code directly, not through a collection like the other templates. */
type Template = MockTemplate | 'cart';

const TEMPLATES: { value: Template; label: () => string }[] = [
  { value: 'users', label: () => t('User') },
  { value: 'products', label: () => t('Products') },
  { value: 'orders', label: () => t('Orders') },
  { value: 'posts', label: () => t('Posts') },
  { value: 'cart', label: () => t('Shopping cart, written in JavaScript') },
];

function NewMock({ start, close }: { start: Source | undefined; close: () => void }) {
  const { collections, datasets, nodes } = useTree();
  // With no collection yet, the way that works at once is opened by default.
  const [source, setSource] = useState<Source>(
    start ?? (collections.length ? 'collection' : 'template'),
  );
  const [collection, setCollection] = useState(collections[0] ?? '');
  const [spec, setSpec] = useState('');
  const [method, setMethod] = useState('GET');
  const [path, setPath] = useState('');
  const [status, setStatus] = useState<number | null>(200);
  const [body, setBody] = useState('{\n  "name": "{{$randomFullName}}"\n}');
  const [template, setTemplate] = useState<Template>('users');
  const [paths, setPaths] = useState<string[]>([]);
  const [dataset, setDataset] = useState<string | null>(null);
  const [codeStart, setCodeStart] = useState<CodeStart>('blank');
  const [folder, setFolder] = useState('');
  const [answers, setAnswers] = useState<Answers>('examples');
  const [sync, setSync] = useState(true);
  const [busy, setBusy] = useState(false);
  const canAnswerByCode = source === 'collection' || source === 'spec';

  const from = (): MakeFrom | null => {
    if (source === 'collection') return collection ? { type: 'collection', id: collection } : null;
    if (source === 'template') {
      return template === 'cart' ? { type: 'cart' } : { type: 'template', template };
    }
    if (source === 'data') {
      if (dataset) return { type: 'dataset', id: dataset };
      return paths.length ? { type: 'rows', paths } : null;
    }
    if (source === 'code') {
      if (codeStart === 'blank') return { type: 'blank' };
      return folder.trim() ? { type: 'postman', path: folder.trim() } : null;
    }
    if (source === 'json') {
      if (!path.trim() || status === null) return null;
      return { type: 'json', method, path, status, body };
    }
    // The engine tells whether this is a link, a path or document content.
    return spec.trim() ? { type: 'spec', source: { type: 'text', text: spec } } : null;
  };
  const submit = async () => {
    const chosen = from();
    if (!chosen) return;
    setBusy(true);
    const code = canAnswerByCode && answers !== 'examples' ? { mode: answers, sync } : undefined;
    const made = await makeMock(chosen, code ? { code } : {});
    // If it cannot be built the dialog stays, to fix without retyping.
    if (made) close();
    else setBusy(false);
  };
  const pickFile = async () => {
    const [file] = await platform.pickFiles({ title: t('Choose an API description file') });
    if (file) setSpec(file);
  };
  return (
    <Dialog
      title={t('New mock')}
      onClose={close}
      onSubmit={() => void submit()}
      submitLabel={t('Build and run')}
      submitDisabled={from() === null}
      busy={busy}
      size="md"
    >
      <Segmented
        label={t('Build from')}
        value={source}
        options={[
          { value: 'collection', label: t('Collections') },
          { value: 'spec', label: t('API description') },
          { value: 'data', label: t('Data') },
          { value: 'json', label: t('Paste JSON') },
          { value: 'template', label: t('Template') },
          { value: 'code', label: t('JavaScript') },
        ]}
        onChange={setSource}
      />
      <div className={styles.form}>
        {source === 'collection' &&
          (collections.length ? (
            <Field id="mock-collection" label={t('Collection with examples')}>
              <Select
                id="mock-collection"
                label={t('Collection with examples')}
                value={collection}
                options={collections.map((id) => ({ value: id, label: namedOr(nodes[id]?.name) }))}
                onChange={setCollection}
              />
            </Field>
          ) : (
            <p className={styles.hint}>
              {t('This workspace has no collection yet. Choose another way above.')}
            </p>
          ))}
        {source === 'spec' && (
          <>
            <label className={styles.label} htmlFor="mock-spec">
              {t('File path, link, or the content of an OpenAPI, Swagger or RAML document')}
            </label>
            <textarea
              id="mock-spec"
              data-first-focus
              className={`${styles.area} mono`}
              rows={8}
              spellCheck={false}
              value={spec}
              onChange={(event) => setSpec(event.target.value)}
            />
            <Button size="sm" onClick={() => void pickFile()}>
              {t('Choose a file…')}
            </Button>
          </>
        )}
        {source === 'json' && (
          <>
            <div className={styles.line}>
              <Select
                label={t('Method')}
                value={method}
                options={['GET', 'POST', 'PUT', 'PATCH', 'DELETE'].map((value) => ({
                  value,
                  label: value,
                }))}
                onChange={setMethod}
              />
              <TextField
                label={t('Path')}
                showLabel={false}
                data-first-focus
                mono
                placeholder="/users/:id"
                value={path}
                onChange={setPath}
              />
              <NumberField
                label={t('Status')}
                value={status}
                min={200}
                max={599}
                onChange={setStatus}
              />
            </div>
            <label className={styles.label} htmlFor="mock-json">
              {t('JSON to return')}
            </label>
            <textarea
              id="mock-json"
              className={`${styles.area} mono`}
              rows={8}
              spellCheck={false}
              value={body}
              onChange={(event) => setBody(event.target.value)}
            />
          </>
        )}
        {source === 'data' && (
          <DataSource
            datasets={datasets}
            dataset={dataset}
            paths={paths}
            onDataset={setDataset}
            onPaths={setPaths}
          />
        )}
        {source === 'code' && (
          <CodeSource
            start={codeStart}
            folder={folder}
            onStart={setCodeStart}
            onFolder={setFolder}
          />
        )}
        {source === 'template' && (
          <>
            <Field id="mock-template" label={t('Template set')}>
              <Select
                id="mock-template"
                label={t('Template set')}
                value={template}
                options={TEMPLATES.map(({ value, label }) => ({ value, label: label() }))}
                onChange={setTemplate}
              />
            </Field>
            <p className={styles.hint}>
              {template === 'cart'
                ? t(
                    'Add to the cart, view it and check out. The code remembers the cart between calls.',
                  )
                : t(
                    'Five endpoints to list, view, create, update and delete, with fake data that changes on every call.',
                  )}
            </p>
          </>
        )}
        {canAnswerByCode && (source === 'spec' || collections.length > 0) && (
          <CodeChoice
            value={answers}
            sync={sync}
            // Pasted content leaves nowhere to read it again from.
            canSync={source === 'collection' || !spec.includes('\n')}
            onChange={setAnswers}
            onSync={setSync}
          />
        )}
        {(source === 'json' ||
          (source === 'template' && template !== 'cart') ||
          (source === 'spec' && answers === 'examples')) && (
          <p className={styles.hint}>
            {t('A new collection is created to hold the examples; edit it and the mock follows.')}
          </p>
        )}
      </div>
    </Dialog>
  );
}

import { Server } from 'lucide-react';
import { useId, useState } from 'react';
import type { MockDoc, MockMatch } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { useRefreshed } from '@/features/parts/useLoaded';
import { t } from '@/i18n';
import { editDoc, useDocs } from '@/state/docs';
import { nameOf, nodeOf, reloadTree, useTree } from '@/state/tree';
import { activeEnvironment, chooseEnvironment } from '@/state/variables';
import { Button } from '@/ui/Button';
import { Select } from '@/ui/Select';
import { Field, NumberField, TextField } from '@/ui/TextField';
import { Switch } from '@/ui/Toggle';
import { toast } from '@/ui/toast';
import { CodeSettings, ToCode } from '../code/CodeSettings';
import { useVersion } from '../useVersion';
import styles from './Settings.module.css';

const named = (id: string) => {
  const node = nodeOf(id);
  return node ? nameOf(node) : t('Was deleted');
};

export function Settings({ id, doc }: { id: string; doc: MockDoc }) {
  const { collections, environments } = useTree();
  const own = useId();
  const change = (some: Partial<MockDoc>) => editDoc<'mock'>(id, some);
  const match = (some: Partial<MockMatch>) => change({ match: { ...doc.match, ...some } });
  const isCode = doc.answers === 'code';
  const collectionLabel = isCode
    ? t('Collection for pm.mock and call names')
    : t('Answer with examples from');
  return (
    <div className={styles.form}>
      <Field id={`${own}-source`} label={collectionLabel}>
        <Select
          id={`${own}-source`}
          label={collectionLabel}
          value={doc.collection ?? ''}
          options={[
            ...(isCode ? [{ value: '', label: t('No collection') }] : []),
            ...collections.map((one) => ({ value: one, label: named(one) })),
            ...(doc.collection && !nodeOf(doc.collection)
              ? [{ value: doc.collection, label: t('Collection was deleted') }]
              : []),
          ]}
          onChange={(collection) => change({ collection: collection || null })}
        />
      </Field>
      <Field id={`${own}-environment`} label={t('Take variable values from environment')}>
        <Select
          id={`${own}-environment`}
          label={t('Take variable values from environment')}
          value={doc.environment ?? ''}
          options={[
            { value: '', label: t('No environment') },
            ...environments.map((one) => ({ value: one, label: named(one) })),
          ]}
          onChange={(environment) => change({ environment: environment || null })}
        />
      </Field>
      <NumberField
        label={t('Port')}
        hint={t('A new port takes effect on the next run.')}
        value={doc.port}
        min={1}
        max={65_535}
        onChange={(port) => port && change({ port })}
      />
      <Switch
        label={t('Allow web pages to call (CORS)')}
        hint={t('A browser on another address can read the answer.')}
        checked={doc.cors}
        onChange={(cors) => change({ cors })}
      />
      {isCode ? (
        <CodeSettings doc={doc} change={change} />
      ) : (
        <>
          <h3 className={styles.title}>{t('Choose an example')}</h3>
          <Switch
            label={t('Compare the whole body')}
            hint={t('Only return examples whose request body is identical.')}
            checked={doc.match.body}
            onChange={(body) => match({ body })}
          />
          <HeaderNames headers={doc.match.headers} onChange={(headers) => match({ headers })} />
          <Switch
            label={t('Accept slightly mistyped paths')}
            hint={t('Off means every path segment must be right, so wrong calls are easy to spot.')}
            checked={doc.match.loose}
            onChange={(loose) => match({ loose })}
          />
          <ToCode id={id} doc={doc} />
        </>
      )}
      <Point id={id} doc={doc} />
    </div>
  );
}

/** The field keeps what is typed, since a trailing comma is not a header name yet. */
function HeaderNames({
  headers,
  onChange,
}: {
  headers: string[];
  onChange: (h: string[]) => void;
}) {
  const [typed, setTyped] = useState<string | null>(null);
  return (
    <TextField
      label={t('Also compare these headers')}
      hint={t('Header names, separated by commas.')}
      mono
      value={typed ?? headers.join(', ')}
      onBlur={() => setTyped(null)}
      onChange={(text) => {
        setTyped(text);
        onChange(
          text
            .split(',')
            .map((name) => name.trim())
            .filter(Boolean),
        );
      }}
    />
  );
}

/** Lets the collection's requests call the mock while the real addresses stay. */
function Point({ id, doc }: { id: string; doc: MockDoc }) {
  const [wanted, choose] = useState('');
  const revision = useDocs(({ docs }) => docs[id]?.saved?.revision ?? '');
  const version = useVersion('itemsChanged');
  const { value: found } = useRefreshed(`${id} ${revision} ${version}`, () =>
    call('mock.addresses', { mock: id }),
  );
  const variables = found ?? [];
  const variable = wanted || variables[0]?.name || '';
  const target = doc.address;
  const point = async () => {
    const base = activeEnvironment() ?? undefined;
    const made = await attempt(t('Could not create the environment'), () =>
      call('mock.point', { mock: id, variable, ...(base ? { base } : {}) }),
    );
    if (!made) return;
    await reloadTree();
    chooseEnvironment(made.environment);
    toast(t('Now using environment "{name}"', { name: made.name }), {
      kind: 'ok',
      description: t('Requests using {variable} now call the mock.', { variable }),
    });
  };
  return (
    <section className={styles.point}>
      <h3 className={styles.title}>{t('Environment pointing at the mock')}</h3>
      <p className={styles.hint}>
        {t(
          'Creates a separate environment that points at the mock. The environment in use keeps its values.',
        )}
      </p>
      {target && nodeOf(target.environment) && (
        <p className={styles.current}>
          <span>
            {t('Already have "{name}", variable {variable}', {
              name: named(target.environment),
              variable: target.name,
            })}
          </span>
          <Button size="sm" onClick={() => chooseEnvironment(target.environment)}>
            {t('Use this environment')}
          </Button>
        </p>
      )}
      {variables.length ? (
        <div className={styles.line}>
          <Select
            label={t('URL variable')}
            value={variable}
            options={variables.map((one) => ({
              value: one.name,
              label: t('{name} ({count} {count:request|requests})', {
                name: one.name,
                count: one.count,
              }),
            }))}
            onChange={choose}
          />
          <Button icon={Server} onClick={() => void point()}>
            {t('Create an environment pointing at the mock')}
          </Button>
        </div>
      ) : (
        <p className={styles.hint}>
          {t(
            "Requests in this collection don't use a variable for the base URL, for example {example}.",
            {
              example: '{{baseUrl}}',
            },
          )}
        </p>
      )}
    </section>
  );
}

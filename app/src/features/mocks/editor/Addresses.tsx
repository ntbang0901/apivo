import { Copy, FileQuestion, Plus } from 'lucide-react';
import type { MockDoc, MockEndpoints } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { t } from '@/i18n';
import { editDoc } from '@/state/docs';
import { openExample, openItem } from '@/state/tabs';
import { reloadTree } from '@/state/tree';
import { Button, IconButton } from '@/ui/Button';
import { ItemName, namedOr } from '@/ui/ItemName';
import { MethodLabel } from '@/ui/Labels';
import { EmptyState } from '@/ui/Notice';
import { Select } from '@/ui/Select';
import { activeScenario } from '../scenarios';
import { copyUrl, useRunningMock } from '../state';
import styles from './Addresses.module.css';

interface Props {
  id: string;
  doc: MockDoc;
  url: string;
  found: MockEndpoints | null;
}

/** The value of "let the mock choose the example". */
const AUTO = '';

export function Addresses({ id, doc, url, found }: Props) {
  const running = useRunningMock(id);
  // A whole-mock error already has its banner above; do not invite adding examples to a collection that is
  // gone.
  if (!found || (found.problem && !found.endpoints.length)) return null;
  if (!found.endpoints.length) {
    return (
      <EmptyState
        icon={FileQuestion}
        title={t('No endpoints yet')}
        actions={
          doc.collection && (
            <Button onClick={() => openItem(doc.collection ?? '')}>
              {t('Open the collection')}
            </Button>
          )
        }
      >
        {t(
          'Add requests to the collection, send them, then press "Save as example". The mock answers with those examples.',
        )}
      </EmptyState>
    );
  }
  const scenario = activeScenario(doc, running?.scenario);
  const pin = (request: string, example: string) => {
    editDoc<'mock'>(id, (mock) => ({
      scenarios: mock.scenarios.map((one) => {
        if (one.name !== scenario?.name) return one;
        const { [request]: _, ...others } = one.pins;
        return { ...one, pins: example === AUTO ? others : { ...others, [request]: example } };
      }),
    }));
  };
  const addExample = async (request: string) => {
    const made = await attempt(t("Couldn't create the example"), () =>
      call('mock.example', { request }),
    );
    if (!made) return;
    await reloadTree();
    openExample(made.example);
  };
  return (
    <>
      {doc.scenarios.length > 1 && scenario && (
        <p className={styles.note}>
          {t(
            'The example you pin here is written into the "{name}" scenario. Save so the mock uses it.',
            {
              name: scenario.name,
            },
          )}
        </p>
      )}
      <ul className={styles.list} aria-label={t('Endpoints the mock answers')}>
        {found.endpoints.map((one) => {
          const pinned = scenario?.pins[one.request] ?? AUTO;
          const count = running?.counts.requests[one.request] ?? 0;
          const name = namedOr(one.name);
          return (
            <li key={one.request} className={styles.row}>
              <MethodLabel method={one.method} />
              <button
                type="button"
                className={styles.path}
                title={`${one.path}\n${name}`}
                onClick={() => openItem(one.request)}
              >
                <code>{one.path}</code>
                <span className={styles.name}>
                  <ItemName name={one.name} />
                </span>
              </button>
              <span className={styles.count}>
                {running && running.run !== null && t('{count} {count:call|calls}', { count })}
              </span>
              {one.examples.length ? (
                <Select
                  size="sm"
                  className={styles.example}
                  label={t('Example returned by {name}', { name })}
                  value={pinned}
                  options={[
                    {
                      value: AUTO,
                      label: t('Choose automatically ({count} {count:example|examples})', {
                        count: one.examples.length,
                      }),
                    },
                    ...one.examples.map((example) => ({
                      value: example.id,
                      label: `${example.status} · ${namedOr(example.name)}`,
                    })),
                  ]}
                  onChange={(example) => pin(one.request, example)}
                />
              ) : (
                <Button size="sm" icon={Plus} onClick={() => void addExample(one.request)}>
                  {t('Create example')}
                </Button>
              )}
              <IconButton
                label={t('Copy the URL of {name}', { name })}
                icon={Copy}
                size="sm"
                onClick={() => void copyUrl(`${url}${one.path}`)}
              />
            </li>
          );
        })}
      </ul>
    </>
  );
}

import { Server } from 'lucide-react';
import { useEffect, useId } from 'react';
import type { BaseAddress, RunConfig, RunMock } from '@/engine/api';
import { call } from '@/engine/client';
import { OptionGroup } from '@/features/parts/OptionGroup';
import { useRefreshed } from '@/features/parts/useLoaded';
import { t } from '@/i18n';
import { openDoc, useDoc } from '@/state/docs';
import { nameOf, nodeOf, pathTo, useTree } from '@/state/tree';
import { Button } from '@/ui/Button';
import { Select } from '@/ui/Select';
import { Field } from '@/ui/TextField';
import { makeMock } from './make';
import styles from './RunOptions.module.css';
import { useVersion } from './useVersion';

interface Props {
  targets: string[];
  config: RunConfig;
  onChange: (change: Partial<RunConfig>) => void;
}

/** Mỗi địa chỉ mà những request được chạy gọi tới: gửi thật hay để một mock trả lời. */
export function RunMocks({ targets, config, onChange }: Props) {
  const version = useVersion('itemsChanged', 'resync');
  const { value: bases } = useRefreshed(`${targets.join('+')} ${version}`, () =>
    call('run.bases', { targets }),
  );
  if (!bases?.length) return null;
  const set = (url: string, chosen: RunMock | null) =>
    onChange({
      mocks: [...config.mocks.filter((one) => one.url !== url), ...(chosen ? [chosen] : [])],
    });
  const collection = pathTo(targets[0] ?? '')[0]?.id;
  const build = async () => {
    const [first] = bases;
    if (!collection || !first) return;
    const made = await makeMock({ type: 'collection', id: collection }, { open: false });
    if (made) set(first.name, { url: first.name, mock: made.mock, scenario: '' });
  };
  return (
    <OptionGroup title="Mock">
      <p className={styles.hint}>
        {t(
          'Endpoints with a mock chosen are answered by the mock in this run; the real server is not called.',
        )}
      </p>
      {bases.map((base) => (
        <Base
          key={base.name}
          base={base}
          chosen={config.mocks.find((one) => one.url === base.name)}
          onChange={(chosen) => set(base.name, chosen)}
        />
      ))}
      {collection && (
        <Button size="sm" icon={Server} className={styles.build} onClick={() => void build()}>
          {t('Build a mock from this collection')}
        </Button>
      )}
    </OptionGroup>
  );
}

function Base({
  base,
  chosen,
  onChange,
}: {
  base: BaseAddress;
  chosen: RunMock | undefined;
  onChange: (chosen: RunMock | null) => void;
}) {
  const id = useId();
  const mocks = useTree((state) => state.mocks);
  const nodes = useTree((state) => state.nodes);
  const nameFor = (mock: string) => {
    const node = nodes[mock];
    return node ? nameOf(node) : t('Mock was deleted');
  };
  const known = chosen && !mocks.includes(chosen.mock) ? [...mocks, chosen.mock] : mocks;
  return (
    <div className={styles.base}>
      <Field
        id={id}
        label={base.name}
        hint={t('{count} {count:request|requests}', { count: base.count })}
      >
        <Select
          id={id}
          label={base.name}
          value={chosen?.mock ?? ''}
          options={[
            { value: '', label: t('Send to the real server') },
            ...known.map((mock) => ({
              value: mock,
              label: t('Mock {name}', { name: nameFor(mock) }),
            })),
          ]}
          onChange={(mock) => onChange(mock ? { url: base.name, mock, scenario: '' } : null)}
        />
      </Field>
      {chosen && nodeOf(chosen.mock) && (
        <Scenario
          mock={chosen.mock}
          value={chosen.scenario}
          onChange={(scenario) => onChange({ ...chosen, scenario })}
        />
      )}
    </div>
  );
}

function Scenario({
  mock,
  value,
  onChange,
}: {
  mock: string;
  value: string;
  onChange: (scenario: string) => void;
}) {
  const id = useId();
  const doc = useDoc<'mock'>(mock);
  useEffect(() => void openDoc(mock), [mock]);
  if (!doc || doc.scenarios.length < 2) return null;
  return (
    <Field id={id} label={t('Scenario')}>
      <Select
        id={id}
        label={t('Scenario')}
        value={value}
        options={[
          { value: '', label: t('Mock default') },
          ...doc.scenarios.map(({ name }) => ({ value: name, label: name })),
        ]}
        onChange={onChange}
      />
    </Field>
  );
}

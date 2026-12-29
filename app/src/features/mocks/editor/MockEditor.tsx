import { Copy, Play, Send, Server, Square } from 'lucide-react';
import { useRef } from 'react';
import { useRevealWithin } from '@/editor/place';
import { call } from '@/engine/client';
import { EditorHead } from '@/features/parts/EditorHead';
import { useRefreshed } from '@/features/parts/useLoaded';
import { t } from '@/i18n';
import { Parts } from '@/shell/Parts';
import { editDoc, useDoc, useDocs } from '@/state/docs';
import { Button, IconButton } from '@/ui/Button';
import { Menu } from '@/ui/Menu';
import { Banner } from '@/ui/Notice';
import { SectionTabs } from '@/ui/SectionTabs';
import { Select } from '@/ui/Select';
import { CodeAddresses } from '../code/CodeAddresses';
import { CodeBanners } from '../code/CodeBanners';
import { CodeSection } from '../code/CodeSection';
import { fileAt } from '../code/files';
import { Log } from '../log/Log';
import { activeScenario } from '../scenarios';
import {
  copyUrl,
  type MockSection,
  openRequestTo,
  showCode,
  showSection,
  startMock,
  stopMock,
  useMocks,
  useRunningMock,
  useScenario,
} from '../state';
import { StateSection } from '../state/StateSection';
import { useVersion } from '../useVersion';
import { Addresses } from './Addresses';
import { Banners } from './Banners';
import styles from './MockEditor.module.css';
import { Runs } from './Runs';
import { Scenarios } from './Scenarios';
import { Settings } from './Settings';

export function MockEditor({ id }: { id: string }) {
  const doc = useDoc<'mock'>(id);
  const revision = useDocs(({ docs }) => docs[id]?.saved?.revision ?? '');
  const running = useRunningMock(id);
  const section = useMocks(({ sections }) => sections[id] ?? 'addresses');
  const version = useVersion('itemsChanged', 'valuesChanged', 'mocksChanged', 'resync');
  const { value: found, problem: unread } = useRefreshed(`${id} ${revision} ${version}`, () =>
    call('mock.endpoints', { mock: id }),
  );
  const run = useRef<HTMLDivElement>(null);
  const reveal = (pointer: string) => {
    const file = doc && fileAt(doc, pointer);
    if (file) showCode(id, file);
    else showSection(id, 'scenarios');
  };
  useRevealWithin('/scenarios', (rest) => reveal(`/scenarios/${rest}`));
  useRevealWithin('/helpers', (rest) => reveal(`/helpers/${rest}`));
  if (!doc) return null;
  const url = running?.url ?? `http://localhost:${doc.port}`;
  // When another program runs the mock, scenarios and counters live there and the app does not know them.
  const isElsewhere = running?.run === null;
  const scenario = activeScenario(doc, running?.scenario)?.name;
  const choose = (name: string) => {
    if (running) return void useScenario(id, name);
    editDoc<'mock'>(id, {
      scenarios: doc.scenarios.map((one) => ({ ...one, default: one.name === name })),
    });
  };
  const isCode = doc.answers === 'code';
  // Try sending where the mock can answer, preferring GET since calling it changes nothing.
  const answered = isCode
    ? (found?.code ?? [])
    : (found?.endpoints.filter((one) => one.examples.length) ?? []);
  const sample = answered.find((one) => one.method === 'GET') ?? answered[0];
  const code: { id: MockSection; label: string }[] = [
    { id: 'code', label: t('Code') },
    { id: 'state', label: t('State') },
  ];
  const sections: { id: MockSection; label: string; count?: number | undefined }[] = [
    {
      id: 'addresses',
      label: t('Endpoints'),
      count: isCode ? found?.code.length : found?.endpoints.length,
    },
    ...(isCode ? code : []),
    { id: 'scenarios', label: t('Scenarios'), count: doc.scenarios.length },
    { id: 'log', label: t('Log'), count: running?.counts.total || undefined },
    { id: 'runs', label: t('Runs') },
    { id: 'settings', label: t('Settings') },
  ];
  return (
    <div className={styles.page} ref={run}>
      <EditorHead
        id={id}
        icon={<Server size={15} aria-hidden />}
        label={t('Mock name')}
        onRename={(name) => editDoc<'mock'>(id, { name })}
      >
        {!isElsewhere && scenario !== undefined && doc.scenarios.length > 1 && (
          <Select
            size="sm"
            label={t('Active scenario')}
            value={scenario}
            options={doc.scenarios.map((one) => ({ value: one.name, label: one.name }))}
            onChange={choose}
          />
        )}
        {running ? (
          <Button size="sm" icon={Square} onClick={() => void stopMock(id)}>
            {t('Stop')}
          </Button>
        ) : (
          <Menu
            items={[
              { label: t('Run on this machine'), icon: Play, onSelect: () => void startMock(id) },
              {
                label: t('Allow other machines on the network'),
                icon: Play,
                onSelect: () => void startMock(id, true),
              },
            ]}
          >
            <Button size="sm" icon={Play} variant="primary">
              {t('Run')}
            </Button>
          </Menu>
        )}
      </EditorHead>
      <div className={styles.address}>
        <span className={running ? styles.live : styles.off}>
          {running ? t('Running') : t('Stopped')}
        </span>
        <code className={`${styles.url} selectable`}>{url}</code>
        <IconButton label={t('Copy URL')} icon={Copy} size="sm" onClick={() => void copyUrl(url)} />
        <Button
          size="sm"
          icon={Send}
          disabled={!running}
          onClick={() => openRequestTo(`${url}${sample?.path ?? '/'}`, sample?.method)}
        >
          {t('Try a call')}
        </Button>
      </div>
      <Parts of="editorNotices" id={id} />
      <Banners id={id} doc={doc} found={found} />
      {isCode && <CodeBanners id={id} doc={doc} />}
      <SectionTabs
        label={t('Mock sections')}
        value={section}
        sections={sections}
        onChange={(next) => showSection(id, next as MockSection)}
      />
      <div className={styles.body}>
        {section === 'addresses' && unread && <Banner kind="error">{unread}</Banner>}
        {section === 'addresses' &&
          (isCode ? (
            <CodeAddresses id={id} doc={doc} url={url} found={found} />
          ) : (
            <Addresses id={id} doc={doc} url={url} found={found} />
          ))}
        {isCode && section === 'code' && <CodeSection id={id} doc={doc} />}
        {isCode && section === 'state' && <StateSection id={id} doc={doc} />}
        {section === 'scenarios' && <Scenarios id={id} doc={doc} found={found} />}
        {section === 'log' && <Log mock={id} />}
        {section === 'runs' && <Runs mock={id} hasState={isCode} />}
        {section === 'settings' && <Settings id={id} doc={doc} />}
      </div>
    </div>
  );
}

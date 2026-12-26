import { Copy, Play, Send, Server, Square } from 'lucide-react';
import { useRef } from 'react';
import { call } from '@/engine/client';
import { EditorHead } from '@/features/parts/EditorHead';
import { useRefreshed } from '@/features/parts/useLoaded';
import { sentence, t } from '@/i18n';
import { save } from '@/shell/saving';
import { editDoc, useDoc, useDocs } from '@/state/docs';
import { useTree } from '@/state/tree';
import { Button, IconButton } from '@/ui/Button';
import { Menu } from '@/ui/Menu';
import { Banner } from '@/ui/Notice';
import { SectionTabs } from '@/ui/SectionTabs';
import { Select } from '@/ui/Select';
import { Log } from '../log/Log';
import { activeScenario } from '../scenarios';
import {
  copyUrl,
  type MockSection,
  openRequestTo,
  showSection,
  startMock,
  stopMock,
  useMocks,
  useRunningMock,
  useScenario,
} from '../state';
import { useVersion } from '../useVersion';
import { Addresses } from './Addresses';
import styles from './MockEditor.module.css';
import { Runs } from './Runs';
import { Scenarios } from './Scenarios';
import { Settings } from './Settings';

export function MockEditor({ id }: { id: string }) {
  const doc = useDoc<'mock'>(id);
  const isDirty = useDocs(({ docs }) => docs[id]?.dirty ?? false);
  const revision = useDocs(({ docs }) => docs[id]?.saved?.revision ?? '');
  const running = useRunningMock(id);
  const section = useMocks(({ sections }) => sections[id] ?? 'addresses');
  const collections = useTree((state) => state.collections);
  const nodes = useTree((state) => state.nodes);
  const version = useVersion('itemsChanged', 'valuesChanged', 'mocksChanged', 'resync');
  const { value: found } = useRefreshed(`${id} ${revision} ${version}`, () =>
    call('mock.endpoints', { mock: id }),
  );
  const run = useRef<HTMLDivElement>(null);
  if (!doc) return null;
  const url = running?.url ?? `http://localhost:${doc.port}`;
  // Chương trình khác chạy mock thì kịch bản và số đếm nằm ở đó, app không biết.
  const isElsewhere = running?.run === null;
  const scenario = activeScenario(doc, running?.scenario)?.name;
  const choose = (name: string) => {
    if (running) return void useScenario(id, name);
    editDoc<'mock'>(id, {
      scenarios: doc.scenarios.map((one) => ({ ...one, default: one.name === name })),
    });
  };
  // Gửi thử tới chỗ mock trả lời được, ưu tiên GET vì gọi nó không đổi gì.
  const answered = found?.endpoints.filter((one) => one.examples.length) ?? [];
  const sample = answered.find((one) => one.method === 'GET') ?? answered[0];
  const useRunningPort = () => {
    if (!running) return;
    editDoc<'mock'>(id, { port: running.port });
    void save(id);
  };
  const sections: { id: MockSection; label: string; count?: number | undefined }[] = [
    { id: 'addresses', label: t('Địa chỉ§nhiều'), count: found?.endpoints.length },
    { id: 'scenarios', label: t('Kịch bản§nhiều'), count: doc.scenarios.length },
    { id: 'log', label: t('Log'), count: running?.counts.total || undefined },
    { id: 'runs', label: t('Các lần chạy') },
    { id: 'settings', label: t('Cài đặt') },
  ];
  return (
    <div className={styles.page} ref={run}>
      <EditorHead
        id={id}
        icon={<Server size={15} aria-hidden />}
        label={t('Tên mock')}
        onRename={(name) => editDoc<'mock'>(id, { name })}
      >
        {!isElsewhere && scenario !== undefined && doc.scenarios.length > 1 && (
          <Select
            size="sm"
            label={t('Kịch bản đang dùng')}
            value={scenario}
            options={doc.scenarios.map((one) => ({ value: one.name, label: one.name }))}
            onChange={choose}
          />
        )}
        {running ? (
          <Button size="sm" icon={Square} onClick={() => void stopMock(id)}>
            {t('Dừng')}
          </Button>
        ) : (
          <Menu
            items={[
              { label: t('Chạy trên máy này'), icon: Play, onSelect: () => void startMock(id) },
              {
                label: t('Cho máy khác trong mạng gọi'),
                icon: Play,
                onSelect: () => void startMock(id, true),
              },
            ]}
          >
            <Button size="sm" icon={Play} variant="primary">
              {t('Chạy')}
            </Button>
          </Menu>
        )}
      </EditorHead>
      <div className={styles.address}>
        <span className={running ? styles.live : styles.off}>
          {running ? t('Đang chạy') : t('Đã dừng')}
        </span>
        <code className={`${styles.url} selectable`}>{url}</code>
        <IconButton label={t('Chép URL')} icon={Copy} size="sm" onClick={() => void copyUrl(url)} />
        <Button
          size="sm"
          icon={Send}
          disabled={!running}
          onClick={() => openRequestTo(`${url}${sample?.path ?? '/'}`, sample?.method)}
        >
          {t('Gửi thử')}
        </Button>
      </div>
      {running && isDirty && (
        <Banner
          kind="warn"
          actions={
            <Button size="sm" onClick={() => void save(id)}>
              {t('Lưu')}
            </Button>
          }
        >
          {t('Có thay đổi chưa lưu, mock vẫn đang dùng bản đã lưu.')}
        </Banner>
      )}
      {isElsewhere && (
        <Banner kind="info">
          {t(
            'Mock này do một chương trình khác trên máy chạy, ví dụ lệnh s1post mock run. Kịch bản đang dùng và số lần gọi xem ở đó.',
          )}
        </Banner>
      )}
      {running?.busy && (
        <Banner
          kind="warn"
          actions={
            doc.port !== running.port && (
              <Button size="sm" onClick={useRunningPort}>
                {t('Đổi cổng của mock thành {port}', { port: String(running.port) })}
              </Button>
            )
          }
        >
          {running.busy.holder
            ? t('Cổng {port} đang bị {holder} dùng nên mock chạy ở {actual}', {
                port: String(running.busy.port),
                holder: running.busy.holder,
                actual: String(running.port),
              })
            : t('Cổng {port} đang bận nên mock chạy ở {actual}', {
                port: String(running.busy.port),
                actual: String(running.port),
              })}
        </Banner>
      )}
      {running?.lanUrl && (
        <Banner
          kind="warn"
          actions={
            <Button size="sm" icon={Copy} onClick={() => void copyUrl(running.lanUrl ?? '')}>
              {t('Chép')}
            </Button>
          }
        >
          {t('Ai trong mạng này cũng gọi được mock, ở {url}', { url: running.lanUrl })}
        </Banner>
      )}
      {found?.problem && (
        <Banner
          kind="error"
          actions={
            <Select
              size="sm"
              label={t('Chọn collection khác')}
              value={doc.collection ?? ''}
              display={t('Chọn collection khác')}
              options={collections.map((one) => ({ value: one, label: nodes[one]?.name ?? '' }))}
              onChange={(collection) => {
                editDoc<'mock'>(id, { collection });
                void save(id);
              }}
            />
          }
        >
          {sentence(found.problem)}
        </Banner>
      )}
      {found?.warnings.map((warning) => (
        <Banner key={warning} kind="warn">
          {warning}
        </Banner>
      ))}
      <SectionTabs
        label={t('Mục của mock')}
        value={section}
        sections={sections}
        onChange={(next) => showSection(id, next as MockSection)}
      />
      <div className={styles.body}>
        {section === 'addresses' && <Addresses id={id} doc={doc} url={url} found={found} />}
        {section === 'scenarios' && <Scenarios id={id} doc={doc} found={found} />}
        {section === 'log' && <Log mock={id} />}
        {section === 'runs' && <Runs mock={id} />}
        {section === 'settings' && <Settings id={id} doc={doc} />}
      </div>
    </div>
  );
}

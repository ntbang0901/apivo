import { Play, Plus, Star, Trash2 } from 'lucide-react';
import { useState } from 'react';
import type { MockDoc, MockEndpoints, MockFaults, MockScenario } from '@/engine/api';
import { undoable } from '@/features/parts/undo';
import { t } from '@/i18n';
import { editDoc } from '@/state/docs';
import { Button, IconButton } from '@/ui/Button';
import { ask } from '@/ui/dialogs';
import { Badge } from '@/ui/Labels';
import { Select } from '@/ui/Select';
import { Field, NumberField } from '@/ui/TextField';
import { activeScenario, scenarioName } from '../scenarios';
import { useRunningMock, useScenario } from '../state';
import styles from './Scenarios.module.css';

interface Props {
  id: string;
  doc: MockDoc;
  found: MockEndpoints | null;
}

export function Scenarios({ id, doc, found }: Props) {
  const live = useRunningMock(id);
  // Mock của chương trình khác thì app không biết nó đang dùng kịch bản nào, cũng không đổi được.
  const running = live?.run === null ? undefined : live;
  const inUse = activeScenario(doc, running?.scenario);
  const [wanted, choose] = useState<string | null>(null);
  const shown = doc.scenarios.find((one) => one.name === wanted) ?? inUse;
  const setAll = (scenarios: MockScenario[]) => editDoc<'mock'>(id, { scenarios });
  const change = (some: Partial<MockScenario>) =>
    setAll(doc.scenarios.map((one) => (one.name === shown?.name ? { ...one, ...some } : one)));
  const add = async () => {
    const typed = await ask({
      title: t('Kịch bản mới'),
      label: t('Tên kịch bản'),
      submitLabel: t('Thêm'),
    });
    if (typed === null) return;
    const name = freeName(doc, scenarioName(typed) || 'kich-ban');
    setAll([...doc.scenarios, { name, default: false, pins: {}, faults: { only: [] } }]);
    choose(name);
  };
  const remove = (name: string) => {
    const before = doc.scenarios;
    const left = before.filter((one) => one.name !== name);
    if (!left.some((one) => one.default) && left[0]) left[0] = { ...left[0], default: true };
    setAll(left);
    undoable(t('Đã xóa kịch bản "{name}"', { name }), () => setAll(before));
  };
  return (
    <div className={styles.layout}>
      <div className={styles.side}>
        <ul aria-label={t('Kịch bản§nhiều')}>
          {doc.scenarios.map((one) => (
            <li key={one.name}>
              <button
                type="button"
                className={styles.item}
                aria-current={one.name === shown?.name || undefined}
                onClick={() => choose(one.name)}
              >
                <span className={styles.name}>{one.name}</span>
                {running && one.name === running.scenario && (
                  <Badge tone="ok">{t('Đang dùng')}</Badge>
                )}
                {one.default && <Badge>{t('Mặc định')}</Badge>}
              </button>
            </li>
          ))}
        </ul>
        <Button size="sm" icon={Plus} onClick={() => void add()}>
          {t('Thêm kịch bản')}
        </Button>
      </div>
      {shown && (
        <div className={styles.faults}>
          <div className={styles.actions}>
            <h3 className={styles.title}>{shown.name}</h3>
            {running && shown.name !== running.scenario && (
              <Button size="sm" icon={Play} onClick={() => void useScenario(id, shown.name)}>
                {t('Dùng ngay')}
              </Button>
            )}
            {!shown.default && (
              <Button
                size="sm"
                icon={Star}
                onClick={() =>
                  setAll(doc.scenarios.map((one) => ({ ...one, default: one.name === shown.name })))
                }
              >
                {t('Đặt làm mặc định')}
              </Button>
            )}
            {doc.scenarios.length > 1 && (
              <IconButton
                label={t('Xóa kịch bản')}
                icon={Trash2}
                size="sm"
                onClick={() => remove(shown.name)}
              />
            )}
          </div>
          <Faults faults={shown.faults} onChange={(faults) => change({ faults })} />
          <Pins scenario={shown} found={found} onChange={(pins) => change({ pins })} />
        </div>
      )}
    </div>
  );
}

function freeName(doc: MockDoc, name: string): string {
  const taken = (one: string) => doc.scenarios.some((scenario) => scenario.name === one);
  if (!taken(name)) return name;
  let number = 2;
  while (taken(`${name}-${number}`)) number += 1;
  return `${name}-${number}`;
}

interface FaultsProps {
  faults: MockFaults;
  onChange: (faults: MockFaults) => void;
}

type Numeric = 'delayMs' | 'delayMaxMs' | 'failFirst' | 'status' | 'perMinute' | 'chaosPercent';

function Faults({ faults, onChange }: FaultsProps) {
  const number = (key: Numeric, label: string, hint: string, max: number, unit?: string) => (
    <NumberField
      label={label}
      hint={hint}
      value={faults[key] ?? null}
      placeholder={t('Không')}
      // Mã dưới 200 không phải một câu trả lời lỗi.
      min={key === 'status' ? 200 : 0}
      max={max}
      {...(unit ? { unit } : {})}
      onChange={(value) => {
        const { [key]: _, ...others } = faults;
        onChange(value === null || value === 0 ? others : { ...others, [key]: value });
      }}
    />
  );
  return (
    <div className={styles.fields}>
      {number('delayMs', t('Chờ trước khi trả'), t('Giả lúc server chậm.'), 600_000, 'ms')}
      {number('delayMaxMs', t('Chờ nhiều nhất'), t('Có thì độ chờ là ngẫu nhiên.'), 600_000, 'ms')}
      {number('status', t('Trả status lỗi'), t('Ví dụ 500 hay 503.'), 599)}
      {number('failFirst', t('Chỉ lỗi vài lần đầu'), t('Sau đó trả bình thường.'), 1000)}
      {number('perMinute', t('Giới hạn mỗi phút'), t('Quá số này thì trả 429.'), 100_000)}
      {number('chaosPercent', t('Lỗi ngẫu nhiên'), t('Phần trăm lần gọi bị lỗi 5xx.'), 100, '%')}
      <div className={styles.wide}>
        <Field id="mock-end" label={t('Cách làm đứt kết nối')}>
          <Select
            id="mock-end"
            label={t('Cách làm đứt kết nối')}
            value={faults.end ?? ''}
            options={[
              { value: '', label: t('Không làm đứt') },
              { value: 'close', label: t('Đóng ngay, không trả gì') },
              { value: 'hang', label: t('Im lặng, để bên gọi hết giờ') },
              { value: 'cut', label: t('Trả nửa chừng rồi đứt') },
            ]}
            onChange={(end) => {
              const { end: _, ...others } = faults;
              onChange(end === '' ? others : { ...others, end });
            }}
          />
        </Field>
      </div>
      <label className={styles.wide}>
        <span className={styles.label}>{t('Chỉ áp cho các địa chỉ này, mỗi dòng một cái')}</span>
        <textarea
          className={`${styles.area} mono`}
          rows={3}
          spellCheck={false}
          placeholder="POST /orders/*"
          value={faults.only.join('\n')}
          onChange={(event) =>
            onChange({ ...faults, only: event.target.value ? event.target.value.split('\n') : [] })
          }
        />
      </label>
    </div>
  );
}

interface PinsProps {
  scenario: MockScenario;
  found: MockEndpoints | null;
  onChange: (pins: MockScenario['pins']) => void;
}

function Pins({ scenario, found, onChange }: PinsProps) {
  const pinned = Object.entries(scenario.pins);
  return (
    <section className={styles.pins}>
      <h4 className={styles.label}>{t('Ví dụ được ghim')}</h4>
      {pinned.length === 0 && (
        <p className={styles.hint}>
          {t('Chưa ghim gì. Chọn ví dụ cho từng địa chỉ ở mục Địa chỉ.')}
        </p>
      )}
      <ul>
        {pinned.map(([request, example]) => {
          const endpoint = found?.endpoints.find((one) => one.request === request);
          const name = endpoint?.examples.find((one) => one.id === example)?.name;
          return (
            <li key={request} className={styles.pin}>
              <span className="mono">
                {endpoint ? `${endpoint.method} ${endpoint.path}` : t('Request đã bị xóa')}
              </span>
              <span>{name ?? t('Ví dụ đã bị xóa')}</span>
              <IconButton
                label={t('Bỏ ghim')}
                icon={Trash2}
                size="sm"
                onClick={() => {
                  const { [request]: _, ...others } = scenario.pins;
                  onChange(others);
                }}
              />
            </li>
          );
        })}
      </ul>
    </section>
  );
}

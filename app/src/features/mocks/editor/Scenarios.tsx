import { Pencil, Play, Plus, Star, Trash2 } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { useRevealWithin } from '@/editor/place';
import type { MockDoc, MockEndpoints, MockScenario } from '@/engine/api';
import { undoable } from '@/features/parts/undo';
import { t } from '@/i18n';
import { editDoc } from '@/state/docs';
import { Button, IconButton } from '@/ui/Button';
import { ask } from '@/ui/dialogs';
import { Badge } from '@/ui/Labels';
import { scenarioFile } from '../code/files';
import { activeScenario, nameHint, needsLetter, scenarioName } from '../scenarios';
import { renameScenario, showCode, useRunningMock, useScenario } from '../state';
import { Faults } from './Faults';
import { Pins } from './Pins';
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
  useRevealWithin('/scenarios', (rest) =>
    choose(doc.scenarios[Number.parseInt(rest, 10)]?.name ?? null),
  );
  // Three of the buttons go away once pressed, and the keyboard would go with them.
  const pressed = useRef<HTMLElement | null>(null);
  const current = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (!pressed.current || pressed.current.isConnected) return;
    pressed.current = null;
    if (document.activeElement === document.body) current.current?.focus();
  });
  const setAll = (scenarios: MockScenario[]) => editDoc<'mock'>(id, { scenarios });
  const change = (some: Partial<MockScenario>) =>
    setAll(doc.scenarios.map((one) => (one.name === shown?.name ? { ...one, ...some } : one)));
  const rename = async (from: string) => {
    const isTaken = (typed: string) =>
      doc.scenarios.some((one) => one.name !== from && one.name === scenarioName(typed));
    const typed = await ask({
      title: t('Đổi tên kịch bản'),
      label: t('Tên kịch bản'),
      initial: from,
      submitLabel: t('Đổi tên'),
      check: (value) => needsLetter(value) ?? (isTaken(value) ? t('Đã có kịch bản tên này') : null),
      hint: (value) => nameHint(value, doc.answers === 'code' ? scenarioFile : undefined),
    });
    const to = typed === null ? from : scenarioName(typed);
    if (to === from) return;
    if (await renameScenario(id, from, to)) choose(to);
  };
  const add = async () => {
    const typed = await ask({
      title: t('Kịch bản mới'),
      label: t('Tên kịch bản'),
      submitLabel: t('Thêm'),
      check: needsLetter,
      hint: (value) => nameHint(value, doc.answers === 'code' ? scenarioFile : undefined),
    });
    if (typed === null) return;
    const name = freeName(doc, scenarioName(typed));
    // Mock code: kịch bản mới là một file mới, bắt đầu từ code đang xem.
    const code = doc.answers === 'code' ? { code: shown?.code ?? '' } : {};
    setAll([...doc.scenarios, { name, default: false, pins: {}, faults: { only: [] }, ...code }]);
    choose(name);
  };
  const remove = (name: string) => {
    const before = doc.scenarios;
    const left = before.filter((one) => one.name !== name);
    if (!left.some((one) => one.default) && left[0]) left[0] = { ...left[0], default: true };
    setAll(left);
    // Chỉ trả lại kịch bản này, kẻo mất những gì sửa trong lúc lời báo còn hiện.
    const at = before.findIndex((one) => one.name === name);
    const gone = before[at];
    undoable(t('Đã xóa kịch bản "{name}"', { name }), () =>
      editDoc<'mock'>(id, ({ scenarios }) => {
        if (!gone || scenarios.some((one) => one.name === name)) return {};
        const others = gone.default
          ? scenarios.map((one) => ({ ...one, default: false }))
          : scenarios;
        return { scenarios: others.toSpliced(at, 0, gone) };
      }),
    );
  };
  return (
    <div className={styles.layout}>
      <div className={styles.side}>
        <ul aria-label={t('Kịch bản§nhiều')}>
          {doc.scenarios.map((one) => (
            <li key={one.name}>
              <button
                type="button"
                ref={one.name === shown?.name ? current : undefined}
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
            <h3 className={styles.title} title={shown.name}>
              {shown.name}
            </h3>
            {/* First in the row, so nothing slides under the pointer when it goes away. */}
            {!shown.default && (
              <Button
                size="sm"
                icon={Star}
                onClick={(event) => {
                  pressed.current = event.currentTarget;
                  setAll(
                    doc.scenarios.map((one) => ({ ...one, default: one.name === shown.name })),
                  );
                }}
              >
                {t('Đặt làm mặc định')}
              </Button>
            )}
            {doc.answers === 'code' && (
              <Button size="sm" onClick={() => showCode(id, scenarioFile(shown.name))}>
                {t('Mở code')}
              </Button>
            )}
            {running && shown.name !== running.scenario && (
              <Button
                size="sm"
                icon={Play}
                onClick={(event) => {
                  pressed.current = event.currentTarget;
                  void useScenario(id, shown.name);
                }}
              >
                {t('Dùng ngay')}
              </Button>
            )}
            <IconButton
              label={t('Đổi tên kịch bản')}
              icon={Pencil}
              size="sm"
              onClick={() => void rename(shown.name)}
            />
            {doc.scenarios.length > 1 && (
              <IconButton
                label={t('Xóa kịch bản')}
                icon={Trash2}
                size="sm"
                onClick={(event) => {
                  pressed.current = event.currentTarget;
                  remove(shown.name);
                }}
              />
            )}
          </div>
          <Faults
            place={`/scenarios/${doc.scenarios.indexOf(shown)}/faults`}
            faults={shown.faults}
            onChange={(faults) => change({ faults })}
          />
          {doc.answers !== 'code' && (
            <Pins scenario={shown} found={found} onChange={(pins) => change({ pins })} />
          )}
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

import {
  ArrowDown,
  ArrowLeftRight,
  ArrowUp,
  CircleCheck,
  Columns2,
  GitCompare,
  RotateCw,
  Rows2,
} from 'lucide-react';
import { useEffect, useMemo, useRef, useState } from 'react';
import type { CompareHandle, CompareLayout } from '@/editor/CompareView';
import type { ComparedAnswers, CompareRules, CompareSide } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { openDoc, useDocs } from '@/state/docs';
import { shownName } from '@/state/drafts';
import { equal } from '@/state/equal';
import { useMemory } from '@/state/memory';
import { sendRequest, useSends } from '@/state/send';
import type { TabData } from '@/state/tabs';
import { Button, IconButton } from '@/ui/Button';
import { Banner, EmptyState } from '@/ui/Notice';
import { SectionTabs } from '@/ui/SectionTabs';
import { Segmented } from '@/ui/Toggle';
import { attempt } from '../../parts/items';
import { useLoaded, useRefreshed } from '../../parts/useLoaded';
import { Waiting } from '../../parts/Waiting';
import { BodyView } from './BodyView';
import styles from './compare.module.css';
import { DifferenceList } from './DifferenceList';
import { type Difference, differencesOf } from './differences';
import { HeadersView } from './HeadersView';
import { RulesPopover } from './RulesPopover';
import { changeRules, NO_RULES, type RulesChange, withIgnored } from './rules';
import { SidePicker } from './SidePicker';
import { ANY, suggestChoices, TYPING, useChoices, useSide } from './sides';

const MOST_SENDS = 30;

/** So hai response: hai lần gửi, một lần gửi với một ví dụ, hoặc hai ví dụ. */
export function CompareTab({ tab }: { tab: TabData }) {
  const { id } = tab;
  const [choices, choose] = useChoices(id);
  const isOpen = useDocs(({ docs }) => docs[id] !== undefined);
  const report = useSends(({ reports }) => reports[id]?.id ?? '');
  const { value: sends } = useLoaded(id === ANY ? null : `${id} ${report}`, () =>
    call('history.list', { item: id, limit: MOST_SENDS }),
  );
  useEffect(() => {
    if (id !== ANY) void openDoc(id);
  }, [id]);
  useEffect(() => {
    // Người dùng mở khung từ một phía, phía còn lại thì chọn giúp thứ hợp lý nhất.
    if (!sends || !isOpen || (choices.left && choices.right)) return;
    const next = suggestChoices(id, sends, choices);
    if (!equal(next, choices)) choose(next);
  }, [id, sends, isOpen, choices, choose]);
  const left = useSide(tab, choices.left, choices.right);
  const right = useSide(tab, choices.right, choices.left);
  const holder = left.example ?? right.example;
  const [own, setOwn] = useMemory<CompareRules>(`compare rules ${id}`, NO_RULES);
  const rules = holder?.rules ?? own;
  const isReady = left.side !== null && right.side !== null;
  const [round, setRound] = useState(0);
  const key = isReady ? JSON.stringify([left.key, right.key, rules, round]) : null;
  const isEditing = useDocs(({ docs }) => docs[id]?.dirty ?? false);
  const compare = async () => ({
    answers: await call('example.compare', {
      left: left.side as CompareSide,
      right: right.side as CompareSide,
      rules,
      texts: true,
    }),
    // Tên đi cùng kết quả, vì kết quả cũ còn hiện trong lúc so hai bên khác.
    titles: [left.title, right.title] as [string, string],
  });
  const { value, problem, isSlow } = useRefreshed(key, compare, isEditing ? TYPING : 0);
  const change = (next: RulesChange, title = t('Đã đổi cách so')) => {
    if (holder) void changeRules(holder, next, title);
    else setOwn(next);
  };
  const picker = { tab, choices, sends: sends ?? [] };
  return (
    <div className={styles.tab}>
      <header className={styles.head}>
        <SidePicker
          {...picker}
          label={t('Bên trái')}
          title={left.title}
          choice={choices.left}
          onChange={(next) => choose({ ...choices, left: next })}
        />
        <IconButton
          label={t('Đổi chỗ hai bên')}
          icon={ArrowLeftRight}
          size="sm"
          onClick={() => choose({ left: choices.right, right: choices.left })}
        />
        <SidePicker
          {...picker}
          label={t('Bên phải')}
          title={right.title}
          choice={choices.right}
          onChange={(next) => choose({ ...choices, right: next })}
        />
        <span className={styles.gap} />
        <Resend id={id} />
        <RulesPopover
          rules={rules}
          holder={holder?.name ?? null}
          unread={value?.answers.unread ?? []}
          onChange={change}
        />
      </header>
      {problem && (
        <Banner
          kind="error"
          actions={
            <Button size="sm" icon={RotateCw} onClick={() => setRound(round + 1)}>
              {t('Thử lại')}
            </Button>
          }
        >
          <span className="selectable">{t('Chưa so được: {problem}', { problem })}</span>
        </Banner>
      )}
      {!isReady && (
        <NotReady
          id={id}
          hasSides={Boolean(choices.left && choices.right)}
          isGone={Boolean(left.isGone || right.isGone)}
        />
      )}
      {isReady && !value && !problem && <Waiting />}
      {isReady && value && (
        <Result
          {...value}
          isBusy={isSlow}
          onIgnore={(place) =>
            change((now) => withIgnored(now, place), t('Từ giờ bỏ qua {place}', { place }))
          }
        />
      )}
    </div>
  );
}

interface NotReadyProps {
  id: string;
  hasSides: boolean;
  /** Ví dụ được chọn đã bị xóa, gửi lại request cũng không có nó. */
  isGone: boolean;
}

function NotReady({ id, hasSides, isGone }: NotReadyProps) {
  if (isGone) {
    return (
      <EmptyState icon={GitCompare} title={t('Ví dụ đem so không còn nữa')}>
        {t('Có thể nó vừa bị xóa. Chọn một response khác ở ô phía trên.')}
      </EmptyState>
    );
  }
  return (
    <EmptyState
      icon={GitCompare}
      title={hasSides ? t('Một bên chưa có response') : t('Chọn hai response để so')}
      actions={id === ANY ? undefined : <Resend id={id} isBig />}
    >
      {hasSides
        ? t('Gửi request, hoặc chọn một lần gửi trước đó ở ô phía trên.')
        : t('Mỗi bên là response đang xem, một lần gửi trước đó, hoặc một ví dụ.')}
    </EmptyState>
  );
}

/** Gửi ngay từ khung so, để vừa sửa server vừa nhìn chỗ khác nhau ít dần. */
function Resend({ id, isBig = false }: { id: string; isBig?: boolean }) {
  const isSending = useSends(({ sending }) => id in sending);
  const canSend = useDocs(({ docs }) => docs[id]?.doc.kind === 'request');
  if (!canSend) return null;
  return (
    <Button
      size={isBig ? 'md' : 'sm'}
      variant={isBig ? 'default' : 'ghost'}
      icon={RotateCw}
      busy={isSending}
      aria-label={t('Gửi request')}
      title={t('Gửi request')}
      onClick={() => void attempt(t('Chưa gửi được'), () => sendRequest(id))}
    >
      <span className={isBig ? undefined : styles.words}>{t('Gửi request')}</span>
    </Button>
  );
}

interface ResultProps {
  answers: ComparedAnswers;
  titles: [left: string, right: string];
  /** Đang so lại, những gì hiện ra là của lần so trước. */
  isBusy: boolean;
  onIgnore: (place: string) => void;
}

function Result({ answers, titles: [left, right], isBusy, onIgnore }: ResultProps) {
  const [layout, setLayout] = useMemory<CompareLayout>('compare layout', 'columns', 'app');
  const [section, setSection] = useState('body');
  const [wanted, setWanted] = useState<{ name: string } | null>(null);
  const view = useRef<CompareHandle | null>(null);
  const list = useMemo(() => differencesOf(answers), [answers]);
  const { texts, headers, masked, bodyCount } = answers;
  const sides = useMemo(
    () =>
      texts && {
        left: { title: left, text: texts.left, skipped: texts.leftSkipped },
        right: { title: right, text: texts.right, skipped: texts.rightSkipped },
      },
    [texts, left, right],
  );
  const open = ({ target }: Difference) => {
    if (target.type === 'status') return;
    if (target.type === 'header') {
      setSection('headers');
      setWanted({ name: target.name });
      return;
    }
    setSection('body');
    // Khung body có thể đang nằm sau mục khác, phải đợi nó hiện ra.
    requestAnimationFrame(() => view.current?.goTo(target.left, target.right));
  };
  const canStep = section === 'body' && sides !== null && bodyCount > 0;
  return (
    <div className={styles.result} aria-busy={isBusy}>
      <aside className={styles.side}>
        <Verdict answers={answers} />
        {masked && (
          <p className={styles.note}>
            {t('Có chỗ bị che thành ****, nên không biết hai bên có khác nhau ở đó không.')}
          </p>
        )}
        {list.length > 0 && (
          <DifferenceList list={list} count={answers.count} onOpen={open} onIgnore={onIgnore} />
        )}
      </aside>
      <div className={styles.main}>
        <SectionTabs
          label={t('Phần đem so')}
          value={section}
          onChange={setSection}
          sections={[
            { id: 'body', label: t('Body'), count: bodyCount },
            {
              id: 'headers',
              label: t('Headers'),
              count: headers.filter(({ ignored }) => !ignored).length,
            },
          ]}
          trailing={
            section === 'body' &&
            sides && (
              <>
                <IconButton
                  label={t('Tới chỗ khác trước đó')}
                  icon={ArrowUp}
                  size="sm"
                  disabled={!canStep}
                  onClick={() => view.current?.step(-1)}
                />
                <IconButton
                  label={t('Tới chỗ khác kế tiếp')}
                  icon={ArrowDown}
                  size="sm"
                  disabled={!canStep}
                  onClick={() => view.current?.step(1)}
                />
                <Segmented
                  label={t('Cách đặt hai bản')}
                  value={layout}
                  options={[
                    { value: 'columns', label: t('Hai cột'), icon: Columns2, hideLabel: true },
                    { value: 'lines', label: t('Một cột'), icon: Rows2, hideLabel: true },
                  ]}
                  onChange={setLayout}
                />
              </>
            )
          }
        />
        <div className={styles.content}>
          {section === 'body' ? (
            <BodyView answers={answers} sides={sides} layout={layout} ref={view} />
          ) : (
            <HeadersView titles={[left, right]} headers={headers} wanted={wanted} />
          )}
        </div>
      </div>
    </div>
  );
}

function Verdict({ answers: { count, form } }: { answers: ComparedAnswers }) {
  if (count) {
    return (
      <div role="status">
        <h3 className={styles.verdict}>{t('Khác nhau {count} chỗ', { count })}</h3>
      </div>
    );
  }
  const isWhole = form !== 'missing' && form !== 'cut';
  return (
    <div role="status">
      <h3 className={styles.verdict} data-same={isWhole || undefined}>
        {isWhole && <CircleCheck size={15} aria-hidden />}
        {isWhole ? t('Hai bên giống nhau') : t('Mã và header giống nhau')}
      </h3>
    </div>
  );
}

export function CompareLabel({ tab }: { tab: TabData }) {
  useDocs(({ docs }) => docs[tab.id]);
  return (
    <>
      <GitCompare size={14} aria-hidden />
      <span className={styles.label}>{compareName(tab)}</span>
    </>
  );
}

export function compareName({ id }: TabData): string {
  const open = useDocs.getState().docs[id];
  return open ? t('So: {name}', { name: shownName(open) }) : t('So hai response');
}

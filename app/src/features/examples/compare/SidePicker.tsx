import type { HistoryEntry } from '@/engine/api';
import { t } from '@/i18n';
import { useDoc } from '@/state/docs';
import { useSends } from '@/state/send';
import type { TabData } from '@/state/tabs';
import { namedOr } from '@/ui/ItemName';
import { type OptionGroup, SearchSelect } from '@/ui/SearchSelect';
import { useToday } from '../../parts/days';
import { useShown } from '../show';
import styles from './compare.module.css';
import { ANY, type Choice, type Choices, choiceKey, sentOf, sentTitle } from './sides';

interface Props {
  tab: TabData;
  label: string;
  title: string;
  choice: Choice | null;
  choices: Choices;
  sends: HistoryEntry[];
  onChange: (choice: Choice) => void;
}

/** Chọn một bên: response đang xem, một lần gửi trước đó, hoặc một ví dụ. */
export function SidePicker({ tab, label, title, choice, choices, sends, onChange }: Props) {
  const now = useToday();
  const examples = useDoc<'request'>(tab.id)?.examples ?? [];
  const report = useSends(({ reports }) => reports[tab.id]);
  const isPreview = useShown(tab.id) !== null;
  const hasReport = Boolean(report?.response) && !isPreview;
  // Lần gửi đã chọn có thể cũ hơn những lần đang liệt kê.
  const chosen = [choices.left, choices.right].flatMap((one) =>
    one?.type === 'sent' ? [one.sent] : [],
  );
  const listed = [...sends.filter(({ status }) => status !== null).map(sentOf), ...chosen];
  const sent = [...new Map(listed.map((one) => [one.id, one])).values()].toSorted(
    (a, b) => b.at - a.at,
  );
  const naming = { isNamed: tab.id === ANY, among: sent };
  const options = new Map<string, Choice>();
  const option = (one: Choice, text: string) => {
    options.set(choiceKey(one), one);
    return { value: choiceKey(one), label: text };
  };
  const groups: OptionGroup<string>[] = [
    {
      label: t('Trong khung response'),
      options: hasReport ? [option({ type: 'shown' }, t('Response đang xem'))] : [],
    },
    {
      label: t('Ví dụ'),
      options: examples.map(({ id, name, baseline }) =>
        option(
          { type: 'example', id },
          baseline ? t('{name} (mốc)', { name: namedOr(name) }) : namedOr(name),
        ),
      ),
    },
    {
      label: t('Các lần gửi'),
      options: sent
        .filter((one) => !hasReport || one.id !== report?.history || chosen.includes(one))
        .map((one) => option({ type: 'sent', sent: one }, sentTitle(one, now, naming))),
    },
  ].filter((group) => group.options.length > 0);
  return (
    <SearchSelect
      label={label}
      search={t('Tìm ví dụ hoặc lần gửi')}
      nothing={t('Không thấy cái nào khớp')}
      value={choice ? choiceKey(choice) : ''}
      groups={groups}
      display={title || t('Chọn một response')}
      className={styles.picker}
      onChange={(key) => {
        const next = options.get(key);
        if (next) onChange(next);
      }}
    />
  );
}

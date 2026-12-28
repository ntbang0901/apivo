import { useEffect } from 'react';
import type { CompareSide, ExampleDoc, HistoryEntry, SendReport } from '@/engine/api';
import { t } from '@/i18n';
import { docOf } from '@/state/docs';
import { examplesIn, openOwner, ownerOf, useExample } from '@/state/examples';
import { remember, useMemory } from '@/state/memory';
import { useSends } from '@/state/send';
import { openTab, type TabData } from '@/state/tabs';
import { useTree } from '@/state/tree';
import { namedOr } from '@/ui/ItemName';
import { momentOf, secondOf, useToday } from '../../parts/days';
import { showStatus } from '../reasons';
import { shownExample, useShown } from '../show';

export const COMPARE = 'compare';
/** Đang sửa dở một ví dụ thì đợi ngừng gõ chừng này ms rồi mới so lại. */
export const TYPING = 400;
/** Tab so hai lần gửi của hai request khác nhau, không thuộc request nào. */
export const ANY = 'history';

export type Sent = Pick<HistoryEntry, 'id' | 'at' | 'status' | 'name'>;

/** Một bên của khung so. */
export type Choice =
  { type: 'shown' } | { type: 'sent'; sent: Sent } | { type: 'example'; id: string };

export interface Choices {
  left: Choice | null;
  right: Choice | null;
}

const EMPTY: Choices = { left: null, right: null };
const keyOf = (id: string) => `compare ${id}`;

export const useChoices = (id: string) => useMemory<Choices>(keyOf(id), EMPTY);

export const choiceKey = (choice: Choice): string => {
  if (choice.type === 'sent') return `sent ${choice.sent.id}`;
  return choice.type === 'example' ? `example ${choice.id}` : 'shown';
};

/** Mở khung so của một request. Mở lại thì đổi hai bên ngay trong khung cũ. */
export function openCompare(id: string, choices: Choices): void {
  remember(keyOf(id), choices);
  openTab({ type: COMPARE, id });
}

/** Kết quả đang hiện ở khung response, không tính ví dụ được hiện ra để xem trước. */
const reportOf = (id: string): SendReport | null => {
  const report = useSends.getState().reports[id];
  return report?.response && !shownExample(id) ? report : null;
};

/** Hai bên hợp lý nhất khi người dùng chưa chọn gì: thứ làm chuẩn ở bên trái, thứ mới ở bên phải. */
export function suggestChoices(id: string, sends: HistoryEntry[], given: Choices = EMPTY): Choices {
  const examples = examplesIn(docOf(id));
  const report = reportOf(id);
  const baseline = examples.find((one) => one.baseline);
  const others = sends.filter((send) => send.id !== report?.history && send.status !== null);
  const list: Choice[] = [
    ...(baseline ? [{ type: 'example' as const, id: baseline.id }] : []),
    ...others.slice(0, 1).map((sent) => ({ type: 'sent' as const, sent: sentOf(sent) })),
    ...examples.map((one) => ({ type: 'example' as const, id: one.id })),
  ];
  const free = (taken: Choice | null) =>
    list.find((one) => !taken || choiceKey(one) !== choiceKey(taken)) ?? null;
  const right = given.right ?? (report ? { type: 'shown' as const } : null) ?? free(given.left);
  return { left: given.left ?? free(right), right };
}

export const sentOf = ({ id, at, status, name }: Sent): Sent => ({ id, at, status, name });

const tokens = new WeakMap<object, number>();
let nextToken = 0;

/** Số riêng của mỗi bản, thay cho việc so nội dung có thể dài hàng MB. */
export function tokenOf(value: object): number {
  const token = tokens.get(value) ?? nextToken++;
  tokens.set(value, token);
  return token;
}

export interface Loadable {
  /** `null` khi bên này chưa có gì để so. */
  side: CompareSide | null;
  title: string;
  /** Đổi khi nội dung của bên này đổi. */
  key: string;
  example: ExampleDoc | null;
  /** Ví dụ được chọn không còn request nào giữ. */
  isGone?: boolean;
}

/** `other` là bên kia, để hai lần gửi sát nhau không mang cùng một tên. */
export function useSide(tab: TabData, choice: Choice | null, other: Choice | null): Loadable {
  const example = useExample(choice?.type === 'example' ? choice.id : '')?.example ?? null;
  const report = useSends(({ reports }) => reports[tab.id]);
  const isPreview = useShown(tab.id) !== null;
  const now = useToday();
  const wanted = choice?.type === 'example' ? choice.id : null;
  const isGone = useTree(() => wanted !== null && ownerOf(wanted) === null);
  useEffect(() => {
    if (choice?.type === 'example') void openOwner(choice.id);
  }, [choice]);
  const nothing: Loadable = { side: null, title: '', key: '', example: null };
  if (!choice) return nothing;
  if (choice.type === 'example') {
    if (!example)
      return { ...nothing, isGone, title: isGone ? t('Deleted example') : t('Examples') };
    return {
      side: { type: 'example', example },
      title: t('Example “{name}”', { name: namedOr(example.name) }),
      key: `example ${tokenOf(example)}`,
      example,
    };
  }
  if (choice.type === 'sent') {
    const { id } = choice.sent;
    return {
      side: { type: 'history', id },
      title: sentTitle(choice.sent, now, {
        isNamed: tab.id === ANY,
        among: other?.type === 'sent' ? [other.sent] : [],
      }),
      key: `sent ${id}`,
      example: null,
    };
  }
  const title = t('Response on screen');
  if (!report?.response || isPreview) return { ...nothing, title };
  const { id, response } = report;
  return { side: { type: 'report', id, response }, title, key: `report ${id}`, example: null };
}

interface Naming {
  /** Kèm tên request, khi các lần gửi không cùng một request. */
  isNamed: boolean;
  /** Những lần gửi được kể ra cùng chỗ. */
  among: Sent[];
}

export function sentTitle(sent: Sent, now: number, { isNamed, among }: Naming): string {
  const { id, at, status, name } = sent;
  const second = (time: number) => Math.floor(time / 1000);
  const hasTwin = among.some((one) => one.id !== id && second(one.at) === second(at));
  const when = t('Sent {moment}', { moment: momentOf(at, now, secondOf(at, hasTwin)) });
  const parts = [isNamed && name, when, status !== null && showStatus({ status, reason: '' })];
  return parts.filter(Boolean).join(' · ');
}

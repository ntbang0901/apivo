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
/** While an example is half edited, wait this many ms after typing before comparing again. */
export const TYPING = 400;
/** A tab comparing sends of two different requests belongs to no request. */
export const ANY = 'history';

export type Sent = Pick<HistoryEntry, 'id' | 'at' | 'status' | 'name'>;

/** One side of the comparison. */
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

/** Opens a request's comparison pane. Opening again changes the sides in the existing pane. */
export function openCompare(id: string, choices: Choices): void {
  remember(keyOf(id), choices);
  openTab({ type: COMPARE, id });
}

/** The result shown in the response pane, not counting an example shown as a preview. */
const reportOf = (id: string): SendReport | null => {
  const report = useSends.getState().reports[id];
  return report?.response && !shownExample(id) ? report : null;
};

/**
 * The most sensible sides when the user has chosen nothing: the reference on the left, the new one on the
 * right.
 */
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

/** A number of its own per version, instead of comparing content that may be many MB. */
export function tokenOf(value: object): number {
  const token = tokens.get(value) ?? nextToken++;
  tokens.set(value, token);
  return token;
}

export interface Loadable {
  /** `null` when this side has nothing to compare yet. */
  side: CompareSide | null;
  title: string;
  /** Changes when this side's content changes. */
  key: string;
  example: ExampleDoc | null;
  /** The chosen example is held by no request any more. */
  isGone?: boolean;
}

/** `other` is the other side, so two sends close together do not get the same name. */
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
      return { ...nothing, isGone, title: isGone ? t('Deleted example') : t('Example') };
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
  /** Includes the request name when the sends are not of one request. */
  isNamed: boolean;
  /** The sends listed in the same place. */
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

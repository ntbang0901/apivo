import type { MadeMock, MakeFrom, MockMode } from '@/engine/api';
import { call } from '@/engine/client';
import { dayAround } from '@/features/parts/days';
import { attempt } from '@/features/parts/items';
import { t } from '@/i18n';
import { openItem } from '@/state/tabs';
import { nodeOf, reloadTree, useTree } from '@/state/tree';
import { activeEnvironment } from '@/state/variables';
import { toast } from '@/ui/toast';
import { showSection, startMock } from './state';

/** A mock built from data copies its first rows into the code file, so say so before creating it. */
export const copiesData = (): string =>
  t(
    'Các dòng đầu được chép vào file .js của mock, file đó đi vào Git và được đồng bộ cùng workspace. Đừng dùng dữ liệu thật của người khác.',
  );

/**
 * Builds a mock and opens its page, already running: one click from a collection to a URL to call.
 * `open: false` keeps the user where they are, for example while configuring a run.
 */
export async function makeMock(
  from: MakeFrom,
  { open = true, code }: { open?: boolean; code?: { mode: MockMode; sync: boolean } } = {},
): Promise<MadeMock | null> {
  const environment = activeEnvironment() ?? undefined;
  const made = await attempt(t('Chưa dựng được mock'), () =>
    call('mock.make', {
      from,
      ...(environment ? { environment } : {}),
      ...(code ? { code: code.mode, sync: code.sync } : {}),
    }),
  );
  if (!made) return null;
  await reloadTree();
  for (const warning of made.warnings) toast(warning, { kind: 'warn', timeout: 8_000 });
  if (!open) return made;
  showSection(made.mock, from.type === 'blank' ? 'code' : 'addresses');
  openItem(made.mock);
  await startMock(made.mock);
  return made;
}

const PAGE = 200;

/** ID của mọi lần gửi cùng ngày với lúc này, đọc từng trang cho tới khi qua hết ngày đó. */
export async function sendsOfDay(at: number): Promise<number[]> {
  const [from, to] = dayAround(at);
  const ids: number[] = [];
  let before: number | undefined;
  for (;;) {
    const page = await call('history.list', {
      limit: PAGE,
      ...(before === undefined ? {} : { before }),
    });
    ids.push(...page.filter((one) => one.at >= from && one.at < to).map(({ id }) => id));
    const last = page.at(-1);
    if (!last || page.length < PAGE || last.at < from) return ids;
    before = last.id;
  }
}

export async function makeFromDay(at: number): Promise<void> {
  const ids = await attempt(t('Chưa đọc được lịch sử'), () => sendsOfDay(at));
  if (ids) await makeMock({ type: 'sends', ids });
}

/** Những mock đang dùng ví dụ của collection này. */
export function mocksOf(collection: string): string[] {
  const { mocks, nodes } = useTree.getState();
  return mocks.filter((id) => nodes[id]?.mock?.collection === collection && nodeOf(id));
}

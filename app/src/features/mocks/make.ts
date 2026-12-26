import type { MadeMock, MakeFrom } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { t } from '@/i18n';
import { openItem } from '@/state/tabs';
import { nodeOf, reloadTree, useTree } from '@/state/tree';
import { activeEnvironment } from '@/state/variables';
import { showSection, startMock } from './state';

/**
 * Dựng mock rồi mở trang của nó, đã chạy sẵn: từ collection tới URL gọi được là một lần bấm.
 * `open: false` để người dùng ở lại chỗ đang làm, ví dụ đang cấu hình một lần chạy.
 */
export async function makeMock(from: MakeFrom, { open = true } = {}): Promise<MadeMock | null> {
  const environment = activeEnvironment() ?? undefined;
  const made = await attempt(t('Chưa dựng được mock'), () =>
    call('mock.make', { from, ...(environment ? { environment } : {}) }),
  );
  if (!made) return null;
  await reloadTree();
  if (!open) return made;
  showSection(made.mock, 'addresses');
  openItem(made.mock);
  await startMock(made.mock);
  return made;
}

/** Những mock đang dùng ví dụ của collection này. */
export function mocksOf(collection: string): string[] {
  const { mocks, nodes } = useTree.getState();
  return mocks.filter((id) => nodes[id]?.mock?.collection === collection && nodeOf(id));
}

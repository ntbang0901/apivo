import { beforeEach, expect, it, vi } from 'vitest';
import { fakeEngine } from '../../tests/engine';
import { moveTo } from '../../tests/workspaces';
import type { Item } from '../../tests/world';
import { fillMemory, recall, remember } from './memory';
import { bringBack, carried, describeScratch } from './scratch';

const dataset = (id: string): Item => ({
  id,
  doc: { kind: 'dataset', name: id, description: '', sources: [], views: [] },
});

/** Sang workspace khác, nơi trí nhớ giao diện là của riêng nó. */
function go(id: string, items: Item[], memory: Record<string, string> = {}): void {
  moveTo(id, items);
  fillMemory({ app: {}, workspace: memory }, id);
}

vi.mock('./tabStore', async (original) => ({
  ...(await original<typeof import('./tabStore')>()),
  whenTabsReady: () => Promise.resolve(),
}));

beforeEach(() => {
  fakeEngine();
  localStorage.clear();
  sessionStorage.clear();
});

it('câu SQL gõ dở đi theo dataset, thứ ở lại thì không', async () => {
  go('nhap', [dataset('khach'), dataset('o-lai')]);
  remember('dataset sql khach', 'SELECT 1');
  remember('dataset sql o-lai', 'SELECT 2');
  remember('sidebar', 'datasets');
  const here = carried();

  go('nhan', [dataset('khach')]);
  const shown = await bringBack(here);

  expect(shown.notes).toEqual({ 'dataset sql khach': 'SELECT 1' });
  expect(recall('dataset sql khach', '')).toBe('SELECT 1');
  expect(recall('dataset sql o-lai', null)).toBeNull();
  expect(recall('sidebar', null)).toBeNull();
});

it('nơi nhận đã có chữ gõ dở cho cùng dataset thì giữ, trừ lúc đưa bản mới nhất về', async () => {
  go('nhap', [dataset('khach')]);
  remember('dataset sql khach', 'của nháp');
  const here = carried();
  go('nhan', [dataset('khach')], { 'dataset sql khach': 'của nơi nhận' });

  expect((await bringBack(here)).notes).toEqual({});
  expect(recall('dataset sql khach', '')).toBe('của nơi nhận');
  await bringBack(here, true);
  expect(recall('dataset sql khach', '')).toBe('của nháp');
});

it('kể cả mock, dataset và mẫu header khi nói trong khu nháp có gì', () => {
  const contents = { path: '/nhap', collections: 0, requests: 0, environments: 0, datasets: 2 };
  const rest = { mocks: 1, headerPresets: 1, sends: 0, drafts: 0, something: true };
  expect(describeScratch({ ...contents, ...rest })).toBe('1 mock, 2 datasets, 1 header preset');
});

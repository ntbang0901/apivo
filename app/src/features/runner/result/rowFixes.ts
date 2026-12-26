import type { Compose, RunRow, SendReport } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { contributions, type FixStep, type RowRedo } from '@/shell/registry';
import { showSection } from '@/state/sections';
import { nodeOf } from '@/state/tree';
import type { Loaded } from '../runs';
import { canRunAgain, runAgain } from '../start';
import { openRequest } from './rowActions';

/** Những cách sửa ngay được cho một dòng lỗi. Sửa xong thì chạy lại đúng dòng đó. */
export function rowFixes(tab: string, loaded: Loaded, row: RunRow, report: SendReport): FixStep[] {
  const id = loaded.items[row.item]?.id;
  if (!id || !nodeOf(id) || !canRunAgain(loaded)) return [];
  const redo: RowRedo = {
    run: () => runAgain(tab, loaded, [row]),
    compose: () => composeOf(id, loaded.entry.environment),
  };
  const fromFeatures = contributions('sendFixes').flatMap(
    ({ rowSteps }) => rowSteps?.(report, redo) ?? [],
  );
  return [...fromFeatures, ...ownFixes(loaded, row, report, redo, id)];
}

function ownFixes(
  { items }: Loaded,
  row: RunRow,
  { error }: SendReport,
  { run }: RowRedo,
  id: string,
): FixStep[] {
  // Chạy lại là đi qua đúng các bước hỏi trước khi chạy.
  if (error?.kind === 'unanswered') {
    const label = t('Trả lời rồi chạy lại dòng này');
    return [{ label, primary: true, run: () => void run() }];
  }
  if (error?.kind === 'loginNeeded' || error?.kind === 'token') {
    const show = () => {
      openRequest(items, row);
      showSection('request', id, 'auth');
    };
    return [{ label: t('Mở Xác thực'), run: show }];
  }
  return [];
}

async function composeOf(id: string, environment: string | null): Promise<Compose> {
  const { doc } = await call('item.read', { id });
  if (doc.kind !== 'request') throw new Error('not a request');
  const { kind: _, ...request } = doc;
  return { doc: request, item: id, ...(environment ? { environment } : {}) };
}

import type { RunConfig, RunPick, RunRow } from '@/engine/api';
import { call, whileHere } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { saveFirst } from '@/features/parts/saveFirst';
import { t } from '@/i18n';
import { passGates } from '@/state/gates';
import { openTab } from '@/state/tabs';
import { nodeOf, outermost, pathTo } from '@/state/tree';
import { activeEnvironment } from '@/state/variables';
import { aimAt, resultList } from './aim';
import type { Loaded } from './runs';
import { changeTab, openSetup, stateOf, TYPE, wayOf } from './tab';

interface Start {
  targets: string[];
  config: RunConfig;
  /** Chỉ những chỗ này. Thiếu là chạy hết. */
  only?: RunPick[];
  /** Thiếu là theo `config`, `null` là không dùng cái nào. */
  environment?: string | null;
}

/** Môi trường sẽ thật sự được dùng, `null` là không dùng cái nào. */
export const environmentOf = ({ environment }: RunConfig): string | null =>
  environment === null ? activeEnvironment() : environment || null;

let starting: Promise<unknown> = Promise.resolve();

/** Lần chạy rất ngắn có thể báo xong trước khi tab kịp biết mình đang hiện nó. */
export const whenStarted = (): Promise<unknown> => starting;

/** Những tab vừa được bảo chạy mà phần ruột chưa trả lời. */
const waiting = new Set<string>();

/** Chạy trong tab này. Kết quả hiện ngay ở đó. */
export async function startRun(tab: string, start: Start): Promise<void> {
  if (waiting.has(tab)) return;
  waiting.add(tab);
  await begin(tab, start).finally(() => waiting.delete(tab));
}

async function begin(tab: string, { targets, config, only, ...rest }: Start): Promise<void> {
  const above = targets.flatMap((id) => pathTo(id).map((node) => node.id));
  const { environment = environmentOf(config) } = rest;
  const isSaved = await saveFirst(
    outermost(targets),
    t('Collection runs use what is saved in the files.'),
    [...above, ...[environment, config.rows?.dataset].flatMap((id) => id || [])],
  );
  if (!isSaved) return;
  const params = {
    targets,
    config,
    ...(environment ? { environment } : {}),
    ...(only ? { only } : {}),
  };
  const isHere = whileHere();
  const work = attempt(t("Couldn't start the run"), async () => {
    const passed = await passGates({ run: params });
    // Người dùng có thể đã đổi ý, hoặc đã sang workspace khác trong lúc được hỏi.
    return passed && isHere() ? call('run.start', { ...params, ...passed }) : null;
  });
  starting = work.then((entry) => {
    if (!entry) return;
    changeTab(tab, { shown: entry.id, view: 'result' });
    aimAt(resultList(entry.id));
  });
  await starting;
}

/** Chạy theo những gì đang chọn trong tab. */
export async function runTab(tab: string): Promise<void> {
  const state = stateOf(tab);
  const { targets, config } = state;
  await wayOf(state)?.run(tab, { targets, config });
}

/** Bỏ qua bước cấu hình, dùng đúng những gì đã chọn lần trước. */
export function runNow(targets: string[]): Promise<void> {
  const tab = openSetup(outermost(targets));
  return runTab(tab);
}

export async function stopRun(run: number): Promise<void> {
  await attempt(t("Couldn't stop the run"), () => call('run.stop', { run }));
}

/**
 * Chạy lại một lần chạy theo đúng cách và môi trường của nó, dù cấu hình trên tab hay môi trường của
 * app đã đổi. `rows` là những dòng cần chạy lại, thiếu là chạy lại tất cả.
 */
export async function runAgain(tab: string, { entry, setup, items }: Loaded, rows?: RunRow[]) {
  const picks = rows?.flatMap(({ item, iteration }) => {
    const id = items[item]?.id;
    return id ? [{ item: id, iteration }] : [];
  });
  const only = picks ?? (setup.only.length ? setup.only : undefined);
  await startRun(tab, {
    targets: entry.targets,
    config: setup.config,
    environment: entry.environment,
    ...(only ? { only } : {}),
  });
  openTab({ type: TYPE, id: tab });
}

/** File nhập vào không nói request nào nằm ở đâu trong workspace, và thứ từng chạy có thể đã bị xóa. */
export const canRunAgain = ({ entry, items }: Loaded): boolean =>
  entry.targets.some((id) => nodeOf(id)) && items.some(({ id }) => id !== null);

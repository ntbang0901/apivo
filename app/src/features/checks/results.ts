import type { CheckDoc, SendReport, TestView } from '@/engine/api';
import { useSends } from '@/state/send';
import { nodeOf } from '@/state/tree';

/** The engine gives an unsaved request its own ID, which is not in the tree. */
const isOwn = (id: string, owner: string | null) => owner === id || !nodeOf(owner);

/** Tests produced by this request's own table, not those of the folder and collection around it. */
const ownTests = (id: string, report: SendReport): TestView[] =>
  report.tests.filter((test) => test.check && isOwn(id, test.ownerId));

/**
 * Result of the last send for each row. A row edited after that send has none. `keys` are the row keys, empty
 * until read.
 */
export function useResults(id: string, rows: CheckDoc[], keys: string[]): (TestView | undefined)[] {
  const report = useSends((state) => state.reports[id]);
  if (!report) return [];
  const waiting = ownTests(id, report);
  return rows.map((row, index) => {
    if (!row.enabled) return undefined;
    const at = waiting.findIndex((test) => test.row === keys[index]);
    return at < 0 ? undefined : waiting.splice(at, 1)[0];
  });
}

/** The last send had a response but the request's script failed midway, so the table may not have run. */
export const useStopped = (id: string): boolean =>
  useSends((state) => {
    const report = state.reports[id];
    return Boolean(
      report?.response &&
        report.scriptErrors.some(
          (problem) => problem.phase === 'afterResponse' && isOwn(id, problem.ownerId),
        ),
    );
  });

/** `2/3` rows passed on the last send, or the row count before sending. */
export function useCheckMark(id: string, count: number): string | number {
  return useSends((state) => {
    const report = state.reports[id];
    const tests = report ? ownTests(id, report).filter((test) => test.state !== 'skipped') : [];
    if (!count || !tests.length) return count;
    return `${tests.filter((test) => test.state === 'passed').length}/${tests.length}`;
  });
}

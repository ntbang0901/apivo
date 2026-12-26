import type { CheckDoc, SendReport, TestView } from '@/engine/api';
import { equal } from '@/state/equal';
import { sentRequest, useSends } from '@/state/send';
import { nodeOf } from '@/state/tree';

/** Test do bảng của chính request này sinh ra, không tính của folder và collection chứa nó. */
const ownTests = (id: string, report: SendReport): TestView[] =>
  report.tests.filter(
    // Request chưa lưu được phần ruột đặt cho một ID riêng, không có trong cây.
    (test) => test.check && (test.ownerId === id || !nodeOf(test.ownerId)),
  );

/**
 * Kết quả lần gửi cuối của từng dòng. Dòng vừa sửa sau lần gửi đó thì chưa có kết quả.
 * `titles` là tên test mà từng dòng sinh ra.
 */
export function useResults(
  id: string,
  rows: CheckDoc[],
  titles: string[],
): (TestView | undefined)[] {
  const report = useSends((state) => state.reports[id]);
  if (!report) return [];
  const sent = sentRequest(id, report)?.doc.checks;
  const waiting = ownTests(id, report);
  return rows.map((row, index) => {
    const wasSent = sent?.some((one) => equal(one, row)) ?? true;
    if (!row.enabled || !wasSent) return undefined;
    const at = waiting.findIndex((test) => test.name === titles[index]);
    return at < 0 ? undefined : waiting.splice(at, 1)[0];
  });
}

/** `2/3` dòng đạt ở lần gửi cuối, hoặc số dòng khi chưa gửi. */
export function useCheckMark(id: string, count: number): string | number {
  return useSends((state) => {
    const report = state.reports[id];
    const tests = report ? ownTests(id, report).filter((test) => test.state !== 'skipped') : [];
    if (!count || !tests.length) return count;
    return `${tests.filter((test) => test.state === 'passed').length}/${tests.length}`;
  });
}

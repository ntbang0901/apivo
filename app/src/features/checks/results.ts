import type { CheckDoc, SendReport, TestView } from '@/engine/api';
import { useSends } from '@/state/send';
import { nodeOf } from '@/state/tree';

/** Request chưa lưu được phần ruột đặt cho một ID riêng, không có trong cây. */
const isOwn = (id: string, owner: string | null) => owner === id || !nodeOf(owner);

/** Test do bảng của chính request này sinh ra, không tính của folder và collection chứa nó. */
const ownTests = (id: string, report: SendReport): TestView[] =>
  report.tests.filter((test) => test.check && isOwn(id, test.ownerId));

/**
 * Kết quả lần gửi cuối của từng dòng. Dòng vừa sửa sau lần gửi đó thì chưa có kết quả.
 * `keys` là khóa của từng dòng, trống khi chưa đọc xong.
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

/** Lần gửi cuối có response mà script của request lỗi giữa chừng, nên bảng có thể chưa được chạy. */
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

/** `2/3` dòng đạt ở lần gửi cuối, hoặc số dòng khi chưa gửi. */
export function useCheckMark(id: string, count: number): string | number {
  return useSends((state) => {
    const report = state.reports[id];
    const tests = report ? ownTests(id, report).filter((test) => test.state !== 'skipped') : [];
    if (!count || !tests.length) return count;
    return `${tests.filter((test) => test.state === 'passed').length}/${tests.length}`;
  });
}

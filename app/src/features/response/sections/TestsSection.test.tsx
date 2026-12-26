import { render, renderHook, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, test } from 'vitest';
import { blankCollection, blankRequest } from '@/state/blank';
import { docOf } from '@/state/docs';
import { recall } from '@/state/memory';
import { showReport } from '@/state/send';
import { fakeEngine } from '../../../../tests/engine';
import { sendReport, testView } from '../../../../tests/report';
import { fillWorld } from '../../../../tests/world';
import { useScriptPlace } from '../../parts/scriptPlace';
import { TestsSection, useTestMark } from './TestsSection';

beforeEach(() => {
  fakeEngine();
  const scripts = { beforeRequest: '', afterResponse: "console.log('cũ');\n\n" };
  fillWorld([
    { id: 'kho', doc: { kind: 'collection', ...blankCollection('Kho') } },
    { id: 'a', parent: 'kho', open: true, doc: { kind: 'request', ...blankRequest({ scripts }) } },
  ]);
  useScriptPlace.setState({ place: null });
});

const show = (...tests: Parameters<typeof testView>[0][]) => {
  showReport('a', sendReport({ tests: tests.map((one) => testView(one)) }));
  render(<TestsSection id="a" />);
};
const click = (role: string, name: string) => userEvent.click(screen.getByRole(role, { name }));
const names = () => screen.queryAllByRole('listitem').map((row) => row.textContent);

test('lọc theo kết quả và tìm theo tên', async () => {
  show(
    { name: 'Có giá', state: 'failed' },
    { name: 'Có tên', state: 'passed' },
    { name: 'Có ảnh', state: 'skipped' },
  );
  await click('radio', 'Hỏng 1');
  expect(names()).toEqual([expect.stringContaining('Có giá')]);
  await click('radio', 'Tất cả 3');
  await userEvent.type(screen.getByRole('searchbox'), 'co anh');
  expect(names()).toEqual([expect.stringContaining('Có ảnh')]);
  await userEvent.type(screen.getByRole('searchbox'), ' không có');
  expect(screen.getByText('Không có phép kiểm tra nào khớp')).toBeVisible();
});

test('phép hỏng để hai vế cạnh nhau, và bấm là tới đúng dòng', async () => {
  show({
    state: 'failed',
    message: 'expected 5 to equal 3',
    owner: 'Kho',
    ownerId: 'kho',
    line: 7,
  });
  expect(screen.getByText('Mong đợi').nextSibling).toHaveTextContent('3');
  expect(screen.getByText('Thực tế').nextSibling).toHaveTextContent('5');
  await click('button', 'Kho, dòng 7');
  expect(useScriptPlace.getState().place).toEqual({ id: 'kho', phase: 'afterResponse', line: 7 });
  expect(recall('script phase', '', 'app')).toBe('afterResponse');
});

test('request chưa lưu có ID lạ thì vẫn mở đúng tab của nó', async () => {
  show({ owner: 'Nháp', ownerId: 'phần ruột tự đặt', line: 2 });
  await click('button', 'Nháp, dòng 2');
  expect(useScriptPlace.getState().place?.id).toBe('a');
});

test('mọi phép đều đạt mà script lỗi thì tên mục vẫn báo', () => {
  const problem = {
    phase: 'afterResponse' as const,
    owner: 'Nháp',
    ownerId: 'a',
    line: 9,
    name: 'TypeError',
    message: 'x',
    stack: null,
  };
  const markOf = (extra: Parameters<typeof sendReport>[0]) => {
    showReport('a', sendReport(extra));
    return renderHook(() => useTestMark('a')).result.current;
  };
  expect(markOf({})).toBe(false);
  expect(markOf({ tests: [testView()] })).toBe('1/1');
  expect(markOf({ tests: [testView()], scriptErrors: [problem] })).toBe('1/1, lỗi script');
  expect(markOf({ scriptErrors: [problem] })).toBe('lỗi script');
});

test('không rõ script của ai thì không vẽ nút', () => {
  show({ owner: 'Trùng tên', ownerId: null, line: 2 });
  expect(screen.getByText('Trùng tên')).toBeVisible();
  expect(screen.queryByRole('button', { name: /Trùng tên/ })).toBeNull();
});

test('chưa có gì thì chèn được phép đầu tiên, script cũ còn nguyên', async () => {
  show();
  await click('button', 'Chèn phép kiểm tra đầu tiên');
  const doc = docOf('a')?.doc;
  const code = doc?.kind === 'request' ? doc.scripts.afterResponse : '';
  expect(code).toMatch(/^console\.log\('cũ'\);\n\npm\.test\(/);
  expect(useScriptPlace.getState().place?.line).toBe(3);
});

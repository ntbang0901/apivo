import { render, renderHook, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, test, vi } from 'vitest';
import { blankCollection, blankRequest } from '@/state/blank';
import { docOf } from '@/state/docs';
import { textAt, useTarget } from '@/state/reveal';
import { showReport } from '@/state/send';
import { fakeEngine } from '../../../../tests/engine';
import { sendReport, testView } from '../../../../tests/report';
import { fillWorld } from '../../../../tests/world';
import { TestsSection, useTestMark } from './TestsSection';

beforeEach(() => {
  fakeEngine();
  const scripts = { beforeRequest: '', afterResponse: "console.log('cũ');\n\n" };
  const shared = { beforeRequest: '', afterResponse: `${'\n'.repeat(6)}  pm.test('Có giá');` };
  fillWorld([
    {
      id: 'kho',
      open: true,
      doc: { kind: 'collection', ...blankCollection('Kho'), scripts: shared },
    },
    { id: 'a', parent: 'kho', open: true, doc: { kind: 'request', ...blankRequest({ scripts }) } },
  ]);
  useTarget.setState({ target: null });
});

const show = (...tests: Parameters<typeof testView>[0][]) => {
  showReport('a', sendReport({ tests: tests.map((one) => testView(one)) }));
  render(<TestsSection id="a" />);
};
const click = (role: string, name: string) => userEvent.click(screen.getByRole(role, { name }));
const names = () => screen.queryAllByRole('listitem').map((row) => row.textContent);
/** Chữ bắt đầu từ chỗ sắp đưa con trỏ tới. */
const aimed = () =>
  vi.waitFor(() => {
    const { target } = useTarget.getState();
    const doc = docOf(target?.id ?? '')?.doc;
    if (!target || !doc) throw new Error('chưa mở');
    const { id, pointer, from } = target;
    return [id, pointer, textAt(doc, pointer).slice(from)];
  });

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
  expect(await aimed()).toEqual(['kho', '/scripts/afterResponse', "pm.test('Có giá');"]);
});

test('script đã được sửa ngắn đi thì tới dòng cuối', async () => {
  show({ owner: 'Kho', ownerId: 'kho', line: 90 });
  await click('button', 'Kho, dòng 90');
  expect(await aimed()).toEqual(['kho', '/scripts/afterResponse', "pm.test('Có giá');"]);
});

test('request chưa lưu có ID lạ thì vẫn mở đúng tab của nó', async () => {
  show({ owner: 'Nháp', ownerId: 'phần ruột tự đặt', line: 2 });
  await click('button', 'Nháp, dòng 2');
  expect((await aimed())[0]).toBe('a');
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

test('chưa có gì thì viết được bằng script, script cũ còn nguyên', async () => {
  show();
  await click('button', 'Viết bằng script');
  const doc = docOf('a')?.doc;
  const code = doc?.kind === 'request' ? doc.scripts.afterResponse : '';
  expect(code).toMatch(/^console\.log\('cũ'\);\n\npm\.test\(/);
  expect((await aimed())[2]).toMatch(/^pm\.test\(/);
});

test('chưa có gì thì thêm được một dòng kiểm tra mã trạng thái đang thấy', async () => {
  show();
  await click('button', 'Thêm kiểm tra');
  const doc = docOf('a')?.doc;
  expect(doc?.kind === 'request' ? doc.checks : []).toMatchObject([
    { check: 'status', is: 'equals', value: '200' },
  ]);
});

test('hàng nghìn phép kiểm tra thì chỉ vẽ những dòng gần chỗ đang xem', async () => {
  show(...Array.from({ length: 5000 }, (_, index) => ({ name: `phép ${index}` })));
  expect(names().length).toBeLessThan(100);
  expect(screen.getByRole('radio', { name: 'Tất cả 5000' })).toBeVisible();
  await userEvent.type(screen.getByRole('searchbox'), 'phép 4999');
  expect(names()).toEqual([expect.stringContaining('phép 4999')]);
});

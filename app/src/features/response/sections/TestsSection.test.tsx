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
/** The text starts at the place the cursor is about to go. */
const aimed = () =>
  vi.waitFor(() => {
    const { target } = useTarget.getState();
    const doc = docOf(target?.id ?? '')?.doc;
    if (!target || !doc) throw new Error('chưa mở');
    const { id, pointer, from } = target;
    return [id, pointer, textAt(doc, pointer).slice(from)];
  });

test('filters by result and searches by name', async () => {
  show(
    { name: 'Có giá', state: 'failed' },
    { name: 'Có tên', state: 'passed' },
    { name: 'Có ảnh', state: 'skipped' },
  );
  await click('radio', 'Failed 1');
  expect(names()).toEqual([expect.stringContaining('Có giá')]);
  await click('radio', 'All 3');
  await userEvent.type(screen.getByRole('searchbox'), 'co anh');
  expect(names()).toEqual([expect.stringContaining('Có ảnh')]);
  await userEvent.type(screen.getByRole('searchbox'), ' không có');
  expect(screen.getByText('No matching tests')).toBeVisible();
});

test('a failed assertion puts both sides side by side, and clicking goes to the line', async () => {
  show({
    state: 'failed',
    message: 'expected 5 to equal 3',
    owner: 'Kho',
    ownerId: 'kho',
    line: 7,
  });
  expect(screen.getByText('Expected').nextSibling).toHaveTextContent('3');
  expect(screen.getByText('Actual').nextSibling).toHaveTextContent('5');
  await click('button', 'Kho, line 7');
  expect(await aimed()).toEqual(['kho', '/scripts/afterResponse', "pm.test('Có giá');"]);
});

test('with the script shortened since, it goes to the last line', async () => {
  show({ owner: 'Kho', ownerId: 'kho', line: 90 });
  await click('button', 'Kho, line 90');
  expect(await aimed()).toEqual(['kho', '/scripts/afterResponse', "pm.test('Có giá');"]);
});

test('an unsaved request with an odd ID still opens its own tab', async () => {
  show({ owner: 'Nháp', ownerId: 'phần ruột tự đặt', line: 2 });
  await click('button', 'Nháp, line 2');
  expect((await aimed())[0]).toBe('a');
});

test('all assertions passing while the script failed still shows in the section name', () => {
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
  expect(markOf({ tests: [testView()], scriptErrors: [problem] })).toBe('1/1, script error');
  expect(markOf({ scriptErrors: [problem] })).toBe('script error');
});

test('with unknown script owner it draws no button', () => {
  show({ owner: 'Trùng tên', ownerId: null, line: 2 });
  expect(screen.getByText('Trùng tên')).toBeVisible();
  expect(screen.queryByRole('button', { name: /Same name/ })).toBeNull();
});

test('with nothing yet you can write a script, keeping the old one', async () => {
  show();
  await click('button', 'Write a script instead');
  const doc = docOf('a')?.doc;
  const code = doc?.kind === 'request' ? doc.scripts.afterResponse : '';
  expect(code).toMatch(/^console\.log\('cũ'\);\n\npm\.test\(/);
  expect((await aimed())[2]).toMatch(/^pm\.test\(/);
});

test('with nothing yet you can add a check for the status code shown', async () => {
  show();
  await click('button', 'Add a check');
  const doc = docOf('a')?.doc;
  expect(doc?.kind === 'request' ? doc.checks : []).toMatchObject([
    { check: 'status', is: 'equals', value: '200' },
  ]);
});

test('with thousands of assertions only rows near the view are drawn', async () => {
  show(...Array.from({ length: 5000 }, (_, index) => ({ name: `phép ${index}` })));
  expect(names().length).toBeLessThan(100);
  expect(screen.getByRole('radio', { name: 'All 5000' })).toBeVisible();
  await userEvent.type(screen.getByRole('searchbox'), 'phép 4999');
  expect(names()).toEqual([expect.stringContaining('phép 4999')]);
});

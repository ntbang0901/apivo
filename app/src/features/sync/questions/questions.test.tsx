import { act, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, it } from 'vitest';
import type { Api, QuestionView, SpotSide, SpotView } from '@/engine/api';
import { useSync } from '@/features/sync/state';
import { fillTree } from '@/state/tree';
import { DialogHost } from '@/ui/dialogs';
import { ToastHost } from '@/ui/toast';
import { fakeEngine } from '../../../../tests/engine';
import { fillWorld } from '../../../../tests/world';
import { openQuestions } from '../QuestionDialog';

const side = (text: string, change: Partial<SpotSide> = {}): SpotSide => ({
  text,
  syntax: 'text',
  off: false,
  more: [],
  ...change,
});

const URL: SpotView = {
  key: '/url',
  part: 'url',
  inner: null,
  row: null,
  current: side('https://toi.test'),
  other: side('https://lan.test'),
};
const HEADER: SpotView = {
  key: '/headers/=X-Auth',
  part: 'headers',
  inner: null,
  row: 'X-Auth',
  current: side('cu', { off: true }),
  other: null,
};
const SCRIPT: SpotView = {
  key: '/scripts/beforeRequest',
  part: 'scripts',
  inner: 'beforeRequest',
  row: null,
  current: side('a();\nb();', { syntax: 'javascript' }),
  other: side('a();\nc();', { syntax: 'javascript' }),
};

const question = (id: string, spots: SpotView[], change: Partial<QuestionView> = {}) =>
  ({
    id: `q-${id}`,
    item: id,
    kind: 'request',
    name: id,
    fields: spots.map(({ part }) => part),
    by: 'Lan',
    currentBy: { who: 'you' },
    otherBy: { who: 'person', name: 'Lan' },
    currentAt: Date.now(),
    at: Date.now(),
    current: 'url: https://toi.test\n',
    other: 'url: https://lan.test\n',
    hidden: false,
    spots,
    ...change,
  }) as QuestionView;

let list: QuestionView[] = [];
let engine: ReturnType<typeof fakeEngine>;

beforeEach(async () => {
  engine = fakeEngine({
    'sync.questions': () => list,
    'sync.mixed': ({ other }) => ({ text: `url: ghép ${other.join(' ')}\n` }),
    'sync.answer': ({ question: id }: Api['sync.answer']['params']) => {
      list = list.filter((one) => one.id !== id);
      return { undo: `u-${id}`, added: null };
    },
    'sync.undoAnswer': () => null,
  });
  fillWorld([]);
  useSync.setState({ state: null });
});

const show = async (...questions: QuestionView[]) => {
  list = questions;
  render(
    <>
      <DialogHost />
      <ToastHost />
    </>,
  );
  void openQuestions();
  return await screen.findByRole('dialog', { name: `Resolve conflict in “${questions[0]?.name}”` });
};
const button = (name: string | RegExp) => screen.getByRole('button', { name });
const result = () => screen.getByRole('region', { name: 'Merge result' });
const choices = (name: string) => within(screen.getByRole('radiogroup', { name }));

it('hai chỗ đụng: mặc định bản đang dùng, chọn riêng từng chỗ và thấy ngay kết quả', async () => {
  await show(question('Đăng nhập', [URL, HEADER, SCRIPT]));
  expect(choices('URL').getByRole('radio', { name: /Current version/ })).toBeChecked();
  expect(result()).toHaveTextContent('Same as the current version');
  expect(button('Reset')).toBeDisabled();

  await userEvent.click(choices('URL').getByRole('radio', { name: /Lan’s version/ }));
  expect(choices('URL').getByRole('radio', { name: /Lan’s version/ })).toBeChecked();
  expect(result()).toHaveTextContent('1 of 3');
  await waitFor(() => expect(result()).toHaveTextContent('ghép /url'));

  await userEvent.click(button('Reset'));
  expect(choices('URL').getByRole('radio', { name: /Current version/ })).toBeChecked();

  // Mũi tên trong một chỗ là đổi bản của chỗ đó.
  choices('URL')
    .getByRole('radio', { name: /Current version/ })
    .focus();
  await userEvent.keyboard('{ArrowRight}');
  await userEvent.click(button('Use merge result'));
  await waitFor(() =>
    expect(engine.paramsOf('sync.answer')).toEqual([
      { question: 'q-Đăng nhập', take: 'picked', other: ['/url'] },
    ]),
  );
  await waitFor(() =>
    expect(screen.queryByRole('dialog', { name: /Resolve conflict in/ })).toBeNull(),
  );
});

it('mỗi chỗ gọi đúng tên, bản không có và dòng đang tắt đều nói ra', async () => {
  await show(question('Đăng nhập', [URL, HEADER, SCRIPT]));
  const header = choices('Headers › X-Auth');
  expect(header.getByRole('radio', { name: /Lan’s version/ })).toHaveTextContent(
    'Not in this version',
  );
  expect(header.getByRole('radio', { name: /Current version/ })).toHaveTextContent('Off');
  expect(choices('Scripts › Pre-request').getAllByRole('radio')).toHaveLength(2);
  await userEvent.click(button('Close'));
});

it('hai giá trị bí mật che rồi trông như nhau thì nói là chúng khác nhau', async () => {
  const secret = { ...HEADER, current: side('Bearer ****'), other: side('Bearer ****') };
  await show(question('Đăng nhập', [URL, secret], { hidden: true }));
  const row = screen.getByRole('region', { name: 'Headers › X-Auth' });
  expect(row).toHaveTextContent('These values differ, but both are hidden.');
  expect(screen.getByRole('region', { name: 'URL' })).not.toHaveTextContent('both are hidden');
  await userEvent.click(button('Close'));
});

it.each([
  ['Keep all current', 'mine'],
  ['Use all other', 'theirs'],
  ['Use merge result', 'mine'],
])('có nhiều chỗ thì "%s" vẫn là một lần bấm', async (name, take) => {
  await show(question('Đăng nhập', [URL, HEADER]));
  await userEvent.click(button(name));
  await waitFor(() =>
    expect(engine.paramsOf('sync.answer')).toEqual([{ question: 'q-Đăng nhập', take }]),
  );
  await waitFor(() =>
    expect(screen.queryByRole('dialog', { name: /Resolve conflict in/ })).toBeNull(),
  );
});

it('một chỗ đụng thì không có ô chọn hay khung kết quả, bấm là xong', async () => {
  await show(question('Đăng nhập', [URL]));
  expect(screen.queryByRole('radiogroup', { name: 'URL' })).toBeNull();
  expect(screen.queryByRole('region', { name: 'Merge result' })).toBeNull();
  expect(screen.getByRole('region', { name: 'URL' })).toHaveTextContent('https://lan.test');
  await userEvent.click(button('Use other'));
  await waitFor(() => expect(engine.paramsOf('sync.answer')).toHaveLength(1));
});

it('nhiều mục thì gom theo collection, qua lại không mất chỗ đã chọn, chọn lại được mục vừa xong', async () => {
  const node = (id: string, kind: string, parent: string | null, children: string[] = []) => ({
    id,
    kind,
    name: id,
    parent,
    children,
    method: kind === 'request' ? 'GET' : null,
  });
  await act(async () =>
    fillTree({
      collections: ['Kho'],
      environments: ['Thật'],
      datasets: [],
      mocks: [],
      nodes: {
        Kho: node('Kho', 'collection', null, ['Một', 'Hai']),
        Một: node('Một', 'request', 'Kho'),
        Hai: node('Hai', 'request', 'Kho'),
        Thật: node('Thật', 'environment', null),
      },
    } as never),
  );
  const first = question('Một', [URL, HEADER]);
  const place = question('Thật', [URL], { kind: 'environment' });
  await show(first, place, question('Hai', [URL]));

  const items = within(screen.getByRole('navigation', { name: 'Items with conflicts' }));
  expect(items.getAllByRole('heading').map((one) => one.textContent)).toEqual([
    'Kho',
    'Environment',
  ]);
  expect(items.getAllByRole('button').map((one) => one.getAttribute('title'))).toEqual([
    'Một',
    'Hai',
    'Thật',
  ]);
  expect(items.getByRole('button', { name: /Một.*2 differences/ })).toHaveAttribute(
    'aria-current',
    'true',
  );

  await userEvent.click(choices('URL').getByRole('radio', { name: /Lan’s version/ }));
  await userEvent.click(items.getByRole('button', { name: /Thật/ }));
  expect(screen.getByText('3 of 3')).toBeVisible();
  await userEvent.keyboard('{ArrowUp}{ArrowUp}');
  expect(screen.getByText('1 of 3')).toBeVisible();
  expect(choices('URL').getByRole('radio', { name: /Lan’s version/ })).toBeChecked();

  await userEvent.click(button('Use merge result'));
  expect(await screen.findByRole('dialog', { name: 'Resolve conflict in “Hai”' })).toBeVisible();
  expect(screen.getByText('1 of 2')).toBeVisible();
  list = [first, ...list];
  await userEvent.click(button('Undo'));
  expect(await screen.findByRole('dialog', { name: 'Resolve conflict in “Một”' })).toBeVisible();
  expect(engine.paramsOf('sync.undoAnswer')).toEqual([{ undo: 'u-q-Một' }]);
  await userEvent.click(button('Close'));
});

it('ghép tay bắt đầu từ những chỗ đã chọn, và hỏi trước khi bỏ chữ vừa sửa', async () => {
  await show(question('Đăng nhập', [URL, HEADER]));
  await userEvent.click(choices('URL').getByRole('radio', { name: /Lan’s version/ }));
  await userEvent.click(button('Merge manually'));
  const editor = await screen.findByRole('textbox', { name: 'Merged version' });
  expect(editor).toHaveTextContent('url: ghép /url');
  await userEvent.click(editor);
  await userEvent.keyboard('x');
  await userEvent.click(button('Back to comparison'));
  const ask = await screen.findByRole('dialog', { name: 'Discard your merge?' });
  await userEvent.click(within(ask).getByRole('button', { name: 'Cancel' }));
  expect(screen.getByRole('textbox', { name: 'Merged version' })).toBeInTheDocument();
  await userEvent.click(button('Use merged version'));
  await waitFor(() =>
    expect(engine.paramsOf('sync.answer')).toEqual([
      {
        question: 'q-Đăng nhập',
        take: 'merged',
        from: 'url: https://toi.test\n',
        text: expect.stringContaining('ghép /url'),
      },
    ]),
  );
});

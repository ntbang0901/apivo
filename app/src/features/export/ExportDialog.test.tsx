import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, test, vi } from 'vitest';
import type { ExportPlan } from '@/engine/api';
import { addVietnamese, setLanguage } from '@/i18n';
import { platform } from '@/platform';
import { blankCollection, blankRequest } from '@/state/blank';
import { DialogHost } from '@/ui/dialogs';
import { ToastHost } from '@/ui/toast';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { type ExportRequest, openExport } from './open';
import { vietnamese } from './vietnamese';

const plan = (change: Partial<ExportPlan> = {}): ExportPlan => ({
  files: [
    { name: 'a.json', size: 10 },
    { name: 'b.json', size: 20 },
  ],
  fileName: 'Kho.zip',
  zipName: 'Kho.zip',
  archive: false,
  isText: false,
  secrets: [],
  localValues: 0,
  plain: [],
  blocked: false,
  omissions: [],
  unsaved: [],
  ...change,
});

const system = platform.hasSystemDialogs;
afterEach(() => {
  setLanguage('en');
  platform.hasSystemDialogs = system;
  vi.restoreAllMocks();
});

function open(answers: Parameters<typeof fakeEngine>[0], request: ExportRequest = {}) {
  const engine = fakeEngine({
    'export.formats': () => [{ id: 'postman', options: [] }],
    ...answers,
  });
  fillWorld([{ id: 'c', doc: { kind: 'collection', ...blankCollection('Kho') } }]);
  render(
    <>
      <DialogHost />
      <ToastHost />
    </>,
  );
  openExport(request);
  return engine;
}

const button = (name: string) => screen.getByRole('button', { name });

test('writing into a folder with a file of the same name asks before replacing', async () => {
  vi.spyOn(platform, 'pickFolder').mockResolvedValue('/ra');
  const engine = open({
    'export.plan': () => plan(),
    'export.write': ({ overwrite }) => ({ clashes: overwrite ? [] : ['a.json'] }),
  });
  await userEvent.click(await screen.findByRole('radio', { name: 'Files in a folder' }));
  await userEvent.click(button('Export'));
  expect(await screen.findByRole('dialog', { name: 'Replace 1 existing file?' })).toBeVisible();
  expect(engine.paramsOf('export.write')).toHaveLength(1);
  await userEvent.click(button('Replace'));
  await screen.findByText('Exported');
  expect(engine.paramsOf('export.write').at(-1)).toMatchObject({
    path: '/ra',
    asZip: false,
    overwrite: true,
  });
});

test('the containing folder can be opened only when the app has a system file dialog', async () => {
  platform.hasSystemDialogs = true;
  vi.spyOn(platform, 'pickSavePath').mockResolvedValue('/ra/Kho.zip');
  const reveal = vi.spyOn(platform, 'reveal').mockResolvedValue();
  const engine = open({
    'export.plan': () => plan(),
    'export.write': () => ({ clashes: [] }),
  });
  await userEvent.click(await screen.findByRole('button', { name: 'Export' }));
  await userEvent.click(await screen.findByRole('button', { name: 'Open containing folder' }));
  expect(reveal).toHaveBeenCalledWith('/ra/Kho.zip');
  // The system save dialog already asked before overwriting.
  expect(engine.paramsOf('export.write')[0]).toMatchObject({ asZip: true, overwrite: true });
});

test('places that cannot be carried over and literal secrets both lead to the item', async () => {
  const notes = Array.from({ length: 8 }, (_, at) => ({
    item: `r${at}`,
    name: `Kho / ${at}`,
    note: { code: 'linkOutside' as const },
  }));
  open({ 'export.plan': () => plan({ omissions: notes }) });
  fillWorld(
    notes.map(({ item, name }) => ({
      id: item,
      doc: { kind: 'request', ...blankRequest({ name }) },
    })),
  );
  // The same reason is said once, and a long list is folded.
  expect(await screen.findByText(/^The link is not exported/)).toBeVisible();
  expect(screen.getAllByRole('button', { name: /^Kho \// })).toHaveLength(4);
  await userEvent.click(button('Show 4 more'));
  expect(screen.getAllByRole('button', { name: /^Kho \// })).toHaveLength(8);
});

test('things not in the tree are named but are not buttons', async () => {
  const note = { code: 'itemNotWritten' as const, kind: 'monitor' };
  open({ 'export.plan': () => plan({ omissions: [{ item: 'm', name: 'Còn sống', note }] }) });
  await waitFor(() => expect(screen.getAllByRole('dialog').length).toBeGreaterThan(0));
  const dialog = within(screen.getAllByRole('dialog').at(-1) as HTMLElement);
  expect(await dialog.findByText('Còn sống')).toBeVisible();
  expect(dialog.queryByRole('button', { name: 'Còn sống' })).toBeNull();
});

test('a failed read says why and can be retried', async () => {
  let isBroken = true;
  open({
    'export.plan': () => {
      if (isBroken) throw new Error('folder not found');
      return plan();
    },
  });
  expect(await screen.findByRole('alert')).toHaveTextContent('Folder not found');
  expect(button('Export')).toBeDisabled();
  isBroken = false;
  await userEvent.click(button('Try again'));
  expect(await screen.findByText('a.json')).toBeVisible();
  expect(button('Export')).toBeEnabled();
});

test('losing the connection from the start, a retry also gets the format list', async () => {
  let isLost = true;
  const orLost = <T,>(value: T): T => {
    if (isLost) throw new Error('không liên lạc được');
    return value;
  };
  open({
    'export.formats': () =>
      orLost([
        { id: 'postman', options: [] },
        { id: 's1post', options: [] },
      ]),
    'export.plan': () => orLost(plan()),
  });
  const dialog = await latest();
  await dialog.findByRole('alert');
  const format = dialog.getByRole('combobox', { name: 'Format' });
  expect(format).toHaveTextContent('Postman v2.1');
  isLost = false;
  await userEvent.click(dialog.getByRole('button', { name: 'Try again' }));
  await dialog.findByText('a.json');
  await userEvent.click(format);
  expect(await screen.findByRole('option', { name: 'apivo ZIP' })).toBeVisible();
});

test('right after a choice changes, export waits until the new file is known', async () => {
  let answer = (_: ExportPlan) => {};
  const engine = open({
    'export.plan': ({ secrets }) =>
      secrets
        ? new Promise<ExportPlan>((resolve) => {
            answer = resolve;
          })
        : plan({ secrets: [{ item: 'c', name: 'Kho', variables: ['khoa'] }], isText: true }),
  });
  await userEvent.click(await screen.findByRole('checkbox', { name: 'Include secret values' }));
  await waitFor(() =>
    expect(engine.paramsOf('export.plan').at(-1)).toMatchObject({ secrets: true }),
  );
  expect(button('Export with secrets')).toBeDisabled();
  expect(button('Copy with secrets')).toBeDisabled();
  answer(plan({ secrets: [{ item: 'c', name: 'Kho', variables: ['khoa'] }], isText: true }));
  await waitFor(() => expect(button('Export with secrets')).toBeEnabled());
  expect(button('Copy with secrets')).toBeEnabled();
});

test('in English the notes on things left behind and the labels of literal secrets are English too', async () => {
  addVietnamese(vietnamese);
  setLanguage('en');
  open({
    'export.plan': () =>
      plan({
        plain: [{ item: 'r', name: 'C / R', pointer: '/auth/token', part: 'auth', field: 'token' }],
        omissions: [
          { item: 'f', name: 'C / F', note: { code: 'sharedHeaders' } },
          { item: 'r', name: 'C / R', note: { code: 'savedBodies', count: 1 } },
        ],
      }),
  });
  // Dialogs of earlier tests are still open, so only the newest one is considered.
  await waitFor(() => expect(screen.getAllByRole('dialog').length).toBeGreaterThan(0));
  const dialog = within(screen.getAllByRole('dialog').at(-1) as HTMLElement);
  expect(await dialog.findByText('· auth: token')).toBeVisible();
  expect(dialog.getByText(/Headers set here are written into each request/)).toBeVisible();
  expect(dialog.getByText(/1 other saved body is left out/)).toBeVisible();
});

test('global variables are called by their proper name among literal secrets and things left behind', async () => {
  open({
    'export.plan': () =>
      plan({
        plain: [
          {
            item: 'globals',
            name: 'globals',
            pointer: '/variables/0/value',
            part: 'variable',
            field: 'token',
          },
        ],
        omissions: [{ item: 'globals', name: 'globals', note: { code: 'environmentLook' } }],
      }),
  });
  await waitFor(() => expect(screen.getAllByRole('dialog').length).toBeGreaterThan(0));
  const dialog = within(screen.getAllByRole('dialog').at(-1) as HTMLElement);
  expect(await dialog.findByRole('button', { name: 'Globals' })).toBeVisible();
  expect(dialog.getByText('· variable token').parentElement).toHaveTextContent('Globals');
});

test('a blocking workspace cannot export; store into a variable right here and recompute', async () => {
  const state = { isMoved: false };
  const engine = open({
    'export.plan': () =>
      state.isMoved
        ? plan()
        : plan({
            blocked: true,
            plain: [
              {
                item: 'r',
                name: 'C / R',
                pointer: '/description',
                part: 'text',
                field: '',
                from: 4,
              },
            ],
          }),
    'scan.move': () => {
      state.isMoved = true;
      return { moved: [{ name: 'github_pat', places: 1 }], items: [], left: [], undo: '1' };
    },
  });
  const dialog = await latest();
  expect(await dialog.findByText(/resolve them before exporting/)).toBeVisible();
  expect(dialog.getByRole('button', { name: 'Export' })).toBeDisabled();
  await userEvent.click(dialog.getByRole('button', { name: 'Move to a secret variable' }));
  await waitFor(() => expect(dialog.getByRole('button', { name: 'Export' })).toBeEnabled());
  expect(engine.paramsOf('scan.move')).toEqual([
    {
      drafts: [],
      places: [{ item: 'r', pointer: '/description', from: 4 }],
      target: { kind: 'variable' },
    },
  ]);
});

/** Dialogs of earlier tests are still open, so only the newest one is considered. */
async function latest() {
  await waitFor(() => expect(screen.getAllByRole('dialog').length).toBeGreaterThan(0));
  return within(screen.getAllByRole('dialog').at(-1) as HTMLElement);
}

test('with secrets of the same name in several places it says where, and names only a few when there are many', async () => {
  const token = (item: string, name: string) => ({ item, name, variables: ['token'] });
  const many = Array.from({ length: 30 }, (_, at) => `khoa${at}`);
  let secrets = [token('a', 'Máy tôi'), token('b', 'Production'), token('globals', 'globals')];
  open({ 'export.plan': () => plan({ secrets }) });
  const dialog = await latest();
  expect(await dialog.findByText(/^3 secret values are left out of the file/)).toHaveTextContent(
    'token (Máy tôi); token (Production); token (Globals).',
  );
  secrets = [{ item: 'a', name: 'Kho', variables: many }];
  await userEvent.click(dialog.getByRole('checkbox', { name: 'Include secret values' }));
  expect(await dialog.findByText(/khoa11 and 18 more/)).toHaveTextContent('30 secret values');
});

test('switching to exporting everything renames the dialog', async () => {
  const engine = open({ 'export.plan': () => plan() }, { items: ['c'], canWiden: true });
  const dialog = await latest();
  expect(dialog.getByRole('heading', { name: 'Export “Kho”' })).toBeVisible();
  await userEvent.click(dialog.getByRole('radio', { name: 'All data' }));
  expect(dialog.getByRole('heading', { name: 'Export all data' })).toBeVisible();
  await waitFor(() => expect(engine.paramsOf('export.plan').at(-1)).not.toHaveProperty('items'));
  await userEvent.click(dialog.getByRole('radio', { name: 'The open item' }));
  expect(dialog.getByRole('heading', { name: 'Export “Kho”' })).toBeVisible();
});

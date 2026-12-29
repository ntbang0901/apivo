import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { InputStep } from './InputStep';
import { addSources, begin, end, takeText, useImport } from './state';

const REPO = 'git@github.com:nhom/kho.git';

function open() {
  const engine = fakeEngine({
    'import.formats': () => [],
    'import.address': ({ text }) => (text === REPO ? { branch: 'dev', folder: 'api' } : null),
    'import.read': () => ({ files: [], ignored: [], ignoredCount: 0 }),
  });
  fillWorld([]);
  begin();
  return engine;
}

beforeEach(end);

describe('importing from a Git repository', () => {
  it('pasting a repository address waits for branch and folder before cloning', async () => {
    const engine = open();
    await takeText(REPO);
    expect(engine.paramsOf('import.read')).toEqual([]);
    render(<InputStep />);
    const folder = await screen.findByRole('textbox', { name: 'Folder in the repository' });
    expect(folder).toHaveValue('api');
    await userEvent.clear(folder);
    await userEvent.click(screen.getByRole('button', { name: 'Download' }));
    expect(engine.paramsOf('import.read')).toEqual([
      expect.objectContaining({ sources: [{ type: 'text', text: REPO, folder: '' }] }),
    ]);
  });

  it('pasting a web address that is not a repository reads at once', async () => {
    const engine = open();
    await takeText('https://a.test/don.json');
    expect(engine.paramsOf('import.read')).toHaveLength(1);
    expect(useImport.getState().text).toBe('https://a.test/don.json');
  });
});

it('a self-hosted Git server of any name still offers its branches', async () => {
  const address = 'https://code.cong-ty.test/nhom/kho';
  const engine = fakeEngine({
    'import.formats': () => [],
    'import.address': () => null,
    'import.probe': () => ({ default: 'main', branches: ['main', 'dev'] }),
    'import.branches': () => ({ default: 'main', branches: ['main', 'dev'] }),
    'import.read': () => ({ files: [], ignored: [], ignoredCount: 0 }),
  });
  fillWorld([]);
  begin();
  await takeText(address);
  expect(engine.paramsOf('import.read')).toEqual([]);
  render(<InputStep />);
  await userEvent.click(await screen.findByRole('button', { name: 'Download' }));
  expect(engine.paramsOf('import.read')).toEqual([
    expect.objectContaining({
      sources: [{ type: 'text', text: address, branch: '', folder: '' }],
    }),
  ]);
});

it('an address changed while git is being asked no longer waits for the old answer', async () => {
  const answers: ((found: null) => void)[] = [];
  const engine = fakeEngine({
    'import.formats': () => [],
    'import.address': () => null,
    'import.probe': () => new Promise<null>((answer) => answers.push(answer)),
    'import.read': () => ({ files: [], ignored: [], ignoredCount: 0 }),
  });
  fillWorld([]);
  begin();
  render(<InputStep />);
  const box = screen.getByRole('textbox');
  await userEvent.type(box, 'https://slow.test/a{Enter}');
  expect(await screen.findByRole('button', { name: 'Stop' })).toBeVisible();
  await userEvent.type(box, 'b');
  expect(screen.queryByRole('button', { name: 'Stop' })).toBeNull();
  expect(screen.getByRole('button', { name: 'Download' })).toBeVisible();
  answers[0]?.(null);
  await Promise.resolve();
  expect(engine.paramsOf('import.read')).toEqual([]);
});

it('a file dropped while git is being asked is not replaced by the address', async () => {
  const answers: ((found: null) => void)[] = [];
  const engine = fakeEngine({
    'import.formats': () => [],
    'import.address': () => null,
    'import.probe': () => new Promise<null>((answer) => answers.push(answer)),
    'import.read': () => new Promise(() => {}),
  });
  fillWorld([]);
  begin();
  const asked = takeText('https://slow.test/a');
  await vi.waitFor(() => expect(answers).toHaveLength(1));
  void addSources([{ type: 'path', path: '/tmp/a.json' }]);
  answers[0]?.(null);
  await asked;
  expect(engine.paramsOf('import.read')).toEqual([
    expect.objectContaining({ sources: [{ type: 'path', path: '/tmp/a.json' }] }),
  ]);
});

it('asking for the branches again after a failure works, and the list takes the keyboard', async () => {
  let isDown = true;
  fakeEngine({
    'import.formats': () => [],
    'import.address': () => ({ branch: '', folder: '' }),
    'import.branches': () => {
      if (isDown) throw new Error('Mất mạng');
      return { default: 'main', branches: ['main', 'dev'] };
    },
  });
  fillWorld([]);
  begin();
  await takeText(REPO);
  render(<InputStep />);
  const ask = await screen.findByRole('button', { name: 'List branches' });
  await userEvent.click(ask);
  expect(await screen.findByRole('alert')).toHaveTextContent('Mất mạng');
  expect(ask).toHaveFocus();
  isDown = false;
  await userEvent.keyboard('{Enter}');
  await vi.waitFor(() => expect(screen.getByRole('combobox', { name: 'Branch' })).toHaveFocus());
  expect(screen.queryByRole('alert')).toBeNull();
});

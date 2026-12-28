import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { InputStep } from './InputStep';
import { begin, end, takeText, useImport } from './state';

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

describe('nhập từ repo Git', () => {
  it('dán địa chỉ repo thì chờ chọn nhánh và thư mục rồi mới chép', async () => {
    const engine = open();
    await takeText(REPO);
    expect(engine.paramsOf('import.read')).toEqual([]);
    render(<InputStep />);
    const folder = await screen.findByRole('textbox', { name: 'Thư mục trong repo' });
    expect(folder).toHaveValue('api');
    await userEvent.clear(folder);
    await userEvent.click(screen.getByRole('button', { name: 'Tải về' }));
    expect(engine.paramsOf('import.read')).toEqual([
      expect.objectContaining({ sources: [{ type: 'text', text: REPO, folder: '' }] }),
    ]);
  });

  it('dán địa chỉ web không phải repo thì đọc ngay', async () => {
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
  await userEvent.click(await screen.findByRole('button', { name: 'Tải về' }));
  expect(engine.paramsOf('import.read')).toEqual([
    expect.objectContaining({
      sources: [{ type: 'text', text: address, branch: '', folder: '' }],
    }),
  ]);
});

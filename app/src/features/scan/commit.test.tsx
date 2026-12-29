import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, test } from 'vitest';
import type { ScanCommit, ScanMode } from '@/engine/api';
import { DialogHost } from '@/ui/dialogs';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { commitCheck, useCommitScan } from './commit';

const found = (mode: ScanMode): ScanCommit => ({
  mode,
  names: { r: 'Sách' },
  findings: [
    {
      item: 'r',
      pointer: '/headers/0/value',
      from: 0,
      to: 10,
      rule: 'github-pat',
      label: 'GitHub token',
      confidence: 'high',
      masked: 'ghp_••••••2X',
      field: 'Authorization',
    },
  ],
});

beforeEach(() => {
  useCommitScan.setState({ result: null, seen: '' });
  fillWorld([]);
});

test('the first time it stops to show, pressing again commits; automatic runs always stop', async () => {
  fakeEngine({ 'scan.commit': () => found('auto') });
  expect(await commitCheck.allows(['r'], true)).toBe(false);
  expect(await commitCheck.allows(['r'])).toBe(false);
  expect(await commitCheck.allows(['r'])).toBe(true);
  expect(await commitCheck.allows(['r'], true)).toBe(false);
});

test('in block mode it never commits, and the Git panel offers to store right away', async () => {
  const engine = fakeEngine({
    'scan.commit': () => found('block'),
    'scan.move': () => ({
      moved: [{ name: 'github_pat', places: 1 }],
      items: [],
      left: [],
      undo: '1',
    }),
  });
  expect(await commitCheck.allows(['r'])).toBe(false);
  expect(await commitCheck.allows(['r'])).toBe(false);
  const Check = commitCheck.component;
  if (!Check) throw new Error('thiếu khung');
  render(<Check keys={['r']} reads={1} />);
  expect(await screen.findByText('Header Authorization in “Sách”')).toBeInTheDocument();
  expect(screen.getByText('Blocked: plain-text secrets remain')).toBeInTheDocument();
  await userEvent.click(screen.getByRole('button', { name: 'Move to a secret variable' }));
  expect(engine.paramsOf('scan.move')).toEqual([
    {
      drafts: [],
      places: [{ item: 'r', pointer: '/headers/0/value', from: 0 }],
      target: { kind: 'variable' },
    },
  ]);
});

test('the Git panel: the whole list has to be opened before ignoring in bulk, including non-item files', async () => {
  const [one] = found('block').findings;
  if (!one) throw new Error('thiếu mẫu');
  const readme = { ...one, item: 'README.md', pointer: '', from: 7, field: '' };
  const many = [0, 1, 2, 3].map((index) => ({ ...one, pointer: `/headers/${index}/value` }));
  const findings = [...many, readme];
  const engine = fakeEngine({
    'scan.commit': () => ({ ...found('block'), findings, names: { r: 'Sách' } }),
    'scan.ignore': () => null,
  });
  const Check = commitCheck.component;
  if (!Check) throw new Error('thiếu khung');
  render(<Check keys={['r', 'README.md']} reads={1} />);
  expect(
    await screen.findAllByRole('button', { name: 'Header Authorization in “Sách”' }),
  ).toHaveLength(3);
  expect(screen.queryByRole('button', { name: 'Not a secret' })).toBeNull();
  await userEvent.click(screen.getByRole('button', { name: '2 more places.' }));
  expect(screen.getByText('README.md')).toBeInTheDocument();
  await userEvent.click(screen.getByRole('button', { name: 'Not a secret' }));
  expect(engine.paramsOf('scan.ignore')[0]?.places).toHaveLength(5);
  expect(engine.paramsOf('scan.ignore')[0]?.places.at(-1)).toEqual({
    item: 'README.md',
    pointer: '',
    from: 7,
  });
});

test('a key in a header preset names the header and opens that preset', async () => {
  const [one] = found('auto').findings;
  if (!one) throw new Error('thiếu mẫu');
  const inPreset = { ...one, item: 's1post.yaml', pointer: '', field: 'X-Api-Key' };
  const header = { name: 'X-Api-Key', value: 'viết thẳng', description: '', enabled: true };
  fakeEngine({
    'scan.commit': () => ({ ...found('auto'), findings: [inPreset], names: {} }),
    'presets.list': () => [{ id: 'p', name: 'Kênh web', headers: [header] }],
  });
  const Check = commitCheck.component;
  if (!Check) throw new Error('thiếu khung');
  render(
    <>
      <Check keys={['s1post.yaml']} reads={1} />
      <DialogHost />
    </>,
  );
  await userEvent.click(
    await screen.findByRole('button', { name: 'Header X-Api-Key in “Header presets”' }),
  );
  expect(await screen.findByRole('dialog', { name: 'Edit header preset' })).toBeInTheDocument();
  expect(screen.queryByRole('button', { name: 'Move to a secret variable' })).not.toBeNull();
});

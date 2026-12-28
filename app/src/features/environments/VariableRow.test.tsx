import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it } from 'vitest';
import type { VisibleVariable } from '@/engine/api';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { VariableRow } from './VariableRow';

const PEM = 'first line\nsecond line\nthird line';

it('a multiline secret is shown, edited and stored without losing its line breaks', async () => {
  const engine = fakeEngine({ 'variables.reveal': () => PEM, 'variables.set': () => null });
  fillWorld([]);
  const variable = {
    name: 'key',
    scope: 'env',
    scopeName: 'Dev',
    origin: 'environment',
    value: null,
    secret: true,
    empty: false,
    shadowed: false,
  } as unknown as VisibleVariable;
  render(<VariableRow name="key" variable={variable} onCard={() => {}} />);
  await userEvent.click(screen.getByRole('button', { name: /key/ }));
  expect(screen.getByLabelText('Value of a key')).toHaveAttribute('type', 'password');
  await userEvent.click(screen.getByRole('button', { name: 'Show value' }));
  const box = screen.getByRole('textbox', { name: 'Value of a key' });
  expect(box).toHaveValue(PEM);
  expect(box).not.toHaveAttribute('data-masked');
  await userEvent.click(box);
  await userEvent.keyboard('{Control>}{End}{/Control}{Shift>}{Enter}{/Shift}fourth{Enter}');
  expect(engine.paramsOf('variables.set')).toEqual([
    { scope: 'env', name: 'key', value: `${PEM}\nfourth`, secret: true },
  ]);
});

it('looking at a value and closing stores nothing', async () => {
  const engine = fakeEngine({ 'variables.reveal': () => PEM });
  fillWorld([]);
  const variable = {
    name: 'key',
    scope: 'env',
    origin: 'environment',
    value: null,
    secret: true,
    empty: false,
  } as unknown as VisibleVariable;
  render(<VariableRow name="key" variable={variable} onCard={() => {}} />);
  await userEvent.click(screen.getByRole('button', { name: /key/ }));
  await userEvent.click(screen.getByRole('button', { name: 'Show value' }));
  await userEvent.click(document.body);
  expect(engine.paramsOf('variables.set')).toEqual([]);
});

it('hiding a value that was only looked at takes it out of the box', async () => {
  const engine = fakeEngine({ 'variables.reveal': () => PEM, 'variables.set': () => null });
  fillWorld([]);
  const variable = {
    name: 'key',
    scope: 'env',
    origin: 'environment',
    value: null,
    secret: true,
    empty: false,
  } as unknown as VisibleVariable;
  render(<VariableRow name="key" variable={variable} onCard={() => {}} />);
  await userEvent.click(screen.getByRole('button', { name: /key/ }));
  await userEvent.click(screen.getByRole('button', { name: 'Show value' }));
  await userEvent.click(screen.getByRole('button', { name: 'Hide value' }));
  // A masked multiline box still reads out to a screen reader, so it must not hold the secret.
  expect(screen.getByLabelText('Value of a key')).toHaveValue('');
  await userEvent.click(screen.getByRole('button', { name: 'Show value' }));
  expect(screen.getByRole('textbox', { name: 'Value of a key' })).toHaveValue(PEM);
  await userEvent.click(screen.getByRole('button', { name: 'Hide value' }));
  await userEvent.click(document.body);
  expect(engine.paramsOf('variables.set')).toEqual([]);
});

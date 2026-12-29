import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { expect, it } from 'vitest';
import type { Scripts } from '@/engine/api';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { ScriptsEditor } from './ScriptsEditor';

function start() {
  fakeEngine({ 'item.lineage': () => [] });
  fillWorld();
  const kept = { scripts: { beforeRequest: '', afterResponse: '' } as Scripts };
  function Form() {
    const [scripts, setScripts] = useState(kept.scripts);
    kept.scripts = scripts;
    return <ScriptsEditor id="a" scripts={scripts} onChange={setScripts} />;
  }
  render(<Form />);
  return kept;
}

it('finds a snippet by text inside its code and inserts it into the script', async () => {
  const kept = start();
  await userEvent.click(screen.getByRole('combobox', { name: 'Insert snippet' }));
  const search = await screen.findByRole('combobox', { name: 'Search snippets' });
  await userEvent.type(search, 'skipRequest');
  expect(screen.getAllByRole('option').map((one) => one.textContent)).toEqual([
    "Skip, don't send this request",
  ]);
  await userEvent.keyboard('{Enter}');
  expect(kept.scripts.beforeRequest).toBe('pm.execution.skipRequest();\n');
});

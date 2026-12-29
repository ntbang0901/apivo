import { describe, expect, it } from 'vitest';
import { FEATURES } from '@/features';
import { shell } from '@/shell/feature';
import { contributions, register } from '@/shell/registry';
import { KEYBOARD_SETS, shortcutsIn } from './keyboards';

register(shell, ...FEATURES);

describe.each(KEYBOARD_SETS)('keymap $id', (set) => {
  const own = shortcutsIn(set);
  const keysOf = contributions('commands').map(({ id, shortcut }) => own[id] ?? shortcut ?? '');

  it('no two commands share a key', () => {
    const used = keysOf.filter(Boolean);
    expect(used.filter((keys, at) => used.indexOf(keys) !== at)).toEqual([]);
  });

  it('only mentions real commands, with keys different from the originals', () => {
    const commands = contributions('commands');
    for (const [id, keys] of Object.entries(set.keys)) {
      const command = commands.find((one) => one.id === id);
      expect(command, id).toBeDefined();
      expect(command?.shortcut, id).not.toBe(keys);
    }
  });
});

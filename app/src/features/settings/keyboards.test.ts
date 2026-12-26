import { describe, expect, it } from 'vitest';
import { FEATURES } from '@/features';
import { shell } from '@/shell/feature';
import { contributions, register } from '@/shell/registry';
import { KEYBOARD_SETS, shortcutsIn } from './keyboards';

register(shell, ...FEATURES);

describe.each(KEYBOARD_SETS)('bộ phím $id', (set) => {
  const own = shortcutsIn(set);
  const keysOf = contributions('commands').map(({ id, shortcut }) => own[id] ?? shortcut ?? '');

  it('không có hai lệnh cùng một phím', () => {
    const used = keysOf.filter(Boolean);
    expect(used.filter((keys, at) => used.indexOf(keys) !== at)).toEqual([]);
  });

  it('chỉ nhắc tới những lệnh có thật, và phím khác với phím gốc', () => {
    const commands = contributions('commands');
    for (const [id, keys] of Object.entries(set.keys)) {
      const command = commands.find((one) => one.id === id);
      expect(command, id).toBeDefined();
      expect(command?.shortcut, id).not.toBe(keys);
    }
  });
});

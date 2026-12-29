import { describe, expect, test } from 'vitest';
import { fitWidths } from './widths';

const want = { sidebar: 279, sidePanel: 340 };
const open = { sidebar: true, sidePanel: true };
const fit = (width: number, isOpen = open) => fitWidths(width, want, isOpen);

describe('the three column widths', () => {
  test('with room, exactly the chosen sizes', () => {
    expect(fit(1440)).toEqual({
      floating: { sidebar: false, sidePanel: false },
      drawn: want,
    });
  });

  test('short of room the right panel shrinks first, then the sidebar, the middle keeping 440', () => {
    expect(fit(1000).drawn).toEqual({ sidebar: 279, sidePanel: 281 });
    expect(fit(940).drawn).toEqual({ sidebar: 260, sidePanel: 240 });
    expect(fit(880).drawn).toEqual({ sidebar: 200, sidePanel: 240 });
  });

  test('still short when fully shrunk, the right panel overlays while the sidebar keeps its size', () => {
    const { floating, drawn } = fit(800);
    expect(floating).toEqual({ sidebar: false, sidePanel: true });
    expect(drawn).toEqual({ sidebar: 279, sidePanel: 340 });
  });

  test('with the sidebar closed the right panel has room beside', () => {
    expect(fit(720, { sidebar: false, sidePanel: true }).floating.sidePanel).toBe(false);
  });

  test('too narrow, both overlay and are no wider than the window', () => {
    const { floating, drawn } = fit(320);
    expect(floating).toEqual({ sidebar: true, sidePanel: true });
    expect(drawn).toEqual({ sidebar: 272, sidePanel: 272 });
  });

  test('two tab groups side by side need more width, so the side panels give way sooner', () => {
    const { floating, drawn } = fitWidths(1100, want, open, 560);
    expect(floating).toEqual({ sidebar: false, sidePanel: false });
    expect(drawn).toEqual({ sidebar: 279, sidePanel: 261 });
    expect(fitWidths(900, want, open, 560).floating.sidePanel).toBe(true);
  });
});

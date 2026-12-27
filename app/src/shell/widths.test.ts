import { describe, expect, test } from 'vitest';
import { fitWidths } from './widths';

const want = { sidebar: 279, sidePanel: 340 };
const open = { sidebar: true, sidePanel: true };
const fit = (width: number, isOpen = open) => fitWidths(width, want, isOpen);

describe('bề rộng ba cột', () => {
  test('đủ chỗ thì đúng cỡ đã chọn', () => {
    expect(fit(1440)).toEqual({
      floating: { sidebar: false, sidePanel: false },
      drawn: want,
    });
  });

  test('thiếu chỗ thì khung phải co trước, rồi tới thanh bên, cột giữa còn đủ 440', () => {
    expect(fit(1000).drawn).toEqual({ sidebar: 279, sidePanel: 281 });
    expect(fit(940).drawn).toEqual({ sidebar: 260, sidePanel: 240 });
    expect(fit(880).drawn).toEqual({ sidebar: 200, sidePanel: 240 });
  });

  test('co hết vẫn thiếu thì khung phải nổi đè lên, còn thanh bên đứng lại đúng cỡ', () => {
    const { floating, drawn } = fit(800);
    expect(floating).toEqual({ sidebar: false, sidePanel: true });
    expect(drawn).toEqual({ sidebar: 279, sidePanel: 340 });
  });

  test('thanh bên đóng thì khung phải còn đủ chỗ đứng cạnh', () => {
    expect(fit(720, { sidebar: false, sidePanel: true }).floating.sidePanel).toBe(false);
  });

  test('hẹp quá thì cả hai nằm đè lên, và không rộng hơn cửa sổ', () => {
    const { floating, drawn } = fit(320);
    expect(floating).toEqual({ sidebar: true, sidePanel: true });
    expect(drawn).toEqual({ sidebar: 272, sidePanel: 272 });
  });

  test('hai khung tab cạnh nhau cần rộng hơn, nên khung bên nhường sớm hơn', () => {
    const { floating, drawn } = fitWidths(1100, want, open, 560);
    expect(floating).toEqual({ sidebar: false, sidePanel: false });
    expect(drawn).toEqual({ sidebar: 279, sidePanel: 261 });
    expect(fitWidths(900, want, open, 560).floating.sidePanel).toBe(true);
  });
});

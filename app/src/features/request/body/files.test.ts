import { describe, expect, it } from 'vitest';
import { isOutside, toStored } from './files';

describe('đường dẫn file trong body', () => {
  it('file nằm trong workspace được ghi bằng đường dẫn tương đối, để người khác mở vẫn đúng', () => {
    expect(toStored('/ws/data/a b.json', '/ws')).toBe('data/a b.json');
    expect(toStored('C:\\ws\\data\\a.json', 'C:\\ws')).toBe('data/a.json');
  });

  it('file nằm ngoài giữ nguyên đường dẫn', () => {
    expect(toStored('/other/a.json', '/ws')).toBe('/other/a.json');
    expect(toStored('/ws-old/a.json', '/ws')).toBe('/ws-old/a.json');
  });

  it('nhận ra file nằm ngoài workspace', () => {
    expect(isOutside('/other/a.json', '/ws')).toBe(true);
    expect(isOutside('../a.json', '/ws')).toBe(true);
    expect(isOutside('data/../../a.json', '/ws')).toBe(true);
    expect(isOutside('D:\\a.json', 'C:\\ws')).toBe(true);
  });

  it('không báo nhầm với file ở trong, và với đường dẫn còn chứa biến', () => {
    expect(isOutside('data/a.json', '/ws')).toBe(false);
    expect(isOutside('data/../a.json', '/ws')).toBe(false);
    expect(isOutside('/ws/a.json', '/ws')).toBe(false);
    expect(isOutside('{{folder}}/a.json', '/ws')).toBe(false);
    expect(isOutside('', '/ws')).toBe(false);
  });
});

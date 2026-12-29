import { describe, expect, it } from 'vitest';
import { isOutside, toStored } from './files';

describe('file paths in the body', () => {
  it('a file inside the workspace is written as a relative path, so others open it correctly', () => {
    expect(toStored('/ws/data/a b.json', '/ws')).toBe('data/a b.json');
    expect(toStored('C:\\ws\\data\\a.json', 'C:\\ws')).toBe('data/a.json');
  });

  it('an outside file keeps its path', () => {
    expect(toStored('/other/a.json', '/ws')).toBe('/other/a.json');
    expect(toStored('/ws-old/a.json', '/ws')).toBe('/ws-old/a.json');
  });

  it('recognizes files outside the workspace', () => {
    expect(isOutside('/other/a.json', '/ws')).toBe(true);
    expect(isOutside('../a.json', '/ws')).toBe(true);
    expect(isOutside('data/../../a.json', '/ws')).toBe(true);
    expect(isOutside('D:\\a.json', 'C:\\ws')).toBe(true);
  });

  it('no false alarm for files inside, or paths still holding variables', () => {
    expect(isOutside('data/a.json', '/ws')).toBe(false);
    expect(isOutside('data/../a.json', '/ws')).toBe(false);
    expect(isOutside('/ws/a.json', '/ws')).toBe(false);
    expect(isOutside('{{folder}}/a.json', '/ws')).toBe(false);
    expect(isOutside('', '/ws')).toBe(false);
  });
});

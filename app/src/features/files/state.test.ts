import { beforeEach, describe, expect, it } from 'vitest';
import { recall } from '@/state/memory';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { forget, keep, load, save, type, useFiles } from './state';

const PATH = 'collections/kho/don.yaml';
const now = () => useFiles.getState().open[PATH];

function open(text = 'name: cũ\n', revision = '1') {
  const disk = { text, revision };
  const engine = fakeEngine({
    'file.read': () => ({ path: PATH, ...disk }),
    'file.save': ({ text }) => {
      Object.assign(disk, { text, revision: '9' });
      return { revision: '9' };
    },
  });
  fillWorld([]);
  return { engine, disk };
}

/** Như tải lại trang: những gì đang mở mất hết, chỉ còn thứ đã được nhớ. */
const reload = () => useFiles.setState({ open: {} });

beforeEach(() => {
  forget(PATH);
  reload();
});

describe('khung sửa file thô', () => {
  it('chữ chưa lưu còn nguyên sau khi tải lại trang', async () => {
    open();
    await load(PATH);
    type(PATH, 'name: mới 😀\n');
    keep(PATH, 'name: mới 😀\n');
    reload();
    await load(PATH);
    expect(now()).toMatchObject({ text: 'name: mới 😀\n', saved: 'name: cũ\n', outside: false });
  });

  it('file đổi trên đĩa trong lúc app tắt thì báo chứ không ghi đè', async () => {
    const { disk } = open();
    await load(PATH);
    type(PATH, 'a');
    keep(PATH, 'a');
    reload();
    Object.assign(disk, { text: 'b', revision: '2' });
    await load(PATH);
    expect(now()).toMatchObject({ text: 'a', saved: 'b', revision: '1', outside: true });
  });

  it('có giá trị bí mật thì không nhớ lại, lưu xong hay bỏ đi cũng vậy', async () => {
    open();
    await load(PATH);
    const kept = () => recall(`file ${PATH}`, null);
    type(PATH, 'a');
    keep(PATH, 'a');
    expect(kept()).not.toBeNull();
    type(PATH, 'value: lo');
    keep(PATH, null);
    expect(kept()).toBeNull();

    keep(PATH, 'a');
    await save(PATH);
    expect(kept()).toBeNull();
    type(PATH, 'b');
    keep(PATH, 'b');
    await load(PATH, true);
    expect(kept()).toBeNull();
    keep(PATH, 'b');
    forget(PATH);
    expect(kept()).toBeNull();
  });
});

import { SearchQuery } from '@codemirror/search';
import { EditorState } from '@codemirror/state';
import { describe, expect, it } from 'vitest';
import { hits, likeCase, roleAt, swapFor } from './matches';

const json = '{ "name": "name of it", "id": {{id}} // name\n}';

describe('tìm trong khung soạn', () => {
  it('phân biệt tên trường với giá trị', () => {
    const { doc } = EditorState.create({ doc: json });
    const at = [...json.matchAll(/name/g)].map(({ index }) => roleAt(doc, index, index + 4));
    expect(at).toEqual(['keys', 'values', null]);
  });

  it.each([
    ['NAME', 'title', 'TITLE'],
    ['Name', 'title', 'Title'],
    ['name', 'Title', 'title'],
    ['userName', 'userTitle', 'userTitle'],
  ])('giữ kiểu hoa thường của %s', (old, next, out) => {
    expect(likeCase(old, next)).toBe(out);
  });

  it('thay bằng biểu thức dùng được nhóm và xuống dòng', () => {
    const state = EditorState.create({ doc: 'a=1' });
    const query = new SearchQuery({ search: '(\\w)=(\\d)', replace: '$2\\n$1$$', regexp: true });
    const [hit] = hits(state, query);
    expect(hit && swapFor(state, hit, query, false)).toBe('1\na$');
  });

  it('biểu thức hỏng thì không có chỗ khớp nào thay vì ném lỗi', () => {
    const state = EditorState.create({ doc: 'a(' });
    expect(hits(state, new SearchQuery({ search: 'a(', regexp: true }))).toEqual([]);
  });
});

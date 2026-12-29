import { SearchQuery } from '@codemirror/search';
import { EditorState } from '@codemirror/state';
import { describe, expect, it } from 'vitest';
import { hits, likeCase, roleAt, swapFor } from './matches';

const json = '{ "name": "name of it", "id": {{id}} // name\n}';

describe('searching in an editor', () => {
  it('tells field names from values', () => {
    const { doc } = EditorState.create({ doc: json });
    const at = [...json.matchAll(/name/g)].map(({ index }) => roleAt(doc, index, index + 4));
    expect(at).toEqual(['keys', 'values', null]);
  });

  it.each([
    ['NAME', 'title', 'TITLE'],
    ['Name', 'title', 'Title'],
    ['name', 'Title', 'title'],
    ['userName', 'userTitle', 'userTitle'],
  ])('keeps the casing of %s', (old, next, out) => {
    expect(likeCase(old, next)).toBe(out);
  });

  it('replacing with a regular expression can use groups and line breaks', () => {
    const state = EditorState.create({ doc: 'a=1' });
    const query = new SearchQuery({ search: '(\\w)=(\\d)', replace: '$2\\n$1$$', regexp: true });
    const [hit] = hits(state, query);
    expect(hit && swapFor(state, hit, query, false)).toBe('1\na$');
  });

  it('a broken expression gives no matches instead of throwing', () => {
    const state = EditorState.create({ doc: 'a(' });
    expect(hits(state, new SearchQuery({ search: 'a(', regexp: true }))).toEqual([]);
  });
});

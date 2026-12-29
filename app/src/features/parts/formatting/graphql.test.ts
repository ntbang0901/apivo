import { describe, expect, it } from 'vitest';
import { prettyGraphql } from './graphql';
import { layoutChanges } from './layout';

const pretty = (text: string) => {
  const next = prettyGraphql(text, '  ');
  expect(layoutChanges(text, next)).not.toBeNull();
  expect(prettyGraphql(next, '  ')).toBe(next);
  return next;
};

describe('formatting GraphQL queries', () => {
  it('one field per line, arguments on one line', () => {
    expect(
      pretty('query Sach($id:ID!,$n:[Int!]=[1,2]){book(id:$id){title author:writer{name} tags}}'),
    ).toBe(
      [
        'query Sach($id: ID!, $n: [Int!] = [1, 2]) {',
        '  book(id: $id) {',
        '    title',
        '    author: writer {',
        '      name',
        '    }',
        '    tags',
        '  }',
        '}',
      ].join('\n'),
    );
  });

  it('keeps comments, fragments, directives and line breaks the user put', () => {
    const text = [
      '# đầu file',
      'query(',
      '$a: Int',
      '$b: Boolean',
      '){',
      '  list(where:{a:$a}) @include(if:$b){ ...Phan   ... on Sach{id} # cuối rows',
      '',
      '  total }}',
      'fragment Phan on Sach{id}',
    ].join('\n');
    expect(pretty(text)).toBe(
      [
        '# đầu file',
        'query(',
        '  $a: Int',
        '  $b: Boolean',
        ') {',
        '  list(where: { a: $a }) @include(if: $b) {',
        '    ...Phan',
        '    ... on Sach {',
        '      id',
        '    } # cuối rows',
        '',
        '    total',
        '  }',
        '}',
        '',
        'fragment Phan on Sach {',
        '  id',
        '}',
      ].join('\n'),
    );
  });

  it('{{…}} variables, strings and numbers stay exactly as written', () => {
    const text = '{a(id:{{ id }},x:-1.5e3,s:"a  {b}  # c",k:"""\n  x   y\n""",u:{{n}}0){b}}';
    const next = pretty(text);
    for (const part of ['{{ id }}', '-1.5e3', '"a  {b}  # c"', '"""\n  x   y\n"""', '{{n}}0']) {
      expect(next).toContain(part);
    }
  });

  it.each([
    ['{ a { b }', 1, 10],
    ['{ a }\n}', 2, 1],
    ['{ a(x: "dở) }', 1, 8],
  ])('points out the syntax error: %j', (text, line, column) => {
    expect(() => prettyGraphql(text, '  ')).toThrowError(
      expect.objectContaining({ detail: { line, column } }),
    );
  });
});

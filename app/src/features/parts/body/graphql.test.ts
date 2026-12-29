import { describe, expect, it } from 'vitest';
import { operationNames } from './graphql';

describe('operation names in a GraphQL document', () => {
  it('takes query, mutation and subscription names in order', () => {
    const query = 'query A { a } mutation B($x: Int) { b(x: $x) }\nsubscription  C{c}';
    expect(operationNames(query)).toEqual(['A', 'B', 'C']);
  });

  it('skips unnamed operations, and words inside comments or strings', () => {
    const query = '# query Hidden { a }\n{ a(text: "query Fake {") }\nquery { b }';
    expect(operationNames(query)).toEqual([]);
  });

  it('skips fields named like keywords', () => {
    expect(operationNames('query A { query name mutation other }')).toEqual(['A']);
  });
});

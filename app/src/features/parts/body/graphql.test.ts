import { describe, expect, it } from 'vitest';
import { operationNames } from './graphql';

describe('tên các thao tác trong một tài liệu GraphQL', () => {
  it('lấy tên của query, mutation và subscription theo thứ tự', () => {
    const query = 'query A { a } mutation B($x: Int) { b(x: $x) }\nsubscription  C{c}';
    expect(operationNames(query)).toEqual(['A', 'B', 'C']);
  });

  it('bỏ qua thao tác không tên, và những chữ nằm trong ghi chú hay chuỗi', () => {
    const query = '# query Hidden { a }\n{ a(text: "query Fake {") }\nquery { b }';
    expect(operationNames(query)).toEqual([]);
  });

  it('bỏ qua trường trùng tên với từ khóa', () => {
    expect(operationNames('query A { query name mutation other }')).toEqual(['A']);
  });
});

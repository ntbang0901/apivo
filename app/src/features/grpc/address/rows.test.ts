import { describe, expect, it } from 'vitest';
import { definitionView, method } from '../../../../tests/grpc';
import { rowsOf } from './rows';

const service = (name: string, methods: string[]) => ({
  name,
  comment: '',
  methods: methods.map((one) => method(one, { path: `${name}/${one}` })),
});
const view = definitionView({
  services: [
    service('big.S1', ['M9', 'M99']),
    service('big.S199', ['M0', 'M1']),
    service('shop.Orders', ['Create', 'CreateMany']),
  ],
});
const found = (query: string, chosen = '') => {
  const { methods, best } = rowsOf(view, query, chosen);
  return { paths: methods.map(({ path }) => path), best: methods[best]?.path };
};

describe('the method list', () => {
  it('with a clear match, scattered matches are not mixed in', () => {
    expect(found('s199').paths).toEqual(['big.S199/M0', 'big.S199/M1']);
  });

  it('preselects the best match, not the first method', () => {
    expect(found('m1')).toMatchObject({ best: 'big.S199/M1' });
  });

  it("with no search it preselects the request's method", () => {
    expect(found('', 'shop.Orders/Create')).toMatchObject({ best: 'shop.Orders/Create' });
    expect(found('', 'khong.Co/Gi')).toMatchObject({ best: 'big.S1/M9' });
  });
});

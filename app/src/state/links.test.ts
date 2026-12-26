import { afterEach, expect, test } from 'vitest';
import { fakeEngine } from '../../tests/engine';
import { fillKnown, known, opened } from '../../tests/workspaces';
import { fillWorld } from '../../tests/world';
import { blankCollection } from './blank';
import { linkTo, openLink, parseLink, useOpenedLink } from './links';
import { useSession } from './session';

const here = opened('ở-đây');

afterEach(() => useOpenedLink.setState({ link: null }));

test('link chép ra đọc lại được, kể cả khi ID có dấu', () => {
  useSession.setState({ workspace: here });
  expect(parseLink(`  ${linkTo('a&b')}\n`)).toEqual({
    workspace: 'ở-đây',
    item: 'a&b',
    example: null,
  });
  expect(parseLink(linkTo('a', 'mẫu') ?? '')).toMatchObject({ item: 'a', example: 'mẫu' });
});

test.each([
  's1post://open/?workspace=w&item=a',
  'S1POST://OPEN?workspace=w&item=a',
  '<s1post://open?workspace=w&item=a>',
])('%j vẫn đọc được, vì ứng dụng khác hay viết lại link', (text) =>
  expect(parseLink(text)).toEqual({ workspace: 'w', item: 'a', example: null }),
);

test.each(['', 'https://a.test/open?workspace=a&item=b', 's1post://open?item=b', 's1post://open?'])(
  '%j không phải link của app',
  (text) => expect(parseLink(text)).toBeNull(),
);

test('link tới thứ không còn hoặc workspace lạ thì không mở gì', async () => {
  fakeEngine();
  fillKnown([known('ở-đây')]);
  fillWorld([{ id: 'bo', doc: { kind: 'collection', ...blankCollection('API') } }]);
  useSession.setState({ workspace: here });
  expect(await openLink(linkTo('mat') ?? '')).toBe(false);
  expect(await openLink('s1post://open?workspace=la&item=bo')).toBe(false);
  expect(useOpenedLink.getState().link).toBeNull();
  expect(await openLink(linkTo('bo') ?? '')).toBe(true);
  expect(useOpenedLink.getState().link?.item).toBe('bo');
});

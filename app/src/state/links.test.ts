import { afterEach, expect, test } from 'vitest';
import { fakeEngine } from '../../tests/engine';
import { fillKnown, known, opened } from '../../tests/workspaces';
import { fillWorld } from '../../tests/world';
import { blankCollection } from './blank';
import { linkTo, openLink, parseLink, useOpenedLink } from './links';
import { useSession } from './session';

const here = opened('ở-đây');

afterEach(() => useOpenedLink.setState({ link: null }));

test('a copied link reads back, even with accented IDs', () => {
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
])('%j still reads, since other apps often rewrite links', (text) =>
  expect(parseLink(text)).toEqual({ workspace: 'w', item: 'a', example: null }),
);

test.each(['', 'https://a.test/open?workspace=a&item=b', 's1post://open?item=b', 's1post://open?'])(
  '%j is not an app link',
  (text) => expect(parseLink(text)).toBeNull(),
);

test('a link to something gone or an unknown workspace opens nothing', async () => {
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

import { afterEach, expect, it } from 'vitest';
import { FEATURES } from '@/features';
import { addVietnamese, setLanguage, vietnameseOf } from '@/i18n';
import { roleName } from './words';

afterEach(() => setLanguage('en'));

it('keeps the names of roles in English, the same on every screen', () => {
  const roles = ['owner', 'teamManager', 'admin', 'developer', 'editor', 'viewer'];
  const english = roles.map(roleName);
  for (const { vietnamese } of FEATURES) addVietnamese(vietnamese ?? {});
  setLanguage('vi');
  // The other "Editor" of the app, the one text is written in, is translated.
  expect(vietnameseOf('Editor')).toBe('Soạn thảo');
  expect(roles.map(roleName)).toEqual(english);
});

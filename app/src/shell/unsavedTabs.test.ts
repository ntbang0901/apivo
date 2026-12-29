import { act, renderHook } from '@testing-library/react';
import { beforeEach, expect, test } from 'vitest';
import { blankRequest } from '@/state/blank';
import { editDoc } from '@/state/docs';
import { editExample } from '@/state/examples';
import { EMPTY, type TabData, useTabs } from '@/state/tabs';
import { fakeEngine } from '../../tests/engine';
import { exampleOf } from '../../tests/examples';
import { fillWorld } from '../../tests/world';
import { isUnsavedTab, useUnsavedCount } from './unsavedTabs';

const request: TabData = { type: 'item', id: 'saved' };
const example: TabData = { type: 'example', id: 'ok' };

const show = (data: TabData[]) => {
  const tabs = data.map((tab) => ({ id: `${tab.type}:${tab.id}`, data: tab }));
  useTabs.setState({ model: { ...EMPTY, root: { type: 'tabset', id: 'main', tabs } } });
};

beforeEach(() => {
  fakeEngine();
  const doc = { kind: 'request' as const, ...blankRequest({ examples: [exampleOf('ok')] }) };
  fillWorld([{ id: 'saved', open: true, doc }]);
});

test('a half-edited example counts as unsaved', () => {
  show([example]);
  const { result } = renderHook(useUnsavedCount);
  expect(result.current).toBe(0);
  act(() => editExample('ok', { name: 'Còn hàng' }));
  expect(result.current).toBe(1);
  expect(isUnsavedTab(example)).toBe(true);
});

test('a request and its example both open count once', () => {
  show([request, example, { type: 'settings', id: 'settings' }]);
  const { result } = renderHook(useUnsavedCount);
  act(() => editDoc<'request'>('saved', { url: 'https://a.test' }));
  expect(result.current).toBe(1);
});

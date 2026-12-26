import { render, waitFor } from '@testing-library/react';
import { expect, test, vi } from 'vitest';
import type { ViewInfo } from '@/engine/api';
import { useSettings } from '@/state/settings';
import { fakeEngine } from '../../../../../tests/engine';
import { appSettings } from '../../../../../tests/world';
import { BodyText } from '../bodyText';
import { TextPane } from './TextPane';

test('body chỉ có dấu cách làm đẹp ra chữ rỗng, không có phần nào để đọc', async () => {
  useSettings.setState(appSettings());
  const engine = fakeEngine();
  const view = { id: 'a', contentType: '', jsonFirst: false };
  const text = BodyText.ofView('rỗng', view, { parts: 0, length: 0 } as ViewInfo);
  const ready = vi.fn();
  render(
    <TextPane
      label="Body"
      text={text}
      shown={64}
      language="json"
      wrap={false}
      onPlace={() => {}}
      onLink={() => {}}
      onReady={ready}
      ref={null}
    />,
  );
  await waitFor(() => expect(ready).toHaveBeenCalled());
  expect(engine.paramsOf('response.part')).toEqual([]);
});

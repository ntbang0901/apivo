import type { EditorView } from '@codemirror/view';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { createRef } from 'react';
import { expect, test } from 'vitest';
import type { ViewInfo } from '@/engine/api';
import { useSettings } from '@/state/settings';
import { fakeEngine } from '../../../../../tests/engine';
import { appSettings } from '../../../../../tests/world';
import { BodyText } from '../bodyText';
import type { Body } from '../useBody';
import { TextView } from './TextView';

test('body dài đã được yêu cầu tô màu thì tab dựng lại vẫn tô, body khác thì hỏi lại', async () => {
  useSettings.setState(appSettings());
  fakeEngine({ 'response.part': () => '{}' });
  const show = (id: string) => {
    const view = { id, contentType: '', jsonFirst: false };
    const info = { kind: 'json', parts: 1, length: 30_000_000 } as ViewInfo;
    const text = BodyText.ofView(id, view, info);
    const body = { wanted: { view, xpath: null }, info, text, isFromView: false } as Body;
    return render(<TextView id="tab" body={body} view={createRef<EditorView | null>()} />);
  };
  const ask = () => screen.queryByRole('button', { name: 'Vẫn tô màu' });

  const first = show('một');
  await userEvent.click(screen.getByRole('button', { name: 'Vẫn tô màu' }));
  expect(ask()).toBeNull();
  first.unmount();

  const second = show('một');
  expect(ask()).toBeNull();
  second.unmount();
  show('hai');
  expect(ask()).not.toBeNull();
});

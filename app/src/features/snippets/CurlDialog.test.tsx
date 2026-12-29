import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';
import type { CurlNote, RequestDoc, SnippetTarget } from '@/engine/api';
import { EngineError } from '@/engine/client';
import { blankRequest } from '@/state/blank';
import { useDocs } from '@/state/docs';
import { fillMemory, recall } from '@/state/memory';
import { DialogHost } from '@/ui/dialogs';
import { type FakeEngine, fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { openCurlConverter } from './CurlDialog';

const target = (id: string, language: string, library: string): SnippetTarget => ({
  id,
  language,
  library,
  highlight: 'text',
  options: [{ id: 'multiLine', type: 'toggle', default: true }],
});

let parsed: { requests: RequestDoc[]; notes: CurlNote[] };
let engine: FakeEngine;

beforeEach(() => {
  parsed = { requests: [blankRequest({ method: 'POST', url: 'https://a.test/đơn' })], notes: [] };
  fillWorld();
  fillMemory({ app: {}, workspace: {} });
  engine = fakeEngine({
    'curl.parse': ({ text }) => {
      if (text.includes('hỏng')) {
        const message = 'line 1, column 6: dấu nháy chưa đóng';
        throw new EngineError({ code: 'refused', message, detail: null });
      }
      return parsed;
    },
    'snippet.targets': () => [
      target('curl', 'Shell', 'cURL'),
      target('python-requests', 'Python', 'Requests'),
      target('go-http', 'Go', 'net/http'),
    ],
    'snippet.create': ({ target, request }) => ({
      code: `${target} gọi ${request.doc.url}`,
      notes: [],
      blank: false,
    }),
  });
  render(<DialogHost />);
});

const command = () => screen.findByRole('textbox', { name: 'cURL command' });
const code = () => screen.getByRole('textbox', { name: 'Code for the request' });

async function paste(text: string): Promise<void> {
  await userEvent.click(await command());
  await userEvent.paste(text);
}

describe('turning a cURL command into code', () => {
  it('pasting gives code, with values exactly as in the command and nothing from the workspace', async () => {
    void openCurlConverter();
    await waitFor(async () => expect(await command()).toHaveFocus());
    expect(screen.getByText('The code will show up here')).toBeVisible();
    await paste("curl https://a.test/đơn -H 'Authorization: Bearer abc'");
    await waitFor(() => expect(code()).toHaveTextContent('python-requests gọi https://a.test/đơn'));
    const sent = engine.paramsOf('snippet.create').at(-1);
    expect(sent).toMatchObject({ resolve: false, secrets: true });
    expect(Object.keys(sent?.request ?? {})).toEqual(['doc']);
    expect(sent?.request.doc.settings.useCookies).toBe(false);

    expect(screen.queryByText(/contains secret values/)).toBeNull();
    await userEvent.click(screen.getByRole('button', { name: 'Code style' }));
    await screen.findByRole('switch', { name: 'Split over several lines' });
    expect(screen.queryByRole('switch', { name: 'Include secret values' })).toBeNull();
    expect(screen.queryByRole('switch', { name: 'Replace variables with values' })).toBeNull();
  });

  it("remembers its own language without changing the Code panel's", async () => {
    void openCurlConverter('curl a.test');
    await waitFor(() => expect(code()).toHaveTextContent('python-requests'));
    await userEvent.click(screen.getByRole('combobox', { name: 'Code language' }));
    await userEvent.click(await screen.findByRole('option', { name: 'net/http' }));
    await waitFor(() => expect(code()).toHaveTextContent('go-http'));
    expect(recall('curl target', '', 'app')).toBe('go-http');
    expect(recall('snippet target', 'chưa đổi', 'app')).toBe('chưa đổi');
  });

  it('a wrong command says where, while the code of the last good one stays', async () => {
    void openCurlConverter('curl a.test');
    await waitFor(() => expect(code()).toHaveTextContent('gọi https://a.test/đơn'));
    await userEvent.type(await command(), ' hỏng');
    expect(await screen.findByRole('alert')).toHaveTextContent(
      'Line 1, column 6: dấu nháy chưa đóng',
    );
    expect(code()).toHaveTextContent('gọi https://a.test/đơn');
    expect(
      screen.getByRole('button', { name: 'Create a request from the cURL command' }),
    ).toBeDisabled();
  });

  it('several commands can be viewed one by one', async () => {
    parsed.requests = ['một', 'hai'].map((name) => blankRequest({ url: `https://${name}.test` }));
    void openCurlConverter('curl một.test; curl hai.test');
    await waitFor(() => expect(code()).toHaveTextContent('gọi https://một.test'));
    await userEvent.click(screen.getByRole('combobox', { name: 'Command shown' }));
    await userEvent.click(await screen.findByRole('option', { name: '2. GET https://hai.test' }));
    await waitFor(() => expect(code()).toHaveTextContent('gọi https://hai.test'));
  });

  it('what could not convert shows beside the command', async () => {
    parsed.notes = [{ place: 'lệnh 2', text: 'bỏ qua cờ --proxy' }];
    void openCurlConverter('curl a.test');
    expect(await screen.findByRole('status')).toHaveTextContent('Lệnh 2: bỏ qua cờ --proxy');
  });

  it('a request can be created from the command being viewed, then the dialog closes', async () => {
    void openCurlConverter('curl a.test');
    const dialog = await screen.findByRole('dialog', { name: 'Convert a cURL command to code' });
    const make = within(dialog).getByRole('button', {
      name: 'Create a request from the cURL command',
    });
    await waitFor(() => expect(make).toBeEnabled());
    await userEvent.click(make);
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    const [made] = Object.values(useDocs.getState().docs);
    expect(made?.doc).toMatchObject({ method: 'POST', url: 'https://a.test/đơn' });
  });
});

import { act, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type {
  Compose,
  SnippetParams,
  SnippetTarget,
  SnippetView as View,
  VisibleVariable,
} from '@/engine/api';
import { platform } from '@/platform';
import { blankRequest } from '@/state/blank';
import { fillMemory, recall } from '@/state/memory';
import { ToastHost } from '@/ui/toast';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { copyAsCurl } from './copyCurl';
import { SnippetView } from './SnippetView';

const target = (id: string, language: string, library: string): SnippetTarget => ({
  id,
  language,
  library,
  highlight: 'shell',
  options: [
    { id: 'multiLine', type: 'toggle', default: true },
    { id: 'indentCount', type: 'number', default: 2, max: 8 },
    { id: 'timeout', type: 'number', default: 0, max: 3_600_000 },
  ],
});
const TARGETS = [
  target('curl', 'Shell', 'cURL'),
  target('js-fetch', 'JavaScript', 'fetch'),
  target('js-jquery', 'JavaScript', 'jQuery'),
  target('apivo', 'Shell', 'apivo'),
];
const compose = (url: string): Compose => {
  const { ...doc } = blankRequest({ name: 'Thử', url });
  return { doc };
};

function start(write: (params: SnippetParams) => Partial<View> | Promise<Partial<View>>) {
  return fakeEngine({
    'snippet.targets': () => TARGETS,
    'snippet.create': async (params) => ({
      code: '',
      notes: [],
      blank: false,
      ...(await write(params)),
    }),
  });
}

const code = () => screen.getByRole('textbox', { name: 'Code for the request' });

describe('the Code panel', () => {
  beforeEach(() => {
    fillWorld();
    fillMemory({ app: {}, workspace: {} });
  });

  it('remembers the chosen language and can be found by abbreviation', async () => {
    const engine = start(({ target }) => ({ code: `mã ${target}` }));
    const user = userEvent.setup();
    render(<SnippetView request={compose('a.vn')} />);
    await waitFor(() => expect(code()).toHaveTextContent('mã curl'));

    await user.click(screen.getByRole('combobox', { name: 'Code language' }));
    await user.type(await screen.findByPlaceholderText('Find a language or library'), 'js fet');
    await waitFor(() => expect(screen.getAllByRole('option')).toHaveLength(1));
    await user.keyboard('{Enter}');

    await waitFor(() => expect(code()).toHaveTextContent('mã js-fetch'));
    expect(recall('snippet target', '', 'app')).toBe('js-fetch');
    expect(engine.paramsOf('snippet.create').at(-1)).toMatchObject({
      target: 'js-fetch',
      resolve: true,
      secrets: false,
    });
  });

  it('typing continuously rewrites once, keeping the old code while waiting', async () => {
    const engine = start(({ request }) => ({ code: `gọi ${request.doc.url}` }));
    const { rerender } = render(<SnippetView request={compose('a')} />);
    await waitFor(() => expect(code()).toHaveTextContent('gọi a'));
    for (const url of ['ab', 'abc', 'abcd']) rerender(<SnippetView request={compose(url)} />);
    expect(code()).toHaveTextContent('gọi a');
    await waitFor(() => expect(code()).toHaveTextContent('gọi abcd'));
    expect(engine.paramsOf('snippet.create')).toHaveLength(2);
  });

  it('pressing copy right after editing copies the new version, not the one still shown', async () => {
    const copy = vi.spyOn(platform, 'copy').mockResolvedValue();
    start(({ request }) => ({ code: `gọi ${request.doc.url}` }));
    const { rerender } = render(<SnippetView request={compose('a')} />);
    await waitFor(() => expect(code()).toHaveTextContent('gọi a'));
    rerender(<SnippetView request={compose('b')} />);
    expect(code()).toHaveTextContent('gọi a');
    await userEvent.click(screen.getByRole('button', { name: 'Copy code' }));
    expect(copy).toHaveBeenCalledExactlyOnceWith('gọi b');
  });

  it('names the hidden variables, and turning secrets off removes them from the code at once', async () => {
    let release = () => {};
    let calls = 0;
    start(async ({ secrets }) => {
      calls += 1;
      if (calls === 3) await new Promise<void>((done) => (release = done));
      return secrets
        ? { code: 'Bearer bi-mat' }
        : { code: 'Bearer {{token}}', notes: [{ kind: 'secrets', names: ['token'] }] };
    });
    const user = userEvent.setup();
    render(<SnippetView request={compose('a')} />);
    expect(await screen.findByText('Secret variables are left as names: {{token}}.')).toBeVisible();

    await user.click(screen.getByRole('button', { name: 'Include secret values' }));
    expect(await screen.findByText(/This code contains secret values/)).toBeVisible();
    await waitFor(() => expect(code()).toHaveTextContent('Bearer bi-mat'));

    await user.click(screen.getByRole('button', { name: 'Hide them' }));
    expect(screen.queryByText(/bi-mat/)).toBeNull();
    await waitFor(() => expect(calls).toBe(3));
    act(release);
    await waitFor(() => expect(code()).toHaveTextContent('Bearer {{token}}'));
  });

  it("each language's style is remembered separately, and returning to default forgets it", async () => {
    const engine = start(() => ({ code: 'x' }));
    const user = userEvent.setup();
    render(<SnippetView request={compose('a')} />);
    await user.click(await screen.findByRole('button', { name: 'Code style' }));
    const lines = await screen.findByRole('switch', { name: 'Split over several lines' });
    await user.click(lines);
    await waitFor(() =>
      expect(engine.paramsOf('snippet.create').at(-1)?.options).toEqual({ multiLine: false }),
    );
    expect(recall('snippet styles', {}, 'app')).toEqual({ curl: { multiLine: false } });
    await user.click(lines);
    expect(recall('snippet styles', {}, 'app')).toEqual({ curl: {} });
  });

  it('an engine error says why and can be retried', async () => {
    let isBroken = true;
    start(() => {
      if (isBroken) throw new Error('đĩa đã đầy');
      return { code: 'xong' };
    });
    render(<SnippetView request={compose('a')} />);
    expect(await screen.findByText('Đĩa đã đầy')).toBeVisible();
    isBroken = false;
    await userEvent.click(screen.getByRole('button', { name: 'Try again' }));
    await waitFor(() => expect(code()).toHaveTextContent('xong'));
  });

  it('a file inside the request says to save it to the machine first and points where', async () => {
    start(() => ({ code: 'x', notes: [{ kind: 'embedded', names: ['thẻ.png', 'b.txt'] }] }));
    render(<SnippetView request={compose('a')} />);
    const note = await screen.findByText(/thẻ\.png, b\.txt is kept inside the request/);
    expect(note).toHaveTextContent('Body tab');
  });

  it('with no file chosen it says which placeholder path the code writes', async () => {
    let names = ['đơn', 'ảnh'];
    start(() => ({ code: 'x', notes: [{ kind: 'unchosen', names }] }));
    const { rerender } = render(<SnippetView request={compose('a')} />);
    const note = await screen.findByText(/No file is chosen for "đơn", "ảnh"/);
    expect(note).toHaveTextContent('/path/to/file');
    names = [];
    rerender(<SnippetView request={compose('b')} />);
    expect(await screen.findByText(/No file is chosen for the body/)).toHaveTextContent(
      '/path/to/file',
    );
  });

  it('the time limit is typed in seconds while the engine takes milliseconds', async () => {
    fillMemory({ app: { 'snippet styles': { curl: { timeout: 2000 } } }, workspace: {} });
    start(() => ({ code: 'x' }));
    render(<SnippetView request={compose('a')} />);
    await userEvent.click(await screen.findByRole('button', { name: 'Code style' }));
    const field = screen.getByRole('textbox', { name: 'Time limit, in seconds' });
    expect(field).toHaveValue('2');
    await userEvent.clear(field);
    await userEvent.type(field, '1,5');
    expect(field).toHaveValue('1,5');
    expect(recall('snippet styles', {}, 'app')).toEqual({ curl: { timeout: 1500 } });
    await userEvent.tab();
    expect(field).toHaveValue('1.5');
  });

  it('a language and style chosen under the earlier name of the app are kept', async () => {
    const styles = { s1post: { multiLine: false } };
    fillMemory({ app: { 'snippet target': 's1post', 'snippet styles': styles }, workspace: {} });
    const engine = start(() => ({ code: 'apivo send GET a' }));
    render(<SnippetView request={compose('a')} variables={[]} />);
    await waitFor(() => expect(code()).toHaveTextContent('apivo send GET a'));
    expect(engine.paramsOf('snippet.create').at(-1)).toMatchObject({
      target: 'apivo',
      options: { multiLine: false },
    });
  });

  it('variables left in the code are highlighted like elsewhere', async () => {
    start(() => ({ code: "curl '{{host}}/a'" }));
    const host = { name: 'host', value: 'a.test', secret: false } as VisibleVariable;
    render(<SnippetView request={compose('a')} variables={[host]} />);
    await waitFor(() => expect(code()).toHaveTextContent('{{host}}'));
    expect(code().querySelector('[data-variable="host"]')).toHaveTextContent('{{host}}');
  });

  it('a request with no address says what to do', async () => {
    start(() => ({ blank: true }));
    render(<SnippetView request={compose('')} />);
    expect(await screen.findByText('The request has no URL yet')).toBeVisible();
    expect(screen.getByRole('button', { name: 'Copy code' })).toBeDisabled();
  });
});

describe('Copy as cURL', () => {
  it('uses the chosen style, never includes secrets, and says what is missing', async () => {
    const doc = { kind: 'request' as const, ...blankRequest({ name: 'Thử', url: 'a.vn' }) };
    fillWorld([{ id: 'r', doc, open: true }]);
    fillMemory({ app: { 'snippet styles': { curl: { multiLine: false } } }, workspace: {} });
    const copy = vi.spyOn(platform, 'copy').mockResolvedValue();
    const engine = start(() => ({
      code: "curl 'a.vn'",
      notes: [
        { kind: 'secrets', names: ['token'] },
        { kind: 'cookies', names: ['phien'] },
      ],
    }));
    render(<ToastHost />);
    await act(() => copyAsCurl('r'));
    expect(copy).toHaveBeenCalledWith("curl 'a.vn'");
    expect(engine.paramsOf('snippet.create')).toEqual([
      expect.objectContaining({ target: 'curl', options: { multiLine: false }, secrets: false }),
    ]);
    const words = await screen.findByText(/Secret variables are left as names: \{\{token\}\}\./);
    expect(words).toHaveTextContent('the app adds saved cookies: phien.');
  });
});

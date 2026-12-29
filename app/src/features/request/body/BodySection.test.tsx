import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import type { BodyDoc } from '@/engine/api';
import { EngineError } from '@/engine/client';
import { blankBody, blankRequest } from '@/state/blank';
import { docOf, editDoc } from '@/state/docs';
import { fillMemory } from '@/state/memory';
import { ToastHost } from '@/ui/toast';
import { fakeEngine } from '../../../../tests/engine';
import { fillWorld } from '../../../../tests/world';
import { BodySection } from './BodySection';

function open(body: Partial<BodyDoc>, format: (text: string) => string = (text) => text) {
  const engine = fakeEngine({
    'item.lineage': () => [],
    'variables.visible': () => [],
    'variables.dynamic': () => [],
    'text.format': ({ text }) => format(text),
  });
  const doc = blankRequest({ method: 'POST', body: { ...blankBody(), ...body } });
  fillWorld([{ id: 'add', open: true, doc: { kind: 'request', ...doc } }]);
  render(
    <>
      <BodySection id="add" />
      <ToastHost />
    </>,
  );
  return engine;
}

const text = () => {
  const doc = docOf('add')?.doc;
  return doc?.kind === 'request' ? doc.body.text : null;
};

describe('BodySection', () => {
  it('formats JSON with the indent chosen in settings', async () => {
    const engine = open({ type: 'json', text: '{"a":1}' }, () => '{\n  "a": 1\n}');
    await userEvent.click(screen.getByRole('button', { name: 'Format' }));
    await vi.waitFor(() => expect(text()).toBe('{\n  "a": 1\n}'));
    expect(engine.paramsOf('text.format')).toEqual([
      { text: '{"a":1}', kind: 'json', indent: '    ' },
    ]);
  });

  it('on a syntax error the text stays and says where', async () => {
    open({ type: 'json', text: '{"a":}' }, () => {
      throw new EngineError({
        code: 'refused',
        message: 'line 1, column 6: thiếu giá trị',
        detail: null,
      });
    });
    await userEvent.click(screen.getByRole('button', { name: 'Format' }));
    expect(await screen.findByRole('alertdialog', { hidden: true })).toHaveTextContent(
      'Line 1, column 6: thiếu giá trị',
    );
    expect(text()).toBe('{"a":}');
  });

  it('broken JSON copied from chat gets a hint and a one-button fix', async () => {
    open({ type: 'json', text: '{\n  “tên”: “Bưởi”,\n}' });
    expect(await screen.findByText(/The JSON has 3 problems/)).toBeVisible();
    await userEvent.click(screen.getByRole('button', { name: 'Go to line 2' }));
    expect(document.activeElement).toHaveClass('cm-content');
    await userEvent.click(screen.getByRole('button', { name: 'Fix it' }));
    expect(text()).toBe('{\n  "tên": "Bưởi"\n}');
    await vi.waitFor(() => expect(screen.queryByText(/The JSON has/)).toBeNull());
  });

  it('with a single flaw it says exactly what', async () => {
    open({ type: 'json', text: '{\n  "a": 1,\n}' });
    expect(await screen.findByText(/^Line 2: Extra comma/)).toBeVisible();
  });

  it('does not offer to format what cannot be formatted', () => {
    open({ type: 'text', text: 'chào' });
    expect(screen.queryByRole('button', { name: 'Format' })).not.toBeInTheDocument();
  });
});

describe('body types', () => {
  const kind = () => {
    const doc = docOf('add')?.doc;
    return doc?.kind === 'request' ? doc.body.type : null;
  };

  it('choosing raw gives JSON the first time, then remembers the last language', async () => {
    const user = userEvent.setup();
    open({ type: 'none' });
    await user.click(screen.getByRole('radio', { name: 'raw' }));
    expect(kind()).toBe('json');
    await user.click(screen.getByRole('combobox', { name: 'Raw language' }));
    await user.click(await screen.findByRole('option', { name: 'XML' }));
    expect(kind()).toBe('xml');
    await user.click(screen.getByRole('radio', { name: 'form-data' }));
    await user.click(screen.getByRole('radio', { name: 'raw' }));
    expect(kind()).toBe('xml');
  });

  it('an XML body read from a file, switched to none and back to raw, is still XML', async () => {
    fillMemory({ app: {}, workspace: {} });
    const user = userEvent.setup();
    open({ type: 'xml', text: '<a/>' });
    await user.click(screen.getByRole('radio', { name: 'none' }));
    await user.click(screen.getByRole('radio', { name: 'raw' }));
    expect(kind()).toBe('xml');
  });

  it('changing the raw language updates a hand-typed Content-Type of the old type, and keeps custom ones', async () => {
    const user = userEvent.setup();
    open({ type: 'json', text: '<a/>' });
    const row = (name: string, value: string) => ({ name, value, description: '', enabled: true });
    act(() =>
      editDoc<'request'>('add', {
        headers: [
          row('content-type', 'application/json'),
          row('Content-Type', 'application/vnd+json'),
        ],
      }),
    );
    await user.click(screen.getByRole('combobox', { name: 'Raw language' }));
    await user.click(await screen.findByRole('option', { name: 'XML' }));
    const doc = docOf('add')?.doc;
    expect(doc?.kind === 'request' && doc.headers.map((header) => header.value)).toEqual([
      'application/xml',
      'application/vnd+json',
    ]);
  });

  it('arrows move through the types', async () => {
    const user = userEvent.setup();
    open({ type: 'none' });
    screen.getByRole('radio', { name: 'none' }).focus();
    await user.keyboard('{ArrowRight}');
    expect(kind()).toBe('multipart');
    expect(screen.getByRole('radio', { name: 'form-data' })).toHaveFocus();
  });

  it('with empty JSON the format button is disabled, not gone', () => {
    open({ type: 'json', text: '' });
    expect(screen.getByRole('button', { name: 'Format' })).toBeDisabled();
  });
});

describe('reporting broken JSON', () => {
  it('a missing comma says which line and what, and can fix it', async () => {
    open({ type: 'json', text: '{\n  "a": 1\n  "b": 2\n}' });
    expect(await screen.findByText('Line 2: A comma is missing')).toBeVisible();
    await userEvent.click(screen.getByRole('button', { name: 'Fix it' }));
    expect(text()).toBe('{\n  "a": 1,\n  "b": 2\n}');
    await vi.waitFor(() => expect(screen.queryByText(/Line 2:/)).toBeNull());
  });

  it('valid JSON with bare variables and comments reports nothing', async () => {
    open({ type: 'json', text: '{\n  // giá\n  "price": {{price}}\n}' });
    await new Promise((done) => setTimeout(done, 600));
    expect(screen.queryByRole('button', { name: 'Go to line 2' })).toBeNull();
  });
});

describe('a JSON block in a name cell', () => {
  const json = '{\n  "id": {{id}},\n  "tên": "Bưởi 🍊"\n}';
  const row = (name: string, value = '') => ({ name, value, description: '', enabled: true });
  const now = () => {
    const doc = docOf('add')?.doc;
    return doc?.kind === 'request' ? doc : null;
  };
  const offer = () => screen.queryByRole('button', { name: 'Switch to raw JSON' });

  it('switching to raw keeps every character, and undo restores type and table', async () => {
    open({ type: 'form', form: [row(json)] });
    await userEvent.click(screen.getByRole('button', { name: 'Switch to raw JSON' }));
    expect(now()?.body).toMatchObject({ type: 'json', text: json, form: [] });
    await userEvent.click(await screen.findByRole('button', { name: 'Undo' }));
    expect(now()?.body).toMatchObject({ type: 'form', form: [row(json)] });
  });

  it('undo after editing raw keeps the edited text and headers added later', async () => {
    open({ type: 'form', form: [row(json)] });
    await userEvent.click(screen.getByRole('button', { name: 'Switch to raw JSON' }));
    act(() =>
      editDoc<'request'>('add', (doc) => ({
        body: { ...doc.body, text: '{"sửa": 1}' },
        headers: [...doc.headers, row('X-Sau', '1')],
      })),
    );
    await userEvent.click(await screen.findByRole('button', { name: 'Undo' }));
    expect(now()?.body).toMatchObject({ type: 'form', form: [row(json)], text: '{"sửa": 1}' });
    expect(now()?.headers).toMatchObject([row('X-Sau', '1')]);
  });

  it.each([
    ['thiếu ngoặc', [row('{"a": 1')]],
    ['hai dòng', [row(json), row('b', '2')]],
    ['có giá trị', [row(json, 'x')]],
  ])('does not offer when %s', (_, form) => {
    open({ type: 'form', form });
    expect(offer()).toBeNull();
  });

  it('pressing × does not remind again', async () => {
    open({ type: 'form', form: [row(json)] });
    await userEvent.click(
      screen.getByRole('button', { name: "Don't suggest this for this request" }),
    );
    expect(offer()).toBeNull();
  });
});

import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it } from 'vitest';
import type { Api, Asked } from '@/engine/api';
import { blankEnvironment, blankRequest } from '@/state/blank';
import { newAsking, passGates } from '@/state/gates';
import { DialogHost } from '@/ui/dialogs';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { blankGrpc } from '../grpc/blank';
import { blankSocket } from '../sockets/doc';
import '../variables/questions';
import './careful';

const run: Api['run.start']['params'] = {
  targets: ['c'],
  config: { environment: null } as Api['run.start']['params']['config'],
  environment: 'that',
};
const otp: Asked = { name: 'Mã OTP', default: null, options: [], masked: false };

function start(
  isCareful: boolean,
  questions: Asked[] = [],
  confirmChanges = false,
  along: Api['request.sentAlong']['result']['requests'] = [],
  chosenLater = false,
) {
  const real = { ...blankEnvironment('Thật'), careful: isCareful, confirmChanges };
  const doc = { kind: 'environment' as const, ...real };
  const engine = fakeEngine({
    'item.read': () => ({ id: 'that', doc, revision: '1' }) as never,
    'run.size': () => ({ requests: 1200, iterations: 3 }),
    'run.questions': () => questions,
    'request.sentAlong': () => ({ requests: along, chosenLater }),
  });
  fillWorld([{ id: 'that', doc }]);
  render(<DialogHost />);
  return engine;
}

it('running in production asks, saying how many requests and which environment', async () => {
  start(true);
  const passed = passGates({ run });
  const dialog = await screen.findByRole('dialog', { name: 'Run in Thật?' });
  expect(dialog).toHaveTextContent('About to send 1,200 requests, iterations: 3.');
  await userEvent.click(screen.getByRole('button', { name: 'Cancel' }));
  expect(await passed).toBeNull();
});

it('with both a prompt and a production environment there is only one dialog', async () => {
  start(true, [otp]);
  const asking = newAsking();
  const passed = passGates({ run }, asking);
  const dialog = await screen.findByRole('dialog', { name: 'Run in Thật?' });
  expect(dialog).toHaveTextContent('This is a production environment.');
  await userEvent.type(screen.getByLabelText('Mã OTP'), '123456');
  await userEvent.click(screen.getByRole('button', { name: 'Run anyway' }));
  expect(await passed).toEqual({ answers: { 'Mã OTP': '123456' } });
  expect(screen.queryByRole('dialog')).toBeNull();
  expect(asking.isConfirmed).toBe(true);
});

it('an ordinary environment only asks the prompt, with a button named after the action', async () => {
  const engine = start(false, [otp]);
  const passed = passGates({ run });
  await waitFor(() => expect(screen.getByRole('textbox', { name: 'Mã OTP' })).toHaveFocus());
  await userEvent.keyboard('9{Enter}');
  expect(await passed).toEqual({ answers: { 'Mã OTP': '9' } });
  expect(engine.paramsOf('run.size')).toEqual([]);
});

it('connecting a WebSocket in production does not ask', async () => {
  start(true, [], true);
  const doc = { ...blankSocket(), url: 'wss://a.test' };
  expect(await passGates({ send: { doc, environment: 'that' } })).toEqual({});
  expect(screen.queryByRole('dialog')).toBeNull();
});

it('sending a read-only request into production does not ask', async () => {
  start(true);
  const doc = { kind: 'request' as const, ...blankRequest({ url: 'https://a.test' }) };
  const send = { doc, environment: 'that' };
  expect(await passGates({ send })).toEqual({});
  expect(screen.queryByRole('dialog')).toBeNull();
});

it('calling gRPC in production always asks, since no method is known to be read only', async () => {
  start(true, [], true);
  const doc = blankGrpc({ url: 'shop.test', method: 'shop.v1.Orders/Get' });
  const passed = passGates({ send: { doc, environment: 'that' } });
  const dialog = await screen.findByRole('dialog', { name: 'Call Get in Thật?' });
  expect(dialog).toHaveTextContent('this call can change data on the server');
  await userEvent.click(screen.getByRole('button', { name: 'Call anyway' }));
  expect(await passed).toEqual({});
});

const getRequest = () => ({
  kind: 'request' as const,
  ...blankRequest({ url: 'https://a.test' }),
});

it('asks and names it when a read-only request sends along one that changes data', async () => {
  start(true, [], true, [
    { name: 'Sign in', method: 'POST' },
    { name: 'List', method: 'GET' },
  ]);
  const passed = passGates({ send: { doc: getRequest(), environment: 'that' } });
  const dialog = await screen.findByRole('dialog', { name: 'Send GET in Thật?' });
  expect(dialog).toHaveTextContent('can also send POST Sign in, which may change data');
  expect(dialog).not.toHaveTextContent('List');
  await userEvent.click(screen.getByRole('button', { name: 'Send anyway' }));
  expect(await passed).toEqual({});
});

it('lists what is sent along one by one when there is a lot of it', async () => {
  const steps = ['One', 'Two', 'Three'].map((name) => ({ name, method: 'POST' }));
  start(true, [], true, steps);
  void passGates({ send: { doc: getRequest(), environment: 'that' } });
  const dialog = await screen.findByRole('dialog', { name: 'Send GET in Thật?' });
  expect(dialog).toHaveTextContent('may also send 3 requests that change data on the server:');
  const rows = within(screen.getByRole('list', { name: 'Requests also sent' }));
  expect(rows.getAllByRole('listitem').map((one) => one.textContent)).toEqual([
    'POSTOne',
    'POSTTwo',
    'POSTThree',
  ]);
  await waitFor(() => expect(screen.getByRole('button', { name: 'Cancel' })).toHaveFocus());
  await userEvent.click(screen.getByRole('button', { name: 'Cancel' }));
});

it('the question for a changing request also lists what it sends along that changes data', async () => {
  start(true, [], true, [{ name: 'Chi tiết', method: null }]);
  const doc = { ...getRequest(), method: 'DELETE' };
  const passed = passGates({ send: { doc, environment: 'that' } });
  const dialog = await screen.findByRole('dialog', { name: 'Send DELETE in Thật?' });
  expect(dialog).toHaveTextContent('DELETE may change data on the server.');
  expect(dialog).toHaveTextContent('also send gRPC Chi tiết');
  await userEvent.click(screen.getByRole('button', { name: 'Cancel' }));
  expect(await passed).toBeNull();
});

it('does not ask when everything sent along only reads', async () => {
  start(true, [], true, [{ name: 'List', method: 'GET' }]);
  expect(await passGates({ send: { doc: getRequest(), environment: 'that' } })).toEqual({});
  expect(screen.queryByRole('dialog')).toBeNull();
});

it('asks before a read-only request when a script picks more requests while it runs', async () => {
  start(true, [], true, [], true);
  const passed = passGates({ send: { doc: getRequest(), environment: 'that' } });
  const dialog = await screen.findByRole('dialog', { name: 'Send GET in Thật?' });
  expect(dialog).toHaveTextContent('script also picks requests while it runs');
  await userEvent.click(screen.getByRole('button', { name: 'Cancel' }));
  expect(await passed).toBeNull();
});

it('asks before a WebSocket message goes to a real environment', async () => {
  start(true, [], true);
  const doc = { ...blankSocket(), url: 'wss://a.test' };
  const passed = passGates({ send: { doc, environment: 'that' }, isMessage: true });
  const dialog = await screen.findByRole('dialog', { name: 'Send a message in Thật?' });
  expect(dialog).toHaveTextContent('Asked once per connection.');
  await userEvent.click(screen.getByRole('button', { name: 'Send anyway' }));
  expect(await passed).toEqual({});
});

it('names the changing request that a WebSocket message sends along', async () => {
  start(true, [], true, [{ name: 'Sign in', method: 'POST' }]);
  const doc = { ...blankSocket(), url: 'wss://a.test' };
  const passed = passGates({ send: { doc, environment: 'that' }, isMessage: true });
  const dialog = await screen.findByRole('dialog', { name: 'Send a message in Thật?' });
  expect(dialog).toHaveTextContent('send POST Sign in');
  await userEvent.click(screen.getByRole('button', { name: 'Cancel' }));
  expect(await passed).toBeNull();
});

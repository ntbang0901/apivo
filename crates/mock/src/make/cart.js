// A sample mock: a shopping cart that remembers what was added. Edit freely.
const http = require('http');
const rest = require('./lib/rest');

const cart = async () => (await pm.state.get('cart')) ?? [];
const total = (items) => items.reduce((sum, item) => sum + item.price * item.quantity, 0);

const routes = [
  // @endpoint POST /cart/items
  ['POST', '/cart/items', async (req) => {
    const { name, price = 0, quantity = 1 } = req.body ?? {};
    if (!name) return { status: 400, body: { error: 'name is missing' } };
    const items = await cart();
    items.push({ id: items.length + 1, name, price: Number(price), quantity: Number(quantity) });
    await pm.state.set('cart', items);
    return { status: 201, body: items.at(-1) };
  }],

  // @endpoint GET /cart
  ['GET', '/cart', async () => {
    const items = await cart();
    return { body: { items, total: total(items) } };
  }],

  // @endpoint POST /checkout
  ['POST', '/checkout', async () => {
    const items = await cart();
    if (!items.length) return { status: 409, body: { error: 'the cart is empty' } };
    await pm.state.delete('cart');
    return { body: { order: pm.variables.replaceIn('{{$guid}}'), total: total(items), items } };
  }],
];

http.createServer(rest.router(routes)).listen(process.env.PORT);

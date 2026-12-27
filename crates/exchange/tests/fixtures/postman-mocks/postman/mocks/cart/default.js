const http = require('http');
const price = require('./lib/price');
const products = require('./data/products.json');

// @endpoint GET /products
http.createServer((req, res) => {
  res.end(JSON.stringify(products.map((one) => ({ ...one, shown: price(one.price) }))));
}).listen(process.env.PORT);

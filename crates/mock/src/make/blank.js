// A mock written in JavaScript. Put `// @endpoint` above each address so it shows in the list.
const http = require('http');

http.createServer((req, res) => {
  const path = req.url.split('?')[0];

  // @endpoint GET /hello
  if (req.method === 'GET' && path === '/hello') {
    res.setHeader('Content-Type', 'application/json');
    res.end(JSON.stringify({ message: 'Hello' }));
    return;
  }

  res.statusCode = 404;
  res.end();
}).listen(process.env.PORT);

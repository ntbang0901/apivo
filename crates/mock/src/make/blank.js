// Mock viết bằng JavaScript. Ghi `// @endpoint` trên mỗi địa chỉ để nó hiện trong danh sách.
const http = require('http');

http.createServer((req, res) => {
  const path = req.url.split('?')[0];

  // @endpoint GET /hello
  if (req.method === 'GET' && path === '/hello') {
    res.setHeader('Content-Type', 'application/json');
    res.end(JSON.stringify({ message: 'Xin chào' }));
    return;
  }

  res.statusCode = 404;
  res.end();
}).listen(process.env.PORT);

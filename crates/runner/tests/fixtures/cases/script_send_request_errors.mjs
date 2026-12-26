// Lỗi mạng mà pm.sendRequest đưa cho script: trường nào, chữ gì.
import { run } from '../helpers.mjs';

export default [
  run('lỗi nào cũng liệt kê được name, message và các trường của Node', {
    newman: 'Lỗi mạng của Newman 6.2.3 không có name và message',
    pre: () => {
      const urls = ['http://127.0.0.1:1/x', 'http://[::1]:1/', 'http://a..b/', 'http://127.0.0.1:99999/', '{{may-chu}}/x'];
      const next = () => {
        const url = urls.shift();
        if (!url) return;
        pm.sendRequest(url, (error) => {
          console.log(url, error.name, error.message, error.errno < 0);
          console.log(JSON.stringify(Object.entries(error).filter(([key]) => key !== 'errno').sort()));
          next();
        });
      };
      next();
    },
  }),
];

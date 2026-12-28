// The network errors pm.sendRequest gives scripts: which fields and text.
import { run } from '../helpers.mjs';

export default [
  run('every error lists name, message and Node\'s fields', {
    newman: 'Newman 6.2.3 network errors have no name or message',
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

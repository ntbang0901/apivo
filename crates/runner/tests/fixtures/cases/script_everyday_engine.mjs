
import { run } from '../helpers.mjs';

/* eslint-disable no-undef */
export default [
  run('amounts to words', {
    test: () => {
      const n = 1234567.891;
      console.log(n.toLocaleString(), n.toLocaleString('vi-VN'), n.toLocaleString('en-US', { style: 'currency', currency: 'USD' }), (1500000).toLocaleString('vi-VN', { style: 'currency', currency: 'VND' }), n.toLocaleString('de-DE', { minimumFractionDigits: 2, maximumFractionDigits: 2 }));
      console.log(n.toFixed(0).replace(/\B(?=(\d{3})+(?!\d))/g, '.'), (0.256).toLocaleString('en-US', { style: 'percent' }), (12).toString().padStart(5, '0'), Number('1.234,5'.replace('.', '').replace(',', '.')), Math.round(1.005 * 100) / 100, (1e6).toLocaleString('en-IN'));
    },
  }),
  run('calling a missing function', {
    test: () => {
      pm.test('trong test', () => { _.toPairs({}); });
      pm.test('trên response', () => { pm.response.jsonn(); });
      pm.environment.gett('x');
    },
  }),
];

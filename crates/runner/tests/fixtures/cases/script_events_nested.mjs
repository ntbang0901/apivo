// Script viết theo mọi hình dạng mà file collection cho phép, và script sai ở từng cấp.
const log = (text) => `console.log('${text}');`;
const get = (name, ...event) => ({ name, event, request: `__BASE__/${name}` });

export default [
  {
    name: 'exec là mảng lồng trong mảng vẫn chạy',
    collection: {
      item: [
        get('a', { listen: 'test', script: { exec: [[log('lồng một lớp')], log('phần tử thường')] } }),
        get('b', { listen: 'test', script: { exec: [[["pm.test('lồng hai lớp', () => pm.expect(1).to.equal(2));"]]] } }),
      ],
    },
  },
];

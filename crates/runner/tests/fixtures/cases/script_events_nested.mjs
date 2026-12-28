// Scripts written in every shape collection files allow, and broken scripts at each level.
const log = (text) => `console.log('${text}');`;
const get = (name, ...event) => ({ name, event, request: `__BASE__/${name}` });

export default [
  {
    name: 'exec as nested arrays still runs',
    collection: {
      item: [
        get('a', { listen: 'test', script: { exec: [[log('lồng một lớp')], log('phần tử thường')] } }),
        get('b', { listen: 'test', script: { exec: [[["pm.test('lồng hai lớp', () => pm.expect(1).to.equal(2));"]]] } }),
      ],
    },
  },
];

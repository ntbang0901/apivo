import type { ScriptPhase } from '@/engine/api';
import { t } from '@/i18n';

interface Snippet {
  title: string;
  code: string;
}

interface SnippetGroup {
  title: string;
  snippets: Snippet[];
}

const test = (title: string, ...lines: string[]): Snippet => ({
  title,
  code: `pm.test(${JSON.stringify(title)}, () => {\n${lines.map((line) => `  ${line}`).join('\n')}\n});\n`,
});

const variables = (): SnippetGroup => ({
  title: t('Variables'),
  snippets: [
    { title: t('Read a variable'), code: "const value = pm.variables.get('name');\n" },
    { title: t('Set an environment variable'), code: "pm.environment.set('name', 'value');\n" },
    {
      title: t('Set a collection variable'),
      code: "pm.collectionVariables.set('name', 'value');\n",
    },
    { title: t('Set a global variable'), code: "pm.globals.set('name', 'value');\n" },
    { title: t('Delete an environment variable'), code: "pm.environment.unset('name');\n" },
  ],
});

const sending = (): Snippet => ({
  title: t('Send another request'),
  code: [
    "const response = await pm.sendRequest('https://postman-echo.com/get');",
    'console.log(response.json());',
    '',
  ].join('\n'),
});

const asking = (): Snippet => ({
  title: t('Get rows from a dataset'),
  code: [
    "const result = await pm.datasets('name').executeQuery('SELECT * FROM source LIMIT ?', [10]);",
    'for await (const row of result.rows) {',
    '  console.log(row);',
    '}',
    '',
  ].join('\n'),
});

/** Snippets insertable into scripts. */
export function snippetsFor(phase: ScriptPhase): SnippetGroup[] {
  if (phase === 'beforeRequest') {
    return [
      variables(),
      {
        title: t('Request'),
        snippets: [
          {
            title: t('Add a header'),
            code: "pm.request.headers.upsert({ key: 'X-Name', value: 'value' });\n",
          },
          { title: t('Add a param'), code: "pm.request.addQueryParams('name=value');\n" },
          {
            title: t('Sign the body with HMAC-SHA256'),
            code: [
              "const secret = pm.variables.get('secret');",
              "const body = pm.request.body?.raw ?? '';",
              'const signature = CryptoJS.HmacSHA256(body, secret).toString();',
              "pm.request.headers.upsert({ key: 'X-Signature', value: signature });",
              '',
            ].join('\n'),
          },
          sending(),
          asking(),
          { title: t("Skip, don't send this request"), code: 'pm.execution.skipRequest();\n' },
        ],
      },
    ];
  }
  return [
    {
      title: t('Tests'),
      snippets: [
        test(t('Status code is 200'), 'pm.response.to.have.status(200);'),
        test(
          t('Status code is one of several'),
          'pm.expect(pm.response.code).to.be.oneOf([200, 201, 202]);',
        ),
        test(t('Responds within 500 ms'), 'pm.expect(pm.response.responseTime).to.be.below(500);'),
        test(
          t('JSON has the right value'),
          'const json = pm.response.json();',
          "pm.expect(json.name).to.eql('value');",
        ),
        test(t('Body contains some text'), "pm.expect(pm.response.text()).to.include('text');"),
        test(t('Has a Content-Type header'), "pm.response.to.have.header('Content-Type');"),
        test(t('The server sets a cookie'), "pm.expect(pm.cookies.has('session')).to.be.true;"),
        test(
          t('The right environment is in use'),
          "pm.expect(pm.environment.name).to.eql('Staging');",
        ),
        test(
          t('JSON matches a schema'),
          'const schema = {',
          "  type: 'object',",
          "  required: ['id'],",
          "  properties: { id: { type: 'number' } },",
          '};',
          'pm.response.to.have.jsonSchema(schema);',
        ),
        {
          title: t('Response matches the data in a dataset'),
          code: [
            `pm.test(${JSON.stringify(t('Response matches the data in a dataset'))}, async () => {`,
            '  const json = pm.response.json();',
            "  const result = await pm.datasets('name').executeQuery(",
            "    'SELECT * FROM source WHERE id = ?',",
            '    [json.id],',
            '  );',
            '  const [row] = await result.toArray();',
            '  pm.expect(row).to.exist;',
            '  pm.expect(json.name).to.eql(row.name);',
            '});',
            '',
          ].join('\n'),
        },
      ],
    },
    {
      title: t('Response'),
      snippets: [
        {
          title: t('Save a value to an environment variable'),
          code: "pm.environment.set('id', pm.response.json().id);\n",
        },
        {
          title: t('Convert XML to JSON'),
          code: 'const json = xml2Json(pm.response.text());\n',
        },
        {
          title: t('Render the response as a table'),
          code: [
            'const template = `',
            '  <table>',
            '    {{#each rows}}<tr><th>{{name}}</th><td>{{value}}</td></tr>{{/each}}',
            '  </table>',
            '`;',
            'const rows = Object.entries(pm.response.json()).map(([name, value]) => ({',
            '  name,',
            "  value: typeof value === 'object' ? JSON.stringify(value) : value,",
            '}));',
            'pm.visualizer.set(template, { rows });',
            '',
          ].join('\n'),
        },
        sending(),
        asking(),
      ],
    },
    variables(),
    {
      title: t('Run§noun'),
      snippets: [
        {
          title: t('Choose the next request to run'),
          code: "pm.execution.setNextRequest('name');\n",
        },
        { title: t('Stop the run'), code: 'pm.execution.setNextRequest(null);\n' },
      ],
    },
  ];
}

const quoted = (text: string) => `'${text.replace(/\\/g, '\\\\').replace(/'/g, "\\'")}'`;

/**
 * Snippets for mock code. `ref` points at a request or example the way `pm.mock` understands, for example
 * `Xem đơn #a1b2c3d4/200 OK`.
 */
export const mockSnippets = {
  match: (request: string, example: string) =>
    [
      `if (pm.mock.matchRequest(${quoted(request)}, req)) {`,
      `  return pm.mock.sendExample(${quoted(example)}, res);`,
      '}',
      '',
    ].join('\n'),
  send: (example: string) => `return pm.mock.sendExample(${quoted(example)}, res);\n`,
  readState: "const items = (await pm.state.get('items')) ?? [];\n",
  fail: () =>
    [
      'res.statusCode = 500;',
      "res.setHeader('Content-Type', 'application/json');",
      `res.end(JSON.stringify({ error: ${quoted(t('Error for testing'))} }));`,
      'return;',
      '',
    ].join('\n'),
  slow: 'await new Promise((resolve) => setTimeout(resolve, 2000));\n',
};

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
  title: t('Biến'),
  snippets: [
    { title: t('Đọc biến'), code: "const value = pm.variables.get('name');\n" },
    { title: t('Đặt biến môi trường'), code: "pm.environment.set('name', 'value');\n" },
    { title: t('Đặt biến collection'), code: "pm.collectionVariables.set('name', 'value');\n" },
    { title: t('Đặt biến toàn cục'), code: "pm.globals.set('name', 'value');\n" },
    { title: t('Xóa biến môi trường'), code: "pm.environment.unset('name');\n" },
  ],
});

const sending = (): Snippet => ({
  title: t('Gửi thêm một request'),
  code: [
    "const response = await pm.sendRequest('https://postman-echo.com/get');",
    'console.log(response.json());',
    '',
  ].join('\n'),
});

const asking = (): Snippet => ({
  title: t('Lấy dòng từ dataset'),
  code: [
    "const result = await pm.datasets('name').executeQuery('SELECT * FROM source LIMIT ?', [10]);",
    'for await (const row of result.rows) {',
    '  console.log(row);',
    '}',
    '',
  ].join('\n'),
});

/** Những đoạn mẫu chèn được vào script. */
export function snippetsFor(phase: ScriptPhase): SnippetGroup[] {
  if (phase === 'beforeRequest') {
    return [
      variables(),
      {
        title: t('Request'),
        snippets: [
          {
            title: t('Thêm header'),
            code: "pm.request.headers.upsert({ key: 'X-Name', value: 'value' });\n",
          },
          { title: t('Thêm param'), code: "pm.request.addQueryParams('name=value');\n" },
          {
            title: t('Ký body bằng HMAC-SHA256'),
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
          { title: t('Bỏ qua, không gửi request này'), code: 'pm.execution.skipRequest();\n' },
        ],
      },
    ];
  }
  return [
    {
      title: t('Kiểm tra'),
      snippets: [
        test(t('Mã trạng thái là 200'), 'pm.response.to.have.status(200);'),
        test(
          t('Mã trạng thái là một trong các mã'),
          'pm.expect(pm.response.code).to.be.oneOf([200, 201, 202]);',
        ),
        test(t('Trả lời trong 500 ms'), 'pm.expect(pm.response.responseTime).to.be.below(500);'),
        test(
          t('JSON có giá trị đúng'),
          'const json = pm.response.json();',
          "pm.expect(json.name).to.eql('value');",
        ),
        test(t('Body có chứa chữ'), "pm.expect(pm.response.text()).to.include('text');"),
        test(t('Có header Content-Type'), "pm.response.to.have.header('Content-Type');"),
        test(t('Server có đặt cookie'), "pm.expect(pm.cookies.has('session')).to.be.true;"),
        test(t('Đang chạy đúng môi trường'), "pm.expect(pm.environment.name).to.eql('Staging');"),
        test(
          t('JSON đúng với schema'),
          'const schema = {',
          "  type: 'object',",
          "  required: ['id'],",
          "  properties: { id: { type: 'number' } },",
          '};',
          'pm.response.to.have.jsonSchema(schema);',
        ),
        {
          title: t('Response khớp dữ liệu trong dataset'),
          code: [
            `pm.test(${JSON.stringify(t('Response khớp dữ liệu trong dataset'))}, async () => {`,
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
          title: t('Lưu một giá trị vào biến môi trường'),
          code: "pm.environment.set('id', pm.response.json().id);\n",
        },
        {
          title: t('Đổi XML thành JSON'),
          code: 'const json = xml2Json(pm.response.text());\n',
        },
        {
          title: t('Vẽ response thành bảng'),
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
      title: t('Lần chạy'),
      snippets: [
        {
          title: t('Chọn request chạy tiếp theo'),
          code: "pm.execution.setNextRequest('name');\n",
        },
        { title: t('Dừng lần chạy'), code: 'pm.execution.setNextRequest(null);\n' },
      ],
    },
  ];
}

const quoted = (text: string) => `'${text.replace(/\\/g, '\\\\').replace(/'/g, "\\'")}'`;

/**
 * Các đoạn chèn vào code của mock. `ref` chỉ tới một request hay ví dụ theo cách `pm.mock` hiểu, ví dụ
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
      `res.end(JSON.stringify({ error: ${quoted(t('Lỗi để thử'))} }));`,
      'return;',
      '',
    ].join('\n'),
  slow: 'await new Promise((resolve) => setTimeout(resolve, 2000));\n',
};

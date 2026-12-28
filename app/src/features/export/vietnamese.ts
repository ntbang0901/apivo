import type { Dictionary } from '@/i18n';

export const vietnamese: Dictionary = {
  'Back up the whole workspace…': 'Sao lưu cả workspace…',
  'this is a {kind} item, which this format cannot hold, so it is left out':
    'đây là {kind}, định dạng này không chứa được nên bị bỏ ra',
  'message “{field}”': 'tin “{field}”',
  'the message being written': 'tin đang soạn',
  'Export a data dump for Postman…': 'Xuất data dump cho Postman…',
  'For Postman, Newman and apps that read Postman files':
    'Cho Postman, Newman và các app đọc được file của Postman',
  'Postman data dump (ZIP)': 'Data dump của Postman (ZIP)',
  'Everything in one ZIP file, the way Postman exports all data':
    'Mọi thứ trong một file ZIP, theo cách Postman xuất toàn bộ dữ liệu',
  '{app} ZIP': 'ZIP của {app}',
  'Imports back into {app} with nothing lost, except secret values':
    'Nhập lại vào {app} không mất gì, trừ giá trị bí mật',
  '.http file': 'File .http',
  'For JetBrains HTTP Client and VS Code REST Client':
    'Cho JetBrains HTTP Client và VS Code REST Client',
  'Each .http file holds': 'Mỗi file .http chứa',
  'One collection': 'Một collection',
  'One folder': 'Một folder',
  'Where collection variables go': 'Variable của collection ghi ở đâu',
  'At the top of each file, as @name': 'Đầu mỗi file, dạng @tên',
  'Which folder should the files go into?': 'Lưu các file vào folder nào?',
  'Save the export': 'Lưu file xuất',
  'Replace {count} existing {count:file|files}?': 'Thay {count} file đang có?',
  Replace: 'Thay',
  Exported: 'Đã xuất',
  'Could not export': 'Chưa xuất được',
  'Export “{name}”': 'Xuất “{name}”',
  'Export {count} {count:item|items}': 'Xuất {count} mục',
  'Export with secrets': 'Xuất kèm bí mật',
  Export: 'Xuất',
  'What to export': 'Xuất những gì',
  'The open item': 'Mục đang mở',
  'All data': 'Toàn bộ dữ liệu',
  Format: 'Định dạng',
  'Files to be written': 'File sẽ có',
  'Save as': 'Lưu thành',
  'One ZIP file': 'Một file ZIP',
  'Files in a folder': 'Các file trong một folder',
  'There are unsaved changes in {names}. The export uses the saved version.':
    'Còn chữ chưa lưu ở {names}. File xuất lấy bản đã lưu.',
  'Nothing to export.': 'Không có gì để xuất.',
  'and {count} more {count:file|files}': 'và {count} file nữa',
  '{count} secret {count:value|values} will be readable in the file: {names}. Anyone with the file can use them.':
    '{count} giá trị bí mật sẽ nằm trong file ở dạng đọc được: {names}. Ai có file là dùng được.',
  '{count} secret {count:value is|values are} left out of the file: {names}. The variables are there, empty.':
    '{count} giá trị bí mật không nằm trong file: {names}. Variable vẫn có mặt, để trống.',
  '{names} and {count} more': '{names} và {count} variable nữa',
  'Copy with secrets': 'Sao chép kèm bí mật',
  'saved body “{field}”': 'body đã lưu “{field}”',
  'The file “{name}” kept inside the request cannot be written into a .http file. Put it next to the .http file':
    'file “{name}” nằm sẵn trong request không viết được vào file .http, hãy đặt file đó cạnh file .http',
  'The login request used by the auth here is not in the file. Choose one again after importing into another workspace':
    'request đăng nhập mà authorization ở đây dùng không nằm trong file, nhập vào workspace khác thì phải chọn lại',
  'An environment this collection refers to is not in the file. Choose one again after importing into another workspace':
    'environment mà collection này nhắc tới không nằm trong file, nhập vào workspace khác thì phải chọn lại',
  'Include secret values': 'Kèm giá trị bí mật',
  'Write this machine’s own values ({count} {count:variable|variables})':
    'Ghi giá trị riêng của máy này ({count} variable)',
  'When unchecked, the file holds the shared values that everyone sees.':
    'Không chọn thì file ghi giá trị chung mà mọi người cùng thấy.',
  'Secrets typed in plain text': 'Bí mật viết thẳng',
  '{count} {count:place has|places have} a password or token typed straight in, and it will be in the file. Move it into a secret variable first to keep it out.':
    '{count} chỗ viết thẳng mật khẩu hay token, chúng sẽ nằm trong file. Muốn giữ lại thì cất vào variable bí mật trước.',
  'Go there': 'Tới chỗ đó',
  'name, description or other text': 'tên, mô tả hoặc chữ khác',
  '{count} {count:place holds|places hold} plain-text passwords or tokens. This workspace blocks them, so resolve them before exporting.':
    '{count} chỗ viết thẳng mật khẩu hay token. Workspace này đang chặn, nên xử lý xong mới xuất được.',
  'Show {count} more': 'Hiện thêm {count}',
  'Not carried into the file': 'Không đi theo file',
  'Left out, or carried differently': 'Không đi theo file, hoặc đi theo cách khác',
  'A file with errors is left out of the export: {path} ({why})':
    'file đang có lỗi nên không nằm trong file xuất: {path} ({why})',
  'Takes variables from “{base}”: the file holds all of them, but later changes to “{base}” do not reach it':
    'lấy variable từ “{base}”: file đã gộp đủ variable, nhưng sau này sửa “{base}” thì không đổi theo',
  'The color and the production environment mark are not exported':
    'màu và đánh dấu production environment không đi theo',
  'The environment description is not exported': 'mô tả của environment không đi theo',
  'The status “{status}” is not exported': 'trạng thái “{status}” không đi theo',
  'Run configurations are not exported: {names}': 'cách chạy đã lưu không đi theo: {names}',
  'The list of linked environments is not exported, so pick the environment yourself in the other app':
    'danh sách environment đi kèm không đi theo, sang app kia phải tự chọn environment',
  'Headers set here are written into each request inside, because Postman has no shared place for them':
    'header đặt chung ở đây được ghi thẳng vào từng request bên trong, vì Postman không có chỗ đặt chung',
  'The proxy set here is not exported, so set it again in the other app':
    'proxy riêng không đi theo, sang app kia phải đặt lại',
  'Header presets are not exported: {names}': 'mẫu header không đi theo: {names}',
  'Tags are not exported: {names}': 'nhãn không đi theo: {names}',
  'Keys you added to the file by hand are not exported: {names}':
    'khóa tự ghi trong file không đi theo: {names}',
  'Only {app} understands {names}. Other apps send it as written':
    'chỉ {app} hiểu {names}, app khác gửi đi nguyên chữ',
  'Postman cannot read the {app} vault. You get an empty secret variable named “vault-…” for each of these, fill in the values: {names}':
    'Postman không đọc được Vault của {app}: {names} thành variable bí mật để trống, tên bắt đầu bằng “vault-”, hãy điền giá trị',
  'Variables that point into the {app} vault are left empty. Fill in their values: {names}':
    'variable trỏ vào Vault của {app} được để trống, hãy điền giá trị: {names}',
  'The link to the original request is not exported. The file holds the full request':
    'liên kết với request gốc không đi theo, file chứa bản đầy đủ',
  'The link is not exported because the original request is not in the file. The file holds the full request':
    'liên kết không đi theo vì request gốc không nằm trong file; file chứa bản đầy đủ',
  'Only the selected body is exported; {count} other saved {count:body is|bodies are} left out':
    'chỉ body đang chọn được xuất, {count} body đã lưu khác không đi theo',
  'Postman has no comparison baseline, so the baseline example becomes an ordinary one':
    'Postman không có mốc so sánh, example làm mốc thành example thường',
  'Postman files cannot record the old URL encoding, so Postman sends the request the new way':
    'file Postman không ghi được cách mã hóa URL cũ, sang Postman request được gửi theo cách mới',
  'Only the path “{path}” of the attached file is written. Its content is not in the export':
    'file đính kèm chỉ ghi đường dẫn “{path}”, nội dung không nằm trong file xuất',
  'The “{kind}” auth type cannot be written to a .http file, so the request is written without it':
    'kiểu auth “{kind}” không viết được vào file .http, request được ghi không kèm nó',
  'Only the VS Code REST Client can sign AWS auth':
    'chỉ REST Client của VS Code ký được authorization AWS',
  'VS Code REST Client does not read http-client.env.json. To send with it, copy the variables from here into the rest-client.environmentVariables setting':
    'REST Client của VS Code không đọc http-client.env.json: muốn gửi bằng nó, chép variable ở đây vào cài đặt rest-client.environmentVariables',
  'Scripts cannot run in a .http file, they are only written as comments':
    'script không chạy được trong file .http, chỉ được ghi thành chú thích',
  'Shared scripts here are not written to the .http file':
    'script chung ở đây không đi theo vào file .http',
  'Checks cannot run in a .http file, they are only written as comments':
    'bảng Checks không chạy được trong file .http, chỉ được ghi thành chú thích',
  'Shared checks here are not written to the .http file':
    'bảng Checks chung ở đây không đi theo vào file .http',
  'A .http file reader may not understand {names}':
    'trình đọc file .http có thể không hiểu {names}',
  'Saved examples are not written to the .http file': 'example đã lưu không đi theo vào file .http',
  'The body has lines starting with ###, “< ” or “> ”, which a .http file reader takes to mean something else':
    'body có dòng mở đầu bằng ###, “< ” hoặc “> ”, trình đọc file .http sẽ hiểu khác',
  'Postman cannot take a token from a login request. Use a pre-request script or an OAuth 2.0 type instead. The file says there is no auth':
    'Postman không có kiểu lấy token từ request đăng nhập. Hãy thay bằng script chạy trước request, hoặc một kiểu OAuth 2.0. File ghi là không authorization',
  'Postman cannot read keys from an AWS profile on this machine. Put the keys in variables':
    'Postman không đọc được khóa từ profile AWS trên máy. Hãy điền khóa vào variable',
  'Postman cannot get a token with a device code. Pick another way':
    'Postman không có cách lấy token bằng mã thiết bị. Hãy chọn cách lấy khác',
  'header {field}': 'header {field}',
  'param {field}': 'param {field}',
  'auth: {field}': 'authorization: {field}',
  URL: 'URL',
  'own proxy': 'proxy riêng',
  body: 'body',
  'form field {field}': 'ô của form {field}',
  'form field': 'ô của form',
  'pre-request script': 'script chạy trước',
  'post-response script': 'script chạy sau',
  'check on {field}': 'dòng kiểm tra {field}',
  check: 'dòng kiểm tra',
  'example “{field}”': 'example “{field}”',
  'variable {field}': 'variable {field}',
  'gRPC definition files are not in the exported file, copy them yourself: {names}':
    'file định nghĩa gRPC không nằm trong file xuất, chép riêng: {names}',
};

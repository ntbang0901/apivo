import type { Dictionary } from '@/i18n';

export const english: Dictionary = {
  'Sao lưu cả workspace…': 'Back up the whole workspace…',
  'đây là {kind}, định dạng này không chứa được nên bị bỏ ra':
    'this is a {kind} item, which this format cannot hold, so it is left out',
  'tin “{field}”': 'message “{field}”',
  'tin đang soạn': 'the message being written',
  'Xuất data dump cho Postman…': 'Export a data dump for Postman…',
  'Cho Postman, Newman và các app đọc được file của Postman':
    'For Postman, Newman and apps that read Postman files',
  'Data dump của Postman (ZIP)': 'Postman data dump (ZIP)',
  'Mọi thứ trong một file ZIP, theo cách Postman xuất toàn bộ dữ liệu':
    'Everything in one ZIP file, the way Postman exports all data',
  'ZIP của {app}': '{app} ZIP',
  'Nhập lại vào {app} không mất gì, trừ giá trị bí mật':
    'Imports back into {app} with nothing lost, except secret values',
  'File .http': '.http file',
  'Cho JetBrains HTTP Client và VS Code REST Client':
    'For JetBrains HTTP Client and VS Code REST Client',
  'Mỗi file .http chứa': 'Each .http file holds',
  'Một collection': 'One collection',
  'Một folder': 'One folder',
  'Biến của collection ghi ở đâu': 'Where collection variables go',
  'Đầu mỗi file, dạng @tên': 'At the top of each file, as @name',
  'Lưu các file vào thư mục nào?': 'Which folder should the files go into?',
  'Lưu file xuất': 'Save the export',
  'Thay {count} file đang có?': 'Replace {count} existing {count:file|files}?',
  'Thay file': 'Replace',
  'Đã xuất': 'Exported',
  'Chưa xuất được': 'Could not export',
  'Xuất “{name}”': 'Export “{name}”',
  'Xuất {count} mục': 'Export {count} {count:item|items}',
  'Xuất kèm bí mật': 'Export with secrets',
  Xuất: 'Export',
  'Xuất những gì': 'What to export',
  'Mục đang mở': 'The open item',
  'Toàn bộ dữ liệu': 'All data',
  'Định dạng': 'Format',
  'File sẽ có': 'Files to be written',
  'Lưu thành': 'Save as',
  'Một file ZIP': 'One ZIP file',
  'Các file trong một thư mục': 'Files in a folder',
  'Còn chữ chưa lưu ở {names}. File xuất lấy bản đã lưu.':
    'There are unsaved changes in {names}. The export uses the saved version.',
  'Không có gì để xuất.': 'Nothing to export.',
  'và {count} file nữa': 'and {count} more {count:file|files}',
  '{count} giá trị bí mật sẽ nằm trong file ở dạng đọc được: {names}. Ai có file là dùng được.':
    '{count} secret {count:value|values} will be readable in the file: {names}. Anyone with the file can use them.',
  '{count} giá trị bí mật không nằm trong file: {names}. Biến vẫn có mặt, để trống.':
    '{count} secret {count:value is|values are} left out of the file: {names}. The variables are there, empty.',
  '{names} và {count} biến nữa': '{names} and {count} more',
  'Sao chép kèm bí mật': 'Copy with secrets',
  'body đã lưu “{field}”': 'saved body “{field}”',
  'file “{name}” nằm sẵn trong request không viết được vào file .http, hãy đặt file đó cạnh file .http':
    'The file “{name}” kept inside the request cannot be written into a .http file. Put it next to the .http file',
  'request đăng nhập mà xác thực ở đây dùng không nằm trong file, nhập vào workspace khác thì phải chọn lại':
    'The login request used by the auth here is not in the file. Choose one again after importing into another workspace',
  'môi trường mà collection này nhắc tới không nằm trong file, nhập vào workspace khác thì phải chọn lại':
    'An environment this collection refers to is not in the file. Choose one again after importing into another workspace',
  'Ghi cả giá trị bí mật': 'Include secret values',
  'Ghi giá trị riêng của máy này ({count} biến)':
    'Write this machine’s own values ({count} {count:variable|variables})',
  'Không chọn thì file ghi giá trị chung mà mọi người cùng thấy.':
    'When unchecked, the file holds the shared values that everyone sees.',
  'Bí mật viết thẳng': 'Secrets typed in plain text',
  '{count} chỗ viết thẳng mật khẩu hay token, chúng sẽ nằm trong file. Muốn giữ lại thì cất vào biến bí mật trước.':
    '{count} {count:place has|places have} a password or token typed straight in, and it will be in the file. Move it into a secret variable first to keep it out.',
  'Tới chỗ đó': 'Go there',
  'tên, mô tả hoặc chữ khác': 'name, description or other text',
  '{count} chỗ viết thẳng mật khẩu hay token. Workspace này đang chặn, nên xử lý xong mới xuất được.':
    '{count} {count:place holds|places hold} plain-text passwords or tokens. This workspace blocks them, so deal with them before exporting.',
  'Xem thêm {count} chỗ': 'Show {count} more',
  'Không đi theo file': 'Not carried into the file',
  'Không đi theo file, hoặc đi theo cách khác': 'Left out, or carried differently',
  'file đang có lỗi nên không nằm trong file xuất: {path} ({why})':
    'A file with errors is left out of the export: {path} ({why})',
  'lấy biến từ “{base}”: file đã gộp đủ biến, nhưng sau này sửa “{base}” thì không đổi theo':
    'Takes variables from “{base}”: the file holds all of them, but later changes to “{base}” do not reach it',
  'màu và đánh dấu môi trường thật không đi theo':
    'The color and the real environment marks stay behind',
  'mô tả của môi trường không đi theo': 'The environment description stays behind',
  'trạng thái “{status}” không đi theo': 'The status “{status}” stays behind',
  'cách chạy đã lưu không đi theo: {names}': 'Saved run setups stay behind: {names}',
  'danh sách môi trường đi kèm không đi theo, sang app kia phải tự chọn môi trường':
    'The list of linked environments stays behind, so pick the environment yourself in the other app',
  'header đặt chung ở đây được ghi thẳng vào từng request bên trong, vì Postman không có chỗ đặt chung':
    'Headers set here are written into each request inside, because Postman has no shared place for them',
  'proxy riêng không đi theo, sang app kia phải đặt lại':
    'The proxy of its own stays behind, so set it again in the other app',
  'mẫu header không đi theo: {names}': 'Header presets stay behind: {names}',
  'nhãn không đi theo: {names}': 'Tags stay behind: {names}',
  'khóa tự ghi trong file không đi theo: {names}':
    'Keys you added to the file by hand stay behind: {names}',
  'chỉ {app} hiểu {names}, app khác gửi đi nguyên chữ':
    'Only {app} understands {names}. Other apps send it as written',
  'Postman không đọc được két của {app}: {names} thành biến bí mật để trống, tên bắt đầu bằng “vault-”, hãy điền giá trị':
    'Postman cannot read the {app} vault. You get an empty secret variable named “vault-…” for each of these, fill in the values: {names}',
  'biến trỏ vào két của {app} được để trống, hãy điền giá trị: {names}':
    'Variables that point into the {app} vault are left empty. Fill in their values: {names}',
  'liên kết với request gốc không đi theo, file chứa bản đầy đủ':
    'The link to the original request stays behind. The file holds the full request',
  'liên kết không đi theo vì request gốc không nằm trong file; file chứa bản đầy đủ':
    'The link stays behind because the original request is not in the file. The file holds the full request',
  'chỉ body đang chọn được xuất, {count} body đã lưu khác không đi theo':
    'Only the selected body is exported; {count} other saved {count:body stays|bodies stay} behind',
  'Postman không có mốc so sánh, ví dụ làm mốc thành ví dụ thường':
    'Postman has no comparison baseline, so the baseline example becomes an ordinary one',
  'file Postman không ghi được cách mã hóa URL cũ, sang Postman request được gửi theo cách mới':
    'Postman files cannot record the old URL encoding, so Postman sends the request the new way',
  'file đính kèm chỉ ghi đường dẫn “{path}”, nội dung không nằm trong file xuất':
    'Only the path “{path}” of the attached file is written. Its content is not in the export',
  'kiểu xác thực “{kind}” không viết được vào file .http, request được ghi không kèm nó':
    'The “{kind}” auth type cannot be written to a .http file, so the request is written without it',
  'chỉ REST Client của VS Code ký được xác thực AWS':
    'Only the VS Code REST Client can sign AWS auth',
  'REST Client của VS Code không đọc http-client.env.json: muốn gửi bằng nó, chép biến ở đây vào cài đặt rest-client.environmentVariables':
    'VS Code REST Client does not read http-client.env.json. To send with it, copy the variables from here into the rest-client.environmentVariables setting',
  'script không chạy được trong file .http, chỉ được ghi thành chú thích':
    'Scripts cannot run in a .http file, they are only written as comments',
  'script chung ở đây không đi theo vào file .http':
    'Shared scripts here are not written to the .http file',
  'bảng kiểm tra không chạy được trong file .http, chỉ được ghi thành chú thích':
    'Checks cannot run in a .http file, they are only written as comments',
  'bảng kiểm tra chung ở đây không đi theo vào file .http':
    'Shared checks here are not written to the .http file',
  'trình đọc file .http có thể không hiểu {names}':
    'A .http file reader may not understand {names}',
  'ví dụ đã lưu không đi theo vào file .http': 'Saved examples are not written to the .http file',
  'body có dòng mở đầu bằng ###, “< ” hoặc “> ”, trình đọc file .http sẽ hiểu khác':
    'The body has lines starting with ###, “< ” or “> ”, which a .http file reader takes to mean something else',
  'Postman không có kiểu lấy token từ request đăng nhập. Hãy thay bằng script chạy trước request, hoặc một kiểu OAuth 2.0. File ghi là không xác thực':
    'Postman cannot take a token from a login request. Use a pre-request script or an OAuth 2.0 type instead. The file says there is no auth',
  'Postman không đọc được khóa từ profile AWS trên máy. Hãy điền khóa vào biến':
    'Postman cannot read keys from an AWS profile on this machine. Put the keys in variables',
  'Postman không có cách lấy token bằng mã thiết bị. Hãy chọn cách lấy khác':
    'Postman cannot get a token with a device code. Pick another way',
  'header {field}': 'header {field}',
  'tham số {field}': 'param {field}',
  'xác thực: {field}': 'auth: {field}',
  'địa chỉ': 'URL',
  'proxy riêng': 'own proxy',
  body: 'body',
  'ô của form {field}': 'form field {field}',
  'ô của form': 'form field',
  'script chạy trước': 'pre-request script',
  'script chạy sau': 'post-response script',
  'dòng kiểm tra {field}': 'check on {field}',
  'dòng kiểm tra': 'check',
  'ví dụ “{field}”': 'example “{field}”',
  'biến {field}': 'variable {field}',
  'file định nghĩa gRPC không nằm trong file xuất, chép riêng: {names}':
    'gRPC definition files are not in the exported file, copy them yourself: {names}',
};

import type { Dictionary } from '@/i18n';

export const english: Dictionary = {
  'Muốn app báo khi file đổi thì nhập bằng nút Chọn file, vì kéo thả hay dán không cho biết file nằm ở đâu.':
    'To be told when the file changes, import it with Choose files. Dropping or pasting does not say where the file is.',
  'Thả vào đây để nhập': 'Drop to import',
  'Bạn được xem trước, chưa có gì bị ghi.': 'You get a preview first. Nothing is written yet.',
  Thêm: 'Add',
  Đổi: 'Changed',
  'Bỏ, không còn trong file': 'Remove, no longer in the file',
  'File {file} đã đổi': '{file} has changed',
  'Cập nhật thì môi trường “{name}” lấy các giá trị mới dưới đây.':
    'Updating gives the environment “{name}” the new values below.',
  'Cập nhật': 'Update',
  'Giá trị vẫn như cũ, chỉ có chú thích trong file là khác.':
    'The values are the same. Only the comments in the file differ.',
  'Giá trị bí mật nên không hiện ở đây': 'Secret value, not shown here',
  'Còn {count} chỗ cần xem lại': '{count} {count:thing|things} left to review',
  'Mở lại danh sách': 'Open the list again',
  'Mọi thứ đã vào workspace. Bạn nên xem lại những chỗ dưới đây.':
    'Everything is in the workspace. Review the items below.',
  'Chữ vừa dán': 'Pasted text',
  'Đưa vào môi trường': 'Put into environment',
  'Tên môi trường mới': 'New environment name',
  'Giá trị chỉ được lưu trên máy này. File của workspace chỉ ghi tên biến, không ghi giá trị.':
    'Values are kept on this machine only. Workspace files hold the variable names, not the values.',
  'Biến trong file': 'Variables in the file',
  'Giữ bí mật {name}': 'Keep {name} secret',
  'Theo dõi file này, báo khi nó đổi': 'Watch this file and tell me when it changes',
  'Thôi theo dõi': 'Stop watching',
  'Đang theo dõi file': 'Watching',
  'Xem khác gì': 'See differences',
  'File {file} đã đổi, môi trường này vẫn đang giữ giá trị cũ.':
    '{file} has changed. This environment still has the old values.',
  'Không còn thấy file {path}. Các biến vẫn giữ giá trị đã nhập.':
    'Cannot find {path} any more. The variables keep their imported values.',
  'Xem file khác gì với môi trường': 'See how the file differs from the environment',
  '{count} file .env đã đổi': '{count} .env files have changed',
  'Không có gì để nhập': 'Nothing to import',
  '{count} chỗ cần xem lại': '{count} {count:thing|things} to review',
  'Cách đọc file này': 'How to read this file',
  'Nhập {name}': 'Import {name}',
  'Đã có “{name}” trong workspace.': '“{name}” is already in the workspace.',
  'Khi đã có {name}': 'When {name} already exists',
  'Tạo bản sao': 'Make a copy',
  'Thay bản đang có': 'Replace the existing one',
  'Bản đang có sẽ vào thùng rác.': 'The existing one goes to the trash.',
  'và {count} biến nữa': 'and {count} more {count:variable|variables}',
  'Cách nhập biến toàn cục': 'How to import globals',
  'Chỉ thêm biến chưa có': 'Add missing ones only',
  'Ghi đè biến cùng tên': 'Overwrite same names',
  'Không nhập': 'Do not import',
  '{count} biến đã có': '{count} already {count:exists|exist}',
  'Nhập {chosen} trong {count} file': 'Import {chosen} of {count} {count:file|files}',
  'Các file sẽ nhập': 'Files to import',
  'Bỏ qua {count} file không nhận ra': 'Skipped {count} unrecognised {count:file|files}',
  'và {count} file nữa': 'and {count} more {count:file|files}',
  'Không đọc được': 'Cannot be read',
  'Chuyển từ app khác': 'Move from another app',
  'Quay lại': 'Back',
  'Đây là một đường dẫn trên máy này. App sẽ đọc những gì ở đó để xem trước.':
    'This is a path on this machine. The app will read what is there so you can preview it.',
  Đọc: 'Read',
  'Đã nhập nhưng chưa tải lại được cây': 'Imported, but the tree could not be reloaded',
  Nhập: 'Import',
  'Chuyển từ app khác…': 'Move from another app…',
  'Xem trước khi nhập': 'Preview import',
  'Nhập {what}': 'Import {what}',
  'Chưa chọn gì để nhập': 'Nothing selected',
  'Đã nhập {what}': 'Imported {what}',
  'Chọn file để nhập': 'Choose files to import',
  'Chọn thư mục để nhập': 'Choose a folder to import',
  'Kéo file hoặc thư mục vào đây để nhập vào “{name}”':
    'Drop files or folders here to import into “{name}”',
  'Kéo file hoặc thư mục vào đây': 'Drop files or folders here',
  'Chọn file': 'Choose files',
  'Thêm file': 'Add files',
  'Hoặc dán lệnh cURL, nội dung file, địa chỉ web hay địa chỉ repo Git':
    'Or paste a cURL command, file content, a web address or a Git repo address',
  'Hoặc dán nội dung file, địa chỉ web hay địa chỉ repo Git':
    'Or paste file content, a web address or a Git repo address',
  'Đây là một địa chỉ. App sẽ tải nội dung ở đó về để xem trước.':
    'This is an address. The app will download its content for a preview.',
  'Tải về': 'Download',
  'Đọc được: {names}': 'Reads: {names}',
  'Lấy hết: vào Settings, Account settings, Account, bấm Export Data rồi Request Data Export. Postman gửi email có link tải file ZIP, link dùng được 2 ngày.':
    'Everything: go to Settings, Account settings, Account, press Export Data, then Request Data Export. Postman emails a link to a ZIP file. The link works for 2 days.',
  'Lấy một collection: mở menu ba chấm của nó, chọn More, Export collection. Môi trường cũng có Export trong menu ba chấm.':
    'One collection: open its three-dot menu, choose More, Export collection. Environments also have Export in their three-dot menu.',
  'Tài khoản nhóm thì chỉ người quản trị mới xuất được tất cả dữ liệu.':
    'On a team account only admins can export all data.',
  'SoapUI và ReadyAPI lưu mỗi project thành một file .xml. Chọn thẳng file đó.':
    'SoapUI and ReadyAPI save each project as one .xml file. Choose that file.',
  'Project lưu dạng thư mục (composite) thì bấm Quay lại rồi chọn cả thư mục.':
    'For a project saved as a folder (composite), press Back and choose the whole folder.',
  'Chọn file .jmx của test plan.': 'Choose the .jmx file of the test plan.',
  'File dữ liệu mà CSV Data Set đọc thì để cạnh file .jmx để app mang theo.':
    'Keep the files read by CSV Data Set next to the .jmx file so the app brings them in.',
  'Mở Preferences, mục Data, bấm Export all data rồi chọn định dạng Insomnia v5.':
    'Open Preferences, Data, press Export all data and choose the Insomnia v5 format.',
  'Chỉ cần một collection thì dùng Export trong menu của collection đó.':
    'For a single collection, use Export in its menu.',
  'Ở khung Collections, bấm Import / Export rồi chọn Export as JSON.':
    'In the Collections panel, press Import / Export and choose Export as JSON.',
  'Môi trường xuất riêng, cũng bằng nút Import / Export ở khung Environments.':
    'Environments are exported separately, with Import / Export in the Environments panel.',
  'Mở menu của từng collection, chọn Export. File nhận được có tên bắt đầu bằng thunder-collection.':
    'Open the menu of each collection and choose Export. The file name starts with thunder-collection.',
  'Làm tương tự với từng môi trường ở mục Env.':
    'Do the same for each environment in the Env section.',
  'Bruno đã lưu mỗi collection thành một thư mục. Chọn thẳng thư mục đó, không cần xuất.':
    'Bruno already keeps each collection in a folder. Choose that folder, no export needed.',
  'Giá trị của biến bí mật không nằm trong thư mục, nên phải nhập lại sau.':
    'Values of secret variables are not in the folder, so enter them again later.',
  'Chưa tải được danh sách app': 'Could not load the list of apps',
  'Xuất dữ liệu ra file ở app cũ, rồi chọn file đó. Bạn được xem trước, chưa có gì bị ghi.':
    'Export your data to a file in the old app, then choose that file. You get a preview first, nothing is written yet.',
  'Chọn thư mục của {name}': 'Choose the {name} folder',
  'Chọn file của {name}': 'Choose the {name} files',
  'Chưa có request nào': 'No requests',
  'Xem bên trong': 'Look inside',
  'và {count} mục nữa': 'and {count} more',
  'Ngoài cùng': 'Top level',
  'Trong collection đang có': 'Inside an existing collection',
  'Đặt vào đâu': 'Where to put it',
  'Chọn chỗ này': 'Choose this place',
  '{count} mục đã có trong workspace': '{count} {count:item is|items are} already in the workspace',
  'Tạo bản sao hết': 'Copy all',
  'Cách xử lý {count} mục đã có': 'What to do with {count} existing {count:item|items}',
  'Xem thêm {count} chỗ': 'Show {count} more',
  'Ở dòng {line}': 'On line {line}',
  'Ở dòng {line}, cột {column}': 'On line {line}, column {column}',
  'Đang đọc…': 'Reading…',
  Dừng: 'Stop',
  'Đã nhập': 'Imported',
  '{count} collection': '{count} {count:collection|collections}',
  '{count} request': '{count} {count:request|requests}',
  '{count} môi trường': '{count} {count:environment|environments}',
  '{count} biến toàn cục': '{count} {count:global|globals}',
  '{count} folder': '{count} {count:folder|folders}',
  '{count} ví dụ': '{count} {count:example|examples}',
  '{count} biến': '{count} {count:variable|variables}',
  'Collection mới phải có tên': 'The new collection needs a name',
  'Môi trường mới phải có tên': 'The new environment needs a name',
  'Môi trường “{name}” vẫn đang giữ giá trị cũ.':
    'The environment “{name}” still has the old values.',
  'Chưa cập nhật được': 'Could not update',
  'Đã cập nhật {count} biến của “{name}”': 'Updated {count} {count:variable|variables} of “{name}”',
  'Chưa thôi theo dõi được': 'Could not stop watching',
  'Nhập…': 'Import…',
  'Xem lại những chỗ cần để ý của lần nhập vừa rồi': 'Review notes of the last import',
  'Nhập từ file': 'Import from a file',
  'Nhập vào đây…': 'Import here…',
  'Nhiều dữ liệu quá để kéo thả. Hãy bấm Chọn thư mục hoặc Chọn file.':
    'Too much data to drop. Use Choose a folder or Choose files instead.',
  'Không mở được {name}': 'Could not open {name}',
  'Chưa tải được danh sách định dạng': 'Could not load the list of formats',
  'Chưa đọc được': 'Could not read it',
  'Trong {count} file ở đây không có file nào nhập được':
    'None of the {count} {count:file|files} here can be imported',
  'Ở đây không có file nào': 'There are no files here',
  'Chưa đọc lại được file': 'Could not read the file again',
  'Chưa nhập được, workspace vẫn như cũ': 'Could not import. The workspace is unchanged.',
  'Chưa hoàn tác được': "Couldn't undo",
  'Đã hoàn tác, mọi thứ về như trước khi nhập':
    'Undone. Everything is as it was before the import.',
  'File .env của môi trường': "Environment's .env file",
  'Tên request lấy từ': 'Request names from',
  'Câu tóm tắt': 'Summary',
  'Chia folder': 'Folders',
  'Theo tag': 'By tag',
  'Theo địa chỉ': 'By address',
  'Không chia': 'No folders',
  'Dữ liệu điền sẵn': 'Sample data',
  'Giá trị ví dụ': 'Example values',
  'Tên kiểu, như {sample}': 'Type names, like {sample}',
  'Bật sẵn tham số không bắt buộc': 'Turn on optional parameters',
  'Tắt thì chúng vẫn nằm trong bảng, chỉ chưa gửi đi':
    'When off, they stay in the table but are not sent',
  'Lấy cả request đã ngừng dùng': 'Include deprecated requests',
  'Tên có thêm chữ {word}': '{word} is added to the name',
  'Tạo ví dụ từ các response trong đặc tả': 'Create examples from the responses in the spec',
  'Phiên bản SOAP': 'SOAP version',
  'Dùng khi service khai cả hai phiên bản': 'Used when the service declares both versions',
  'Điền cả phần tử không bắt buộc': 'Fill in optional elements too',
  'Tắt thì phong bì mẫu chỉ có phần tử bắt buộc':
    'When off, the sample envelope only has the required elements',
};

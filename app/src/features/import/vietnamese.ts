import type { Dictionary } from '@/i18n';

export const vietnamese: Dictionary = {
  'Update and keep my edits': 'Cập nhật và giữ chỗ tôi đã sửa',
  'You see what differs before anything changes.':
    'Bạn xem chỗ khác nhau trước khi có gì thay đổi.',
  'Review the differences': 'Xem chỗ khác nhau',
  'To get notified when the file changes, import it with Choose files. Dropped or pasted content has no file path.':
    'Muốn app báo khi file đổi thì nhập bằng nút Chọn file, vì kéo thả hay dán không cho biết file nằm ở đâu.',
  'Drop to import': 'Thả vào đây để nhập',
  'You get a preview first. Nothing is written yet.': 'Bạn được xem trước, chưa có gì bị ghi.',
  Add: 'Thêm',
  Changed: 'Đổi',
  'Remove, no longer in the file': 'Bỏ, không còn trong file',
  '{file} has changed': 'File {file} đã đổi',
  'Updating gives the environment “{name}” the new values below.':
    'Cập nhật thì environment “{name}” lấy các giá trị mới dưới đây.',
  Update: 'Cập nhật',
  'The values are the same. Only the comments in the file differ.':
    'Giá trị vẫn như cũ, chỉ có chú thích trong file là khác.',
  'Secret value, not shown here': 'Giá trị bí mật nên không hiện ở đây',
  '{count} {count:item|items} left to review': 'Còn {count} chỗ cần xem lại',
  'Open the list again': 'Mở lại danh sách',
  'Everything is in the workspace. Review the items below.':
    'Mọi thứ đã vào workspace. Bạn nên xem lại những chỗ dưới đây.',
  'Pasted text': 'Chữ vừa dán',
  'Every variable in this file is already in the collection {name}, so it is not selected. Tick the file if you still want the environment.':
    'Mọi variable trong file này đã có trong collection {name}, nên app không đặt sẵn là nhập thêm. Tích file này nếu bạn vẫn muốn có environment.',
  'Put into environment': 'Đưa vào environment',
  'New environment name': 'Tên environment mới',
  'Values are kept on this machine only. Workspace files hold the variable names, not the values.':
    'Giá trị chỉ được lưu trên máy này. File của workspace chỉ ghi tên variable, không ghi giá trị.',
  'Variables in the file': 'Variable trong file',
  'Keep {name} secret': 'Giữ bí mật {name}',
  'Watch this file and tell me when it changes': 'Theo dõi file này, báo khi nó đổi',
  'Stop watching': 'Thôi theo dõi',
  Watching: 'Đang theo dõi file',
  'See differences': 'Xem khác gì',
  '{file} has changed. This environment still has the old values.':
    'File {file} đã đổi, environment này vẫn đang giữ giá trị cũ.',
  "Can't find {path} anymore. The variables keep their imported values.":
    'Không còn thấy file {path}. Các variable vẫn giữ giá trị đã nhập.',
  'See how the file differs from the environment': 'Xem file khác gì với environment',
  '{count} .env files have changed': '{count} file .env đã đổi',
  'Nothing to import': 'Không có gì để nhập',
  '{count} {count:item|items} to review': '{count} chỗ cần xem lại',
  'How to read this file': 'Cách đọc file này',
  'Import {name}': 'Nhập {name}',
  '“{name}” is already in the workspace.': 'Đã có “{name}” trong workspace.',
  'When {name} already exists': 'Khi đã có {name}',
  'Make a copy': 'Tạo bản sao',
  'Replace the existing one': 'Thay bản đang có',
  'The existing one goes to the trash.': 'Bản đang có sẽ vào thùng rác.',
  'and {count} more {count:variable|variables}': 'và {count} variable nữa',
  'How to import globals': 'Cách nhập Globals',
  'Add missing ones only': 'Chỉ thêm variable chưa có',
  'Overwrite same names': 'Ghi đè variable cùng tên',
  "Don't import": 'Không nhập',
  '{count} already {count:exists|exist}': '{count} variable đã có',
  'Import {chosen} of {count} {count:file|files}': 'Nhập {chosen} trong {count} file',
  'Files to import': 'Các file sẽ nhập',
  'Skipped {count} unrecognized {count:file|files}': 'Bỏ qua {count} file không nhận ra',
  'and {count} more {count:file|files}': 'và {count} file nữa',
  "Can't be read": 'Không đọc được',
  'Migrate from another app': 'Chuyển từ app khác',
  Back: 'Quay lại',
  'This is a path on this machine. The app will read what is there so you can preview it.':
    'Đây là một đường dẫn trên máy này. App sẽ đọc những gì ở đó để xem trước.',
  Read: 'Đọc',
  "Imported, but the tree couldn't be reloaded": 'Đã nhập nhưng chưa tải lại được cây',
  Import: 'Nhập',
  'Migrate from another app…': 'Chuyển từ app khác…',
  'Preview import': 'Xem trước khi nhập',
  'Import {what}': 'Nhập {what}',
  'Nothing selected': 'Chưa chọn gì để nhập',
  'Imported {what}': 'Đã nhập {what}',
  'Choose files to import': 'Chọn file để nhập',
  'Choose a folder to import': 'Chọn folder để nhập',
  'Drop files or folders here to import into “{name}”':
    'Kéo file hoặc folder vào đây để nhập vào “{name}”',
  'Drop files or folders here': 'Kéo file hoặc folder vào đây',
  'Choose files': 'Chọn file',
  'Add files': 'Thêm file',
  'Or paste a cURL command, file content, a URL or a Git repository URL':
    'Hoặc dán lệnh cURL, nội dung file, URL web hay URL repo Git',
  'Or paste file content, a URL or a Git repository URL':
    'Hoặc dán nội dung file, URL web hay URL repo Git',
  'This is a URL. The app will download its content for a preview.':
    'Đây là một URL. App sẽ tải nội dung ở đó về để xem trước.',
  Download: 'Tải về',
  'This is a Git repository. The app copies it with git and the sign-in keys already on this machine.':
    'Đây là một repo Git. App chép về bằng git và khóa đăng nhập có sẵn trên máy này.',
  Branch: 'Branch',
  'Folder in the repository': 'Folder trong repo',
  'the whole repository': 'cả repo',
  'default branch': 'branch mặc định',
  'Default branch ({name})': 'Branch mặc định ({name})',
  'List branches': 'Xem các branch',
  'Search branches': 'Tìm branch',
  'No branch found': 'Không thấy branch nào',
  'Reads: {names}': 'Đọc được: {names}',
  'Everything: go to Settings, Account settings, Account, press Export Data, then Request Data Export. Postman emails a link to a ZIP file. The link works for 2 days.':
    'Lấy hết: vào Settings, Account settings, Account, bấm Export Data rồi Request Data Export. Postman gửi email có link tải file ZIP, link dùng được 2 ngày.',
  'One collection: open its three-dot menu, choose More, Export collection. Environments also have Export in their three-dot menu.':
    'Lấy một collection: mở menu ba chấm của nó, chọn More, Export collection. Environment cũng có Export trong menu ba chấm.',
  'On a team account only admins can export all data.':
    'Tài khoản nhóm thì chỉ người quản trị mới xuất được tất cả dữ liệu.',
  'SoapUI and ReadyAPI save each project as one .xml file. Choose that file.':
    'SoapUI và ReadyAPI lưu mỗi project thành một file .xml. Chọn thẳng file đó.',
  'For a project saved as a folder (composite), choose the whole folder.':
    'Project lưu dạng folder (composite) thì chọn cả folder.',
  'Choose the .jmx file of the test plan.': 'Chọn file .jmx của test plan.',
  'Keep the files read by CSV Data Set next to the .jmx file so the app brings them in.':
    'File dữ liệu mà CSV Data Set đọc thì để cạnh file .jmx để app mang theo.',
  'Open Preferences, Data, press Export all data and choose the Insomnia v5 format.':
    'Mở Preferences, mục Data, bấm Export all data rồi chọn định dạng Insomnia v5.',
  'For a single collection, use Export in its menu.':
    'Chỉ cần một collection thì dùng Export trong menu của collection đó.',
  'In the Collections panel, press Import / Export and choose Export as JSON.':
    'Ở khung Collections, bấm Import / Export rồi chọn Export as JSON.',
  'Environments are exported separately, with Import / Export in the Environments panel.':
    'Environment xuất riêng, cũng bằng nút Import / Export ở khung Environments.',
  'Open the menu of each collection and choose Export. The file name starts with thunder-collection.':
    'Mở menu của từng collection, chọn Export. File nhận được có tên bắt đầu bằng thunder-collection.',
  'Do the same for each environment in the Env section.':
    'Làm tương tự với từng environment ở mục Env.',
  'Bruno already keeps each collection in a folder. Choose that folder, no export needed.':
    'Bruno đã lưu mỗi collection thành một folder. Chọn thẳng folder đó, không cần xuất.',
  'Values of secret variables are not in the folder, so enter them again later.':
    'Giá trị của variable bí mật không nằm trong folder, nên phải nhập lại sau.',
  "Couldn't load the list of apps": 'Chưa tải được danh sách app',
  'Export your data to a file in the old app, then choose that file. You get a preview first, nothing is written yet.':
    'Xuất dữ liệu ra file ở app cũ, rồi chọn file đó. Bạn được xem trước, chưa có gì bị ghi.',
  'Choose the {name} folder': 'Chọn folder của {name}',
  'Choose the {name} files': 'Chọn file của {name}',
  'No requests': 'Chưa có request nào',
  'Look inside': 'Xem bên trong',
  'and {count} more': 'và {count} mục nữa',
  'Top level': 'Ngoài cùng',
  'Inside an existing collection': 'Trong collection đang có',
  'Where to put it': 'Đặt vào đâu',
  'Choose this place': 'Chọn chỗ này',
  '{count} {count:item is|items are} already in the workspace': '{count} mục đã có trong workspace',
  'Duplicate all': 'Tạo bản sao hết',
  'What to do with {count} existing {count:item|items}': 'Cách xử lý {count} mục đã có',
  'Show {count} more': 'Hiện thêm {count}',
  '{count} more {count:note|notes} not listed here': 'Còn {count} lời chú nữa không hiện ở đây',
  'On line {line}': 'Ở dòng {line}',
  'On line {line}, column {column}': 'Ở dòng {line}, cột {column}',
  'Reading…': 'Đang đọc…',
  Stop: 'Dừng',
  Imported: 'Đã nhập',
  '{count} {count:collection|collections}': '{count} collection',
  '{count} {count:request|requests}': '{count} request',
  '{count} {count:environment|environments}': '{count} environment',
  '{count} {count:global|globals}': '{count} Globals',
  '{count} {count:folder|folders}': '{count} folder',
  '{count} {count:example|examples}': '{count} example',
  '{count} {count:variable|variables}': '{count} variable',
  'The new collection needs a name': 'Collection mới phải có tên',
  'The new environment needs a name': 'Environment mới phải có tên',
  'The environment “{name}” still has the old values.':
    'Environment “{name}” vẫn đang giữ giá trị cũ.',
  "Couldn't update": 'Chưa cập nhật được',
  'Updated {count} {count:variable|variables} of “{name}”':
    'Đã cập nhật {count} variable của “{name}”',
  "Couldn't stop watching": 'Chưa thôi theo dõi được',
  'Import…': 'Nhập…',
  'Review notes of the last import': 'Xem lại những chỗ cần để ý của lần nhập vừa rồi',
  'Import from a file': 'Nhập từ file',
  'Import here…': 'Nhập vào đây…',
  'Too much data to drop. Use Choose a folder or Choose files instead.':
    'Nhiều dữ liệu quá để kéo thả. Hãy bấm Chọn folder hoặc Chọn file.',
  "Couldn't open {name}": 'Không mở được {name}',
  "Couldn't load the list of formats": 'Chưa tải được danh sách định dạng',
  "Couldn't read it": 'Chưa đọc được',
  'None of the {count} {count:file|files} here can be imported':
    'Trong {count} file ở đây không có file nào nhập được',
  'There are no files here': 'Ở đây không có file nào',
  "Couldn't read the file again": 'Chưa đọc lại được file',
  "Couldn't import. The workspace is unchanged.": 'Chưa nhập được, workspace vẫn như cũ',
  "Couldn't undo": 'Chưa hoàn tác được',
  'Undone. Everything is as it was before the import.':
    'Đã hoàn tác, mọi thứ về như trước khi nhập',
  "Environment's .env file": 'File .env của environment',
  'Request names from': 'Tên request lấy từ',
  Summary: 'Câu tóm tắt',
  Folders: 'Chia folder',
  'By tag': 'Theo tag',
  'By URL': 'Theo URL',
  'No folders': 'Không chia',
  'Sample data': 'Dữ liệu điền sẵn',
  'Example values': 'Giá trị example',
  'Type names, like {sample}': 'Tên kiểu, như {sample}',
  'Turn on optional parameters': 'Bật sẵn param không bắt buộc',
  'When off, they stay in the table but are not sent':
    'Tắt thì chúng vẫn nằm trong bảng, chỉ chưa gửi đi',
  'Include deprecated requests': 'Lấy cả request đã ngừng dùng',
  '{word} is added to the name': 'Tên có thêm chữ {word}',
  'Create examples from the responses in the spec': 'Tạo example từ các response trong đặc tả',
  'API calls only': 'Chỉ lấy lời gọi API',
  "Leave out the page's images, CSS, fonts and scripts": 'Bỏ ảnh, CSS, font và script của trang',
  'By host': 'Theo server',
  'By page': 'Theo trang',
  'Keep responses as examples': 'Giữ response làm example',
  'For collections saved in a project, drag its thunder-tests folder onto this window.':
    'Collection lưu trong dự án thì kéo folder thunder-tests vào cửa sổ này.',
  'Choose the project folder with your .http or .rest files, including http-client.env.json. No export needed.':
    'Chọn folder chứa các file .http hoặc .rest trong dự án, kể cả http-client.env.json. Không cần xuất.',
  'Look on this machine': 'Tìm trên máy này',
  'Look on this machine: {name}': 'Tìm trên máy này: {name}',
  'Nothing is read until you click, and only in:': 'Chỉ đọc khi bạn bấm, và chỉ đọc trong:',
  'Nothing is read until you click: your VS Code settings, to see whether you moved the data, then the folders below.':
    'Chỉ đọc khi bạn bấm: cài đặt của VS Code để biết bạn có đổi chỗ lưu không, rồi các folder dưới đây.',
  'Nothing is read until you click: the folder below, then the collection folders Bruno has opened.':
    'Chỉ đọc khi bạn bấm: folder dưới đây, rồi các folder collection Bruno đã mở.',
  'Searching…': 'Đang tìm…',
  'No {name} data in the folders above.': 'Không thấy dữ liệu của {name} ở những folder trên.',
  'Changed {when}': 'Sửa lúc {when}',
  Preview: 'Xem trước',
  'Preview {path}': 'Xem trước {path}',
  'SOAP version': 'Phiên bản SOAP',
  'Used when the service declares both versions': 'Dùng khi service khai cả hai phiên bản',
  'Fill in optional elements too': 'Điền cả phần tử không bắt buộc',
  'When off, the sample envelope only has the required elements':
    'Tắt thì phong bì mẫu chỉ có phần tử bắt buộc',
};

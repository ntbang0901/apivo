import type { Dictionary } from '@/i18n';

export const vietnamese: Dictionary = {
  'Ask servers for their method list': 'Tự hỏi server danh sách method',
  'After you enter a gRPC address, the app asks servers that have reflection. When off, it asks only when you click Reload.':
    'Gõ xong URL request gRPC thì hỏi server bật reflection. Tắt thì chỉ hỏi khi bấm Tải lại.',
  'Old versions kept per item': 'Số bản cũ được giữ cho mỗi phần tử',
  'Keep old versions for': 'Giữ bản cũ trong',
  'Change history': 'Change history',
  'Copies the app keeps on this machine. 0 means no limit.':
    'Bản app tự giữ trên máy này. Để 0 là không giới hạn.',
  'Older ones are removed when the workspace is opened. 0 keeps them forever.':
    'Cũ hơn thì tự xóa khi mở workspace. Để 0 là giữ mãi.',
  'Use a proxy': 'Đi qua proxy',
  "Uses the operating system's proxy and the HTTP_PROXY and HTTPS_PROXY variables.":
    'Dùng proxy của hệ điều hành và các variable HTTP_PROXY, HTTPS_PROXY.',
  'Every request goes through the proxy below.': 'Mọi request đi qua proxy đặt ở dưới.',
  'Always connects straight to the server.': 'Luôn nối thẳng tới server.',
  System: 'Theo hệ thống',
  'Leave empty': 'Để trống',
  Custom: 'Tự đặt',
  'Off§proxy': 'Không',
  Type: 'Loại',
  Host: 'Server',
  Port: 'Cổng',
  'Addresses that skip the proxy': 'URL đi thẳng, không qua proxy',
  'Separate them with commas. You can use *.': 'Cách nhau bằng dấu phẩy, dùng được dấu *.',
  'Tunnel http:// as well': 'Mở đường hầm cả với http://',
  'Normally only https:// goes through a CONNECT tunnel.':
    'Bình thường chỉ https:// mới đi qua đường hầm CONNECT.',
  Appearance: 'Giao diện',
  'Theme mode': 'Cách dùng theme',
  Theme: 'Theme',
  'Daytime theme': 'Theme ban ngày',
  'Nighttime theme': 'Theme ban đêm',
  'Match system': 'Theo máy sáng tối',
  'Single theme': 'Một theme',
  'Single light theme': 'Một theme sáng',
  'Single dark theme': 'Một theme tối',
  'Your system is in light mode, so the app is using {name}.':
    'Máy đang ở chế độ sáng, nên app đang dùng {name}.',
  'Your system is in dark mode, so the app is using {name}.':
    'Máy đang ở chế độ tối, nên app đang dùng {name}.',
  'Always uses one theme, even when your system switches between light and dark.':
    'Luôn dùng một theme, kể cả khi máy đổi sáng tối.',
  'Your settings name a theme this version does not have, so the default theme is used for now.':
    'Cài đặt đang giữ một theme mà bản app này không có, nên tạm dùng theme mặc định.',
  'This workspace has its own color, which replaces the accent color in the app. The samples below show each theme as it is.':
    'Workspace này có màu riêng, nên màu nhấn trên app lấy theo màu đó. Các mẫu dưới là màu gốc của theme.',
  'Day, when your system is light': 'Ban ngày, khi máy ở chế độ sáng',
  'Night, when your system is dark': 'Ban đêm, khi máy ở chế độ tối',
  'High contrast': 'Tương phản cao',
  '{name} (not in this version)': '{name} (bản app này không có)',
  'Color sources and licenses': 'Nguồn màu và giấy phép',
  'Some themes use public color palettes released under the MIT license. Text colors were made lighter or darker than the originals so they are easier to read.':
    'Một số theme dùng bảng màu công khai, phát hành theo giấy phép MIT. Màu chữ đã được chỉnh độ sáng so với bản gốc để dễ đọc hơn.',
  'Choose theme…': 'Chọn theme…',
  'Theme: match system': 'Theme: theo máy sáng tối',
  'Theme: {name}': 'Theme: {name}',
  'Using {name} day and night': 'Đang dùng {name} cả ngày lẫn đêm',
  'This theme does not match your system, so the app stopped following it.':
    'Theme này không cùng sáng tối với máy, nên app thôi đổi theo máy.',
  'Match system again': 'Theo máy lại',
  Language: 'Ngôn ngữ',
  'Interface size': 'Cỡ giao diện',
  'Response position': 'Vị trí response',
  'Variable table': 'Bảng variable',
  'One value column': 'Một cột giá trị',
  'Initial and Current': 'Initial và Current',
  Below: 'Bên dưới',
  Right: 'Bên phải',
  'Tabs and saving': 'Tab và lưu',
  'Single click opens a preview tab': 'Bấm một lần chỉ mở tạm',
  'A preview tab is replaced when you open something else. Edit it or double-click to keep it.':
    'Tab mở tạm bị thay khi mở phần tử khác. Sửa hoặc bấm đúp thì tab được giữ lại.',
  'Ask before closing a tab with unsaved changes': 'Hỏi trước khi đóng tab còn thay đổi chưa lưu',
  'Save automatically': 'Tự lưu',
  'Writes to the file one second after you stop typing. A request without a place still waits for you to choose one.':
    'Ghi vào file sau khi ngừng gõ một giây. Request chưa có chỗ lưu thì vẫn đợi bạn chọn.',
  'Choose a CA file': 'Chọn file CA',
  'Your certificates': 'Certificate của bạn',
  'When a server asks for a certificate, the app sends the one whose address matches.':
    'Server nào đòi certificate thì app gửi certificate có URL khớp.',
  'Add certificate': 'Thêm certificate',
  'Extra trusted CAs': 'CA được tin thêm',
  'Remove {name}': 'Bỏ {name}',
  'Add CA file': 'Thêm file CA',
  'Debug TLS': 'Gỡ lỗi TLS',
  'Write TLS session keys to a file': 'Ghi khóa phiên TLS ra file',
  'Lets Wireshark decrypt the traffic. Leave empty to write nothing.':
    'Để Wireshark giải mã được lưu lượng. Trống là không ghi.',
  "Anyone with this file can read what you sent. Delete it when you're done.":
    'Ai có file này đều đọc được những gì bạn đã gửi. Xong việc thì xóa nó đi.',
  'New certificate': 'Certificate mới',
  'Use this certificate': 'Dùng certificate này',
  'Delete certificate': 'Xóa certificate',
  'Leave empty to use it for every server.': 'Để trống là dùng cho mọi server.',
  'Certificate file': 'File certificate',
  'Key file': 'File khóa',
  'Leave empty if the key is in the same file as the certificate.':
    'Để trống nếu khóa nằm chung file với certificate.',
  'File password, if any': 'Mật khẩu của file, nếu có',
  'Record every send': 'Ghi lại mỗi lần gửi',
  'Stays on this machine. Secret variables and passwords in the request are masked before they are written. Turning it off still keeps collection run results, as set in “Number of collection runs to keep” below.':
    'Chỉ nằm trên máy này. Variable bí mật và mật khẩu trong request được che trước khi ghi. Tắt đi thì kết quả chạy collection vẫn được giữ, theo mục “Số run collection được giữ” ở dưới.',
  'Keep response bodies too': 'Giữ cả body của response',
  'Bodies are stored as they are. If the server returns tokens or private data, those are in the history too. Turn this off to keep only the status, headers and test results.':
    'Body được ghi nguyên văn. Nếu server trả về token hay dữ liệu riêng thì chúng cũng nằm trong history. Tắt đi thì chỉ giữ status, header và kết quả test.',
  'Largest body to keep': 'Body lớn nhất được giữ',
  'Anything larger is kept without its body. 0 means no limit.':
    'Lớn hơn thì không giữ body. Để 0 là không giới hạn.',
  'Number of sends to keep': 'Số lần gửi được giữ',
  'Older ones are deleted, except the pinned ones.': 'Cũ hơn thì tự xóa, trừ những lần đã ghim.',
  'Collection runs': 'Chạy collection',
  'Mock runs kept': 'Số run mock được giữ',
  'Counted per mock. Older runs are deleted with their logs.':
    'Tính riêng cho từng mock. Cũ hơn thì xóa cùng log của nó.',
  'Number of collection runs to keep': 'Số run collection được giữ',
  'Recent runs of each monitor kept in detail':
    'Số lượt chạy gần nhất của mỗi monitor còn giữ chi tiết',
  'Failed runs of each monitor kept in detail': 'Số lượt hỏng của mỗi monitor còn giữ chi tiết',
  'Days to keep monitor results': 'Số ngày giữ kết quả monitor',
  'Older ones are deleted. Response bodies follow the two body settings above.':
    'Cũ hơn thì tự xóa. Body của response theo hai mục về body ở trên.',
  'Stored now': 'Đang giữ',
  "This workspace's history": 'History của workspace này',
  '{count} {count:send|sends}, {kept} pinned, {size}':
    '{count} lần gửi, {kept} lần đã ghim, chiếm {size}',
  'Data from other apps': 'Dữ liệu từ app khác',
  'Migrate from Postman or another app': 'Chuyển từ Postman hay app khác',
  'Also takes the ZIP file Postman sends when you export all your data.':
    'Nhận cả file ZIP mà Postman gửi khi bạn xuất toàn bộ dữ liệu.',
  'Move…': 'Chuyển…',
  'Where your data is': 'Dữ liệu nằm ở đâu',
  'This workspace': 'Workspace này',
  Show: 'Hiện',
  'History, cookies, local values and settings': 'History, cookie, giá trị riêng và cài đặt',
  General: 'Chung',
  'Log of app errors': 'Log những lần app gặp lỗi',
  'Command line': 'Dòng lệnh',
  'Use the {cli} command in the terminal': 'Dùng lệnh {cli} trong terminal',
  'Send requests, run collections and open workspaces right from the terminal.':
    'Gửi request, chạy collection và mở workspace ngay trong terminal.',
  'The {cli} command for your terminal': 'Lệnh {cli} cho terminal',
  'Asking your terminal…': 'Đang hỏi terminal của bạn…',
  "Couldn't ask your terminal": 'Chưa hỏi được terminal',
  "This version doesn't come with an {cli} command to install.":
    'Bản đang chạy không kèm lệnh {cli} để cài.',
  'Will be placed at {path}, no password needed. The terminal inside the app already has it.':
    'Sẽ đặt ở {path}, không cần mật khẩu. Terminal nằm trong app thì đã có sẵn lệnh này.',
  'Installed at {path}. It updates together with the app.':
    'Đã cài ở {path}. Cập nhật app thì lệnh cũng mới theo.',
  'The command at {path} points to another copy of the app: {target}':
    'Lệnh ở {path} đang trỏ tới một bản app khác: {target}',
  "There is already a command with this name at {path}. The app didn't put it there, so it leaves it alone.":
    'Đã có một lệnh cùng tên ở {path}, không phải do app đặt nên app không đụng vào nó.',
  Install: 'Cài',
  Remove: 'Gỡ',
  'Check again': 'Kiểm tra lại',
  'The {cli} command is installed': 'Đã cài lệnh {cli}',
  'Open a new terminal and type {cli}.': 'Mở một terminal mới rồi gõ {cli}.',
  "Couldn't install the {cli} command": 'Chưa cài được lệnh {cli}',
  'The {cli} command is removed': 'Đã gỡ lệnh {cli}',
  "Couldn't remove the {cli} command": 'Chưa gỡ được lệnh {cli}',
  "Your terminal doesn't look for commands in this folder yet. Run the command below once, then open a new terminal.":
    'Terminal của bạn chưa tìm lệnh ở folder này. Chạy lệnh dưới đây một lần rồi mở terminal mới.',
  'Copy this command': 'Sao chép lệnh sửa',
  'Type it in the terminal': 'Gõ sẵn vào terminal',
  'Type in the terminal: {command}': 'Gõ sẵn vào terminal: {command}',
  'Copy: {command}': 'Sao chép: {command}',
  'A few commands to start with': 'Vài lệnh để bắt đầu',
  'Opens the current folder in the app. “{cli} .” is a shorter way.':
    'Mở folder đang đứng bằng app. “{cli} .” là cách gõ ngắn hơn.',
  'Sends a request and prints the response.': 'Gửi một request rồi in response ra.',
  'Runs a Postman collection file. It fails when a test fails, so you can use it in CI.':
    'Chạy một file collection của Postman. Có test hỏng thì lệnh báo lỗi, nên dùng được trong CI.',
  'Shows every command and option.': 'Xem hết các lệnh và tùy chọn.',
  Editor: 'Soạn thảo',
  Sending: 'Cách gửi',
  Certificates: 'Certificate',
  Shortcuts: 'Phím tắt',
  Data: 'Dữ liệu',
  'Largest size of the dataset cache': 'Bản đệm của dataset được chiếm nhiều nhất',
  'Data files are loaded here so queries are fast. When it is full, the least used copies are dropped.':
    'File dữ liệu được nạp vào đây để query nhanh. Đầy thì bản lâu không dùng bị bỏ.',
  About: 'Giới thiệu',
  'Search by command name': 'Tìm theo tên lệnh',
  'No matching commands': 'Không có lệnh nào khớp',
  None: 'Không',
  'Change the shortcut for “{name}”': 'Đổi phím tắt của “{name}”',
  'Shortcut for “{name}”': 'Phím tắt cho “{name}”',
  'Reassign shortcut': 'Lấy phím này',
  'Use this shortcut': 'Dùng phím này',
  'No shortcut': 'Không dùng phím tắt',
  'Press a key combination': 'Bấm tổ hợp phím',
  'Include ⌘, Ctrl or Alt, or use an F key.': 'Phải kèm ⌘, Ctrl hoặc Alt, hay dùng một phím F.',
  '“{name}” uses this shortcut and will lose it.': '“{name}” đang dùng phím này và sẽ mất nó.',
  "Couldn't store the password": 'Chưa cất được mật khẩu',
  'Set, type to replace it': 'Đã có, gõ để thay',
  'Applies to every request unless a collection, a folder or the request itself says otherwise.':
    'Áp dụng cho mọi request, trừ khi collection, folder hoặc chính request đó đặt khác đi.',
  'Automatic headers': 'Header tự thêm',
  'Keeps servers and proxies from returning a cached copy.':
    'Để server và proxy không trả lại bản đã lưu.',
  'A unique ID for every send': 'Mã riêng cho mỗi lần gửi',
  'The header that carries this ID, so you can find a send in the server log. Leave empty to skip it.':
    'Tên header mang mã này, để tìm lần gửi trong log của server. Trống là không gửi.',
  Limits: 'Giới hạn',
  'Largest response': 'Response lớn nhất',
  'Stops downloading past this size. 0 means no limit.':
    'Nhiều hơn thì dừng tải. 0 là không giới hạn.',
  'Longest script run': 'Script chạy lâu nhất',
  'Scripts are stopped past this time. 0 means no limit.': 'Quá thì bị dừng. 0 là không giới hạn.',
  'Let requests send files outside the workspace folder':
    'Cho request gửi file nằm ngoài folder workspace',
  "When off, a collection from someone else can't quietly send your private files.":
    'Tắt thì collection lấy từ người khác không lén gửi được file riêng của bạn đi.',
  'Indent with tabs': 'Thụt dòng bằng ký tự Tab',
  'Wrap long lines': 'Xuống dòng khi hết chỗ',
  'Show line numbers': 'Hiện số dòng',
  'Use Vim keys': 'Dùng phím của Vim',
  'Only in multi-line editors.': 'Chỉ trong các khung soạn nhiều dòng.',
  Font: 'Font chữ',
  'Leave empty for IBM Plex Mono, which comes with the app.':
    'Để trống là IBM Plex Mono, font đi kèm app.',
  'Font size': 'Cỡ chữ',
  'Indent size': 'Mỗi cấp thụt vào',
  '{count} spaces': '{count} dấu cách',
  Preview: 'Xem trước',
  'An API client that runs entirely on your machine. No account and no telemetry.':
    'App gọi API chạy hoàn toàn trên máy của bạn. Không tài khoản, không gửi số liệu đi đâu.',
  'Operating system': 'Hệ điều hành',
  License: 'Giấy phép',
  'Report a problem': 'Báo lỗi',
  Diagnostics: 'Thông tin chẩn đoán',
  'App version, operating system and app log, ready to paste into a bug report. Requests, addresses and folders are left out.':
    'Phiên bản, hệ điều hành và log của app, để dán vào nơi báo lỗi. Không có request, URL hay folder nào.',
  'Settings pages': 'Các trang cài đặt',
  'SOCKS5, the proxy looks up addresses': 'SOCKS5, proxy tìm URL',
  'SOCKS4a, the proxy looks up addresses': 'SOCKS4a, proxy tìm URL',
  'Keyboard shortcuts': 'Xem các phím tắt',
  Content: 'Nội dung',
  'Response format detection': 'Nhận dạng response',
  'You can override it per request with the content type button above the body.':
    'Đổi riêng cho từng request được, bằng nút cạnh tên loại nội dung.',
  'From the header': 'Theo header',
  'If the header is missing or clearly wrong, the app looks at the content.':
    'Header thiếu hoặc rõ ràng là sai thì app nhìn vào nội dung.',
  'Try JSON first': 'Thử JSON trước',
  'Anything that parses as JSON is shown as JSON, whatever the server says.':
    'Đọc được như JSON thì hiện là JSON, dù server khai loại khác.',
  Links: 'Đường link',
  'Keep headers when opening links from a response': 'Giữ header khi mở link từ response',
  'Copies the request headers and authorization to the new request, only when the link points to the same server. Links to other servers never carry them, because they may contain secrets.':
    'Chép header và cách authorization của request sang request mới, chỉ khi link cùng server. Link sang server khác không bao giờ mang theo, vì trong đó có thể có bí mật.',
  'Show the method or an icon next to the tab name': 'Hiện method hoặc biểu tượng cạnh tên tab',
  'Wrap tabs onto more rows when they run out of room': 'Hết chỗ thì xếp tab thành nhiều hàng',
  'When off, the tab row scrolls sideways.': 'Tắt thì hàng tab cuộn ngang.',
  'When off, your changes are kept as a draft. Reopen the tab to continue.':
    'Tắt thì thay đổi được giữ làm bản nháp, mở lại tab là thấy tiếp.',
  'Automatic§width': 'Tùy bề ngang',
  'Bars, panels and their sizes go back to how they were at first. No tabs are closed.':
    'Các thanh, các khung và cỡ của chúng về như lúc mới cài. Không đóng tab nào.',
  Reset: 'Đặt lại',
  'Close brackets automatically': 'Tự đóng ngoặc',
  'Close quotes automatically': 'Tự đóng dấu nháy',
  'Suggest variables while typing': 'Gợi ý variable khi gõ',
  'Proxy type': 'Loại proxy',
  'Proxy host': 'Server của proxy',
  'Proxy port': 'Cổng của proxy',
  'Proxy username': 'Tên đăng nhập proxy',
  'Keyboard layout': 'Bộ phím',
  'Use keyboard shortcuts': 'Dùng phím tắt',
  'When off, commands only run from buttons, menus and the command palette.':
    'Tắt thì mọi lệnh chỉ còn chạy từ nút, menu và bảng lệnh.',
  'Choosing another one replaces every shortcut you changed.':
    'Chọn bộ khác thì những phím bạn tự đổi được thay hết.',
  '{app} default': 'Mặc định của {app}',
  'Like Postman': 'Giống Postman',
  'Like VS Code': 'Giống VS Code',
  'Your own': 'Bạn tự sắp',
  'Switched to the “{name}” keyboard layout': 'Đã đổi sang bộ phím “{name}”',
  'Looking for': 'Đang tìm phím',
  'Find by pressing keys': 'Tìm bằng cách bấm phím',
  'Press a key combination to see which command uses it.':
    'Bấm thử một tổ hợp phím để biết lệnh nào đang dùng nó.',
  'No command uses this shortcut': 'Chưa lệnh nào dùng phím này',
  'Same shortcut as “{name}”.': 'Trùng phím với “{name}”.',
  'Search settings': 'Tìm cài đặt',
  'Results for “{query}”': 'Kết quả cho “{query}”',
  'No matching settings': 'Không có cài đặt nào khớp',
  'Stop searching': 'Thôi tìm',
  'Try another word, such as proxy, font or history.':
    'Thử một từ khác, ví dụ proxy, font chữ hay history.',
  'App settings': 'Cài đặt của app',
  'Move to another machine': 'Mang sang máy khác',
  'The file leaves out proxy and certificate passwords. Type them again on the new machine.':
    'File không có mật khẩu proxy và mật khẩu certificate, sang máy mới phải gõ lại.',
  'Back up the whole workspace': 'Sao lưu cả workspace',
  'An {app} ZIP with every collection, environment and global variable. Secret values, history, cookies and the vault are not in it.':
    'File ZIP của {app} gồm mọi collection, environment và Globals. Giá trị bí mật, history, cookie và Vault không nằm trong file.',
  'Back up…': 'Sao lưu…',
  'Data dump for Postman': 'Data dump cho Postman',
  'A ZIP laid out the way Postman exports all data, to take into Postman.':
    'File ZIP theo cách Postman xuất toàn bộ dữ liệu, để đưa sang Postman.',
  'Export settings…': 'Xuất cài đặt…',
  'Import settings…': 'Nhập cài đặt…',
  'Export settings': 'Xuất cài đặt',
  'Import settings': 'Nhập cài đặt',
  "Couldn't export the settings": 'Chưa xuất được cài đặt',
  'Settings exported': 'Đã xuất cài đặt',
  "Couldn't read the settings file": 'Chưa đọc được file cài đặt',
  'This file matches your current settings': 'File này giống hệt cài đặt đang dùng',
  'Settings imported': 'Đã nhập cài đặt',
  'Reset every setting to its default': 'Đưa mọi cài đặt về mặc định',
  "Couldn't reset the settings": 'Chưa đặt lại được cài đặt',
  'Every setting is back to its default': 'Mọi cài đặt đã về mặc định',
  '{count} {count:setting|settings} will change. The rest stay as they are.':
    '{count} mục sẽ đổi. Những mục khác giữ nguyên.',
  'Nothing will change.': 'Không có mục nào đổi.',
  Import: 'Nhập',
  "This version of the app doesn't understand these, so they are skipped: {names}":
    'Bản app này không hiểu, nên bỏ qua: {names}',
  'to§into': 'thành',
  'Keep deleted items in the trash': 'Giữ thứ đã xóa trong thùng rác',
  'Keep AI chats': 'Giữ cuộc chat với AI',
  'Older conversations are deleted when the app starts. 0 keeps them forever.':
    'Cuộc chat cũ hơn sẽ bị xóa khi app khởi động. Đặt 0 để giữ mãi.',
  'Older items are deleted permanently when you open a workspace. 0 keeps them forever.':
    'Quá hạn thì bị xóa hẳn khi bạn mở một workspace. 0 là giữ mãi.',
  days: 'ngày',
  'See and restore what you deleted': 'Xem và lấy lại những thứ đã xóa',
  'Lock the vault when idle': 'Tự khóa Vault khi không dùng',
  'Lock the vault when the computer sleeps': 'Khóa Vault khi máy ngủ',
  'When a script uses the vault': 'Khi script dùng Vault',
  'Keep values from external stores': 'Giữ giá trị lấy từ kho ngoài',
  'Values stay in memory only, for up to 60 minutes. 0 fetches them again for every request.':
    'Giá trị chỉ nằm trong bộ nhớ, tối đa 60 phút. Để 0 là mỗi request lấy lại từ kho.',
  'Ask first': 'Hỏi trước',
  'Always deny': 'Luôn từ chối',
  'Locking the vault': 'Khóa Vault',
  'Only applies when the vault has a password. 0 means never lock.':
    'Chỉ có tác dụng khi Vault có mật khẩu. Để 0 là không tự khóa.',
  "You'll need to type the vault password again after waking the computer.":
    'Mở máy ra thì phải gõ mật khẩu của Vault lại.',
  'When asked, you can allow once, always allow a collection, or deny.':
    'Hỏi trước thì bạn chọn cho phép một lần, luôn cho phép với một collection, hoặc từ chối.',
  min: 'phút',
  Scripts: 'Script',
  'External secret stores': 'Kho bí mật ngoài',
};

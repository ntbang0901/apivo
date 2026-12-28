import type { Dictionary } from '@/i18n';

export const english: Dictionary = {
  'Tự hỏi server danh sách method': 'Ask servers for their method list',
  'Gõ xong địa chỉ request gRPC thì hỏi server bật reflection. Tắt thì chỉ hỏi khi bấm Tải lại.':
    'After you enter a gRPC address, the app asks servers that have reflection. When off, it asks only when you click Reload.',
  'Số bản cũ được giữ cho mỗi phần tử': 'Old versions kept per item',
  'Giữ bản cũ trong': 'Keep old versions for',
  'Lịch sử thay đổi': 'Change history',
  'Bản app tự giữ trên máy này. Để 0 là không giới hạn.':
    'Copies the app keeps on this computer. 0 means no limit.',
  'Cũ hơn thì tự xóa khi mở workspace. Để 0 là giữ mãi.':
    'Older ones are removed when the workspace is opened. 0 keeps them forever.',
  'Đi qua proxy': 'Use a proxy',
  'Dùng proxy của hệ điều hành và các biến HTTP_PROXY, HTTPS_PROXY.':
    "Uses the operating system's proxy and the HTTP_PROXY and HTTPS_PROXY variables.",
  'Mọi request đi qua proxy đặt ở dưới.': 'Every request goes through the proxy below.',
  'Luôn nối thẳng tới server.': 'Always connects straight to the server.',
  'Theo hệ thống': 'System',
  'Để trống': 'Empty',
  'Tự đặt': 'Custom',
  'Không§đi qua proxy': 'Off',
  Loại: 'Type',
  'Máy chủ': 'Host',
  Cổng: 'Port',
  'Địa chỉ đi thẳng, không qua proxy': 'Addresses that skip the proxy',
  'Cách nhau bằng dấu phẩy, dùng được dấu *.': 'Separate them with commas. You can use *.',
  'Mở đường hầm cả với http://': 'Tunnel http:// as well',
  'Bình thường chỉ https:// mới đi qua đường hầm CONNECT.':
    'Normally only https:// goes through a CONNECT tunnel.',
  'Giao diện': 'Appearance',
  'Cách dùng theme': 'Theme mode',
  'Theme luôn dùng': 'Theme',
  'Theme ban ngày': 'Daytime theme',
  'Theme ban đêm': 'Nighttime theme',
  'Theo máy sáng tối': 'Match system',
  'Một theme': 'Single theme',
  'Một theme sáng': 'Single light theme',
  'Một theme tối': 'Single dark theme',
  'Máy đang ở chế độ sáng, nên app đang dùng {name}.':
    'Your system is in light mode, so the app is using {name}.',
  'Máy đang ở chế độ tối, nên app đang dùng {name}.':
    'Your system is in dark mode, so the app is using {name}.',
  'Luôn dùng một theme, kể cả khi máy đổi sáng tối.':
    'Always uses one theme, even when your system switches between light and dark.',
  'Cài đặt đang giữ một theme mà bản app này không có, nên tạm dùng theme mặc định.':
    'Your settings name a theme this version does not have, so the default theme is used for now.',
  'Workspace này có màu riêng, nên màu nhấn trên app lấy theo màu đó. Các mẫu dưới là màu gốc của theme.':
    'This workspace has its own color, which replaces the accent color in the app. The samples below show each theme as it is.',
  'Ban ngày, khi máy ở chế độ sáng': 'Day, when your system is light',
  'Ban đêm, khi máy ở chế độ tối': 'Night, when your system is dark',
  'Tương phản cao': 'High contrast',
  '{name} (bản app này không có)': '{name} (not in this version)',
  'Nguồn màu và giấy phép': 'Color sources and licenses',
  'Một số theme dùng bảng màu công khai, phát hành theo giấy phép MIT. Màu chữ đã được chỉnh độ sáng so với bản gốc để dễ đọc hơn.':
    'Some themes use public color palettes released under the MIT license. Text colors were made lighter or darker than the originals so they are easier to read.',
  'Chọn theme…': 'Choose theme…',
  'Theme: theo máy sáng tối': 'Theme: match system',
  'Theme: {name}': 'Theme: {name}',
  'Đang dùng {name} cả ngày lẫn đêm': 'Using {name} day and night',
  'Theme này không cùng sáng tối với máy, nên app thôi đổi theo máy.':
    'This theme does not match your system, so the app stopped following it.',
  'Theo máy lại': 'Match system again',
  'Ngôn ngữ': 'Language',
  'Cỡ giao diện': 'Interface size',
  'Chỗ hiện response': 'Response position',
  'Bảng biến': 'Variable table',
  'Một cột giá trị': 'One value column',
  'Initial và Current': 'Initial and Current',
  'Bên dưới': 'Below',
  'Bên phải': 'Right',
  'Tab và lưu': 'Tabs and saving',
  'Bấm một lần chỉ mở tạm': 'Single click opens a preview tab',
  'Tab mở tạm bị thay khi mở phần tử khác. Sửa hoặc bấm đúp thì tab được giữ lại.':
    'A preview tab is replaced when you open something else. Edit it or double-click to keep it.',
  'Hỏi trước khi đóng tab còn thay đổi chưa lưu': 'Ask before closing a tab with unsaved changes',
  'Tự lưu': 'Save automatically',
  'Ghi vào file sau khi ngừng gõ một giây. Request chưa có chỗ lưu thì vẫn đợi bạn chọn.':
    'Writes to the file one second after you stop typing. A request without a place still waits for you to choose one.',
  'Chọn file CA': 'Choose a CA file',
  'Chứng chỉ của bạn': 'Your certificates',
  'Server nào đòi chứng chỉ thì app gửi chứng chỉ có địa chỉ khớp.':
    'When a server asks for a certificate, the app sends the one whose address matches.',
  'Thêm chứng chỉ': 'Add certificate',
  'CA được tin thêm': 'Extra trusted CAs',
  'Bỏ {name}': 'Remove {name}',
  'Thêm file CA': 'Add CA file',
  'Gỡ lỗi TLS': 'Debug TLS',
  'Ghi khóa phiên TLS ra file': 'Write TLS session keys to a file',
  'Để Wireshark giải mã được lưu lượng. Trống là không ghi.':
    'Lets Wireshark decrypt the traffic. Leave empty to write nothing.',
  'Ai có file này đều đọc được những gì bạn đã gửi. Xong việc thì xóa nó đi.':
    "Anyone with this file can read what you sent. Delete it when you're done.",
  'Chứng chỉ mới': 'New certificate',
  'Dùng chứng chỉ này': 'Use this certificate',
  'Xóa chứng chỉ': 'Delete certificate',
  'Để trống là dùng cho mọi server.': 'Leave empty to use it for every server.',
  'File chứng chỉ': 'Certificate file',
  'File khóa': 'Key file',
  'Để trống nếu khóa nằm chung file với chứng chỉ.':
    'Leave empty if the key is in the same file as the certificate.',
  'Mật khẩu của file, nếu có': 'File password, if any',
  'Ghi lại mỗi lần gửi': 'Record every send',
  'Chỉ nằm trên máy này. Biến bí mật và mật khẩu trong request được che trước khi ghi. Tắt đi thì kết quả chạy collection vẫn được giữ, theo mục “Số lần chạy collection được giữ” ở dưới.':
    'Stays on this machine. Secret variables and passwords in the request are masked before they are written. Turning it off still keeps collection run results, as set in “Number of collection runs to keep” below.',
  'Giữ cả body của response': 'Keep response bodies too',
  'Body được ghi nguyên văn. Nếu server trả về token hay dữ liệu riêng thì chúng cũng nằm trong lịch sử. Tắt đi thì chỉ giữ mã trạng thái, header và kết quả kiểm tra.':
    'Bodies are stored as they are. If the server returns tokens or private data, those are in the history too. Turn this off to keep only the status, headers and test results.',
  'Body lớn nhất được giữ': 'Largest body to keep',
  'Lớn hơn thì không giữ body. Để 0 là không giới hạn.':
    'Anything larger is kept without its body. 0 means no limit.',
  'Số lần gửi được giữ': 'Number of sends to keep',
  'Cũ hơn thì tự xóa, trừ những lần đã ghim.': 'Older ones are deleted, except the pinned ones.',
  'Chạy collection': 'Collection runs',
  'Số lần chạy mock được giữ': 'Mock runs kept',
  'Tính riêng cho từng mock. Cũ hơn thì xóa cùng log của nó.':
    'Counted per mock. Older runs are deleted with their logs.',
  'Số lần chạy collection được giữ': 'Number of collection runs to keep',
  'Số lượt chạy gần nhất của mỗi monitor còn giữ chi tiết':
    'Recent runs of each monitor kept in detail',
  'Số lượt hỏng của mỗi monitor còn giữ chi tiết': 'Failed runs of each monitor kept in detail',
  'Số ngày giữ kết quả monitor': 'Days to keep monitor results',
  'Cũ hơn thì tự xóa. Body của response theo hai mục về body ở trên.':
    'Older ones are deleted. Response bodies follow the two body settings above.',
  'Đang giữ': 'Stored now',
  'Lịch sử của workspace này': "This workspace's history",
  '{count} lần gửi, {kept} lần đã ghim, chiếm {size}':
    '{count} {count:send|sends}, {kept} pinned, {size}',
  'Dữ liệu từ app khác': 'Data from other apps',
  'Chuyển từ Postman hay app khác': 'Move from Postman or another app',
  'Nhận cả file ZIP mà Postman gửi khi bạn xuất toàn bộ dữ liệu.':
    'Also takes the ZIP file Postman sends when you export all your data.',
  'Chuyển…': 'Move…',
  'Dữ liệu nằm ở đâu': 'Where your data is',
  'Workspace này': 'This workspace',
  Hiện: 'Show',
  'Lịch sử, cookie, giá trị riêng và cài đặt': 'History, cookies, local values and settings',
  Chung: 'General',
  'Nhật ký những lần app gặp lỗi': 'Log of app errors',
  'Dòng lệnh': 'Command line',
  'Dùng lệnh {cli} trong terminal': 'Use the {cli} command in the terminal',
  'Gửi request, chạy collection và mở workspace ngay trong terminal.':
    'Send requests, run collections and open workspaces right from the terminal.',
  'Lệnh {cli} cho terminal': 'The {cli} command for your terminal',
  'Đang hỏi terminal của bạn…': 'Asking your terminal…',
  'Chưa hỏi được terminal': "Couldn't ask your terminal",
  'Bản đang chạy không kèm lệnh {cli} để cài.':
    "This version doesn't come with an {cli} command to install.",
  'Sẽ đặt ở {path}, không cần mật khẩu. Terminal nằm trong app thì đã có sẵn lệnh này.':
    'Will be placed at {path}, no password needed. The terminal inside the app already has it.',
  'Đã cài ở {path}. Cập nhật app thì lệnh cũng mới theo.':
    'Installed at {path}. It updates together with the app.',
  'Lệnh ở {path} đang trỏ tới một bản app khác: {target}':
    'The command at {path} points to another copy of the app: {target}',
  'Đã có một lệnh cùng tên ở {path}, không phải do app đặt nên app không đụng vào nó.':
    "There is already a command with this name at {path}. The app didn't put it there, so it leaves it alone.",
  Cài: 'Install',
  Gỡ: 'Remove',
  'Kiểm tra lại': 'Check again',
  'Đã cài lệnh {cli}': 'The {cli} command is installed',
  'Mở một terminal mới rồi gõ {cli}.': 'Open a new terminal and type {cli}.',
  'Chưa cài được lệnh {cli}': "Couldn't install the {cli} command",
  'Đã gỡ lệnh {cli}': 'The {cli} command is removed',
  'Chưa gỡ được lệnh {cli}': "Couldn't remove the {cli} command",
  'Terminal của bạn chưa tìm lệnh ở thư mục này. Chạy lệnh dưới đây một lần rồi mở terminal mới.':
    "Your terminal doesn't look for commands in this folder yet. Run the command below once, then open a new terminal.",
  'Sao chép lệnh sửa': 'Copy this command',
  'Gõ sẵn vào terminal': 'Type it in the terminal',
  'Gõ sẵn vào terminal: {command}': 'Type in the terminal: {command}',
  'Sao chép: {command}': 'Copy: {command}',
  'Vài lệnh để bắt đầu': 'A few commands to start with',
  'Mở thư mục đang đứng bằng app. “{cli} .” là cách gõ ngắn hơn.':
    'Opens the current folder in the app. “{cli} .” is a shorter way.',
  'Gửi một request rồi in response ra.': 'Sends a request and prints the response.',
  'Chạy một file collection của Postman. Có test hỏng thì lệnh báo lỗi, nên dùng được trong CI.':
    'Runs a Postman collection file. It fails when a test fails, so you can use it in CI.',
  'Xem hết các lệnh và tùy chọn.': 'Shows every command and option.',
  'Soạn thảo': 'Editor',
  'Cách gửi': 'Sending',
  'Chứng chỉ': 'Certificates',
  'Phím tắt': 'Shortcuts',
  'Dữ liệu': 'Data',
  'Bản đệm của dataset được chiếm nhiều nhất': 'Largest size of the dataset cache',
  'File dữ liệu được nạp vào đây để hỏi nhanh. Đầy thì bản lâu không dùng bị bỏ.':
    'Data files are loaded here so queries are fast. When it is full, the least used copies are dropped.',
  'Giới thiệu': 'About',
  'Tìm theo tên lệnh': 'Search by command name',
  'Không có lệnh nào khớp': 'No matching commands',
  'Không có': 'None',
  'Đổi phím tắt của “{name}”': 'Change the shortcut for “{name}”',
  'Phím tắt cho “{name}”': 'Shortcut for “{name}”',
  'Lấy phím này': 'Take this shortcut',
  'Dùng phím này': 'Use this shortcut',
  'Không dùng phím tắt': 'No shortcut',
  'Bấm tổ hợp phím': 'Press a key combination',
  'Phải kèm ⌘, Ctrl hoặc Alt, hay dùng một phím F.': 'Include ⌘, Ctrl or Alt, or use an F key.',
  '“{name}” đang dùng phím này và sẽ mất nó.': '“{name}” uses this shortcut and will lose it.',
  'Chưa cất được mật khẩu': "Couldn't store the password",
  'Đã có, gõ để thay': 'Set, type to replace it',
  'Áp dụng cho mọi request, trừ khi collection, folder hoặc chính request đó đặt khác đi.':
    'Applies to every request unless a collection, a folder or the request itself says otherwise.',
  'Header tự thêm': 'Automatic headers',
  'Để server và proxy không trả lại bản đã lưu.':
    'Keeps servers and proxies from returning a cached copy.',
  'Mã riêng cho mỗi lần gửi': 'A unique ID for every send',
  'Tên header mang mã này, để tìm lần gửi trong log của server. Trống là không gửi.':
    'The header that carries this ID, so you can find a send in the server log. Leave empty to skip it.',
  'Giới hạn': 'Limits',
  'Response lớn nhất': 'Largest response',
  'Nhiều hơn thì dừng tải. 0 là không giới hạn.':
    'Stops downloading past this size. 0 means no limit.',
  'Script chạy lâu nhất': 'Longest script run',
  'Quá thì bị dừng. 0 là không giới hạn.': 'Scripts are stopped past this time. 0 means no limit.',
  'Cho request gửi file nằm ngoài thư mục workspace':
    'Let requests send files outside the workspace folder',
  'Tắt thì collection lấy từ người khác không lén gửi được file riêng của bạn đi.':
    "When off, a collection from someone else can't quietly send your private files.",
  'Thụt dòng bằng ký tự Tab': 'Indent with tabs',
  'Xuống dòng khi hết chỗ': 'Wrap long lines',
  'Hiện số dòng': 'Show line numbers',
  'Dùng phím của Vim': 'Use Vim keys',
  'Chỉ trong các khung soạn nhiều dòng.': 'Only in multi-line editors.',
  'Font chữ': 'Font',
  'Để trống là IBM Plex Mono, font đi kèm app.':
    'Leave empty for IBM Plex Mono, which comes with the app.',
  'Cỡ chữ': 'Font size',
  'Mỗi cấp thụt vào': 'Indent size',
  '{count} dấu cách': '{count} spaces',
  'Xem thử': 'Preview',
  'App gọi API chạy hoàn toàn trên máy của bạn. Không tài khoản, không gửi số liệu đi đâu.':
    'An API client that runs entirely on your machine. No account, and no data sent anywhere.',
  'Hệ điều hành': 'Operating system',
  'Giấy phép': 'License',
  'Báo lỗi': 'Report a problem',
  'Thông tin chẩn đoán': 'Diagnostics',
  'Phiên bản, hệ điều hành và nhật ký của app, để dán vào nơi báo lỗi. Không có request, địa chỉ hay thư mục nào.':
    'App version, operating system and app log, ready to paste into a bug report. Requests, addresses and folders are left out.',
  'Các trang cài đặt': 'Settings pages',
  'SOCKS5, proxy tìm địa chỉ': 'SOCKS5, the proxy looks up addresses',
  'SOCKS4a, proxy tìm địa chỉ': 'SOCKS4a, the proxy looks up addresses',
  'Xem các phím tắt': 'Keyboard shortcuts',
  'Nội dung': 'Content',
  'Nhận dạng response': 'Response format detection',
  'Đổi riêng cho từng request được, bằng nút cạnh tên loại nội dung.':
    'You can override it per request with the content type button above the body.',
  'Theo header': 'From the header',
  'Header thiếu hoặc rõ ràng là sai thì app nhìn vào nội dung.':
    'If the header is missing or clearly wrong, the app looks at the content.',
  'Thử JSON trước': 'Try JSON first',
  'Đọc được như JSON thì hiện là JSON, dù server khai loại khác.':
    'Anything that parses as JSON is shown as JSON, whatever the server says.',
  'Đường link': 'Links',
  'Giữ header khi mở link từ response': 'Keep headers when opening links from a response',
  'Chép header và cách xác thực của request sang request mới, chỉ khi link cùng máy chủ. Link sang máy chủ khác không bao giờ mang theo, vì trong đó có thể có bí mật.':
    'Copies the request headers and authorization to the new request, only when the link points to the same server. Links to other servers never carry them, because they may contain secrets.',
  'Hiện method hoặc biểu tượng cạnh tên tab': 'Show the method or an icon next to the tab name',
  'Hết chỗ thì xếp tab thành nhiều hàng': 'Wrap tabs onto more rows when they run out of room',
  'Tắt thì hàng tab cuộn ngang.': 'When off, the tab row scrolls sideways.',
  'Tắt thì thay đổi được giữ làm bản nháp, mở lại tab là thấy tiếp.':
    'When off, your changes are kept as a draft. Reopen the tab to continue.',
  'Tùy bề ngang': 'Automatic',
  'Các thanh, các khung và cỡ của chúng về như lúc mới cài. Không đóng tab nào.':
    'Bars, panels and their sizes go back to how they were at first. No tabs are closed.',
  'Đặt lại': 'Reset',
  'Tự đóng ngoặc': 'Close brackets automatically',
  'Tự đóng dấu nháy': 'Close quotes automatically',
  'Gợi ý biến khi gõ': 'Suggest variables while typing',
  'Loại proxy': 'Proxy type',
  'Máy chủ của proxy': 'Proxy host',
  'Cổng của proxy': 'Proxy port',
  'Tên đăng nhập proxy': 'Proxy username',
  'Bộ phím': 'Keyboard layout',
  'Dùng phím tắt': 'Use keyboard shortcuts',
  'Tắt thì mọi lệnh chỉ còn chạy từ nút, menu và bảng lệnh.':
    'When off, commands only run from buttons, menus and the command palette.',
  'Chọn bộ khác thì những phím bạn tự đổi được thay hết.':
    'Choosing another one replaces every shortcut you changed.',
  'Mặc định của {app}': '{app} default',
  'Giống Postman': 'Like Postman',
  'Giống VS Code': 'Like VS Code',
  'Bạn tự sắp': 'Your own',
  'Đã đổi sang bộ phím “{name}”': 'Switched to the “{name}” keyboard layout',
  'Đang tìm phím': 'Looking for',
  'Tìm bằng cách bấm phím': 'Find by pressing keys',
  'Bấm thử một tổ hợp phím để biết lệnh nào đang dùng nó.':
    'Press a key combination to see which command uses it.',
  'Chưa lệnh nào dùng phím này': 'No command uses this shortcut',
  'Trùng phím với “{name}”.': 'Same shortcut as “{name}”.',
  'Tìm cài đặt': 'Search settings',
  'Kết quả cho “{query}”': 'Results for “{query}”',
  'Không có cài đặt nào khớp': 'No matching settings',
  'Thôi tìm': 'Stop searching',
  'Thử một từ khác, ví dụ proxy, font chữ hay lịch sử.':
    'Try another word, such as proxy, font or history.',
  'Cài đặt của app': 'App settings',
  'Mang sang máy khác': 'Move to another machine',
  'File không có mật khẩu proxy và mật khẩu chứng chỉ, sang máy mới phải gõ lại.':
    'The file leaves out proxy and certificate passwords. Type them again on the new machine.',
  'Sao lưu cả workspace': 'Back up the whole workspace',
  'File ZIP của {app} gồm mọi collection, môi trường và biến toàn cục. Giá trị bí mật, lịch sử, cookie và két không nằm trong file.':
    'An {app} ZIP with every collection, environment and global variable. Secret values, history, cookies and the vault are not in it.',
  'Sao lưu…': 'Back up…',
  'Data dump cho Postman': 'Data dump for Postman',
  'File ZIP theo cách Postman xuất toàn bộ dữ liệu, để đưa sang Postman.':
    'A ZIP laid out the way Postman exports all data, to take into Postman.',
  'Xuất cài đặt…': 'Export settings…',
  'Nhập cài đặt…': 'Import settings…',
  'Xuất cài đặt': 'Export settings',
  'Nhập cài đặt': 'Import settings',
  'Chưa xuất được cài đặt': "Couldn't export the settings",
  'Đã xuất cài đặt': 'Settings exported',
  'Chưa đọc được file cài đặt': "Couldn't read the settings file",
  'File này giống hệt cài đặt đang dùng': 'This file matches your current settings',
  'Đã nhập cài đặt': 'Settings imported',
  'Đưa mọi cài đặt về mặc định': 'Reset every setting to its default',
  'Chưa đặt lại được cài đặt': "Couldn't reset the settings",
  'Mọi cài đặt đã về mặc định': 'Every setting is back to its default',
  '{count} mục sẽ đổi. Những mục khác giữ nguyên.':
    '{count} {count:setting|settings} will change. The rest stay as they are.',
  'Không có mục nào đổi.': 'Nothing will change.',
  Nhập: 'Import',
  'Bản app này không hiểu, nên bỏ qua: {names}':
    "This version of the app doesn't understand these, so they are skipped: {names}",
  thành: 'to',
  'Giữ thứ đã xóa trong thùng rác': 'Keep deleted items in the trash',
  'Quá hạn thì bị xóa hẳn khi bạn mở một workspace. 0 là giữ mãi.':
    'Older items are deleted for good when you open a workspace. 0 keeps them forever.',
  ngày: 'days',
  'Xem và lấy lại những thứ đã xóa': 'See and restore what you deleted',
  'Tự khóa két khi không dùng': 'Lock the vault when idle',
  'Khóa két khi máy ngủ': 'Lock the vault when the computer sleeps',
  'Khi script dùng két': 'When a script uses the vault',
  'Giữ giá trị lấy từ kho ngoài': 'Keep values from external stores',
  'Giá trị chỉ nằm trong bộ nhớ, tối đa 60 phút. Để 0 là mỗi request lấy lại từ kho.':
    'Values stay in memory only, for up to 60 minutes. 0 fetches them again for every request.',
  'Hỏi trước': 'Ask first',
  'Luôn từ chối': 'Always deny',
  'Khóa két': 'Locking the vault',
  'Chỉ có tác dụng khi két có mật khẩu. Để 0 là không tự khóa.':
    'Only applies when the vault has a password. 0 means never lock.',
  'Mở máy ra thì phải gõ mật khẩu của két lại.':
    "You'll need to type the vault password again after waking the computer.",
  'Hỏi trước thì bạn chọn cho phép một lần, luôn cho phép với một collection, hoặc từ chối.':
    'When asked, you can allow once, always allow a collection, or deny.',
  phút: 'min',
  Script: 'Scripts',
  'Kho bí mật ngoài': 'External secret stores',
};

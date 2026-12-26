// Các ô form-data và urlencoded để trống hoặc viết khác thường.
const files = { 'a.txt': 'nội dung', 'b.json': '{}' };
const text = { key: 'a', value: '1', type: 'text' };
const form = (formdata, ...header) => ({ files, collection: { item: [{ name: 'A', request: { method: 'POST', url: '__BASE__/a', header, body: { mode: 'formdata', formdata } } }] } });
const file = (more) => ({ key: 'f', type: 'file', ...more });
const notChosen = {
  ours: (expected) => { expected.console = []; },
  why: 's1post phát cảnh báo thay cho dòng console, vì cảnh báo có trong mọi loại báo cáo',
  warnings: ['ô "f" chưa chọn file nên gửi file trống'],
};

export default [
  { name: 'ô file có src là chuỗi trống thì gửi file trống', ...notChosen, ...form([text, file({ src: '' })]) },
  { name: 'ô file có src là biến rỗng thì gửi file trống', ...notChosen, environment: { path: '' }, ...form([text, file({ src: '{{path}}' })]) },
  { name: 'chưa chọn file thì có cảnh báo', ...notChosen, ...form([text, file({ src: [] })]) },
  { name: 'chưa chọn file nhưng đã đặt tên và kiểu', ...notChosen, ...form([file({ src: '', fileName: 'x/y.csv', contentType: 'text/plain' })]) },
  { name: 'contentType trống coi như không đặt', ...form([{ ...text, contentType: '' }, file({ src: 'a.txt', contentType: '' })]) },
  { name: 'ô file có nội dung base64 trong value', ...form([file({ value: 'eGlu', fileName: 'x.txt' }), file({ value: 'eGlu' }), file({ value: 'eGlu', src: null, fileName: 'q.json' })]) },
  { name: 'có cả file lẫn value thì lấy file', ...form([file({ value: 'eGlu', src: 'a.txt' })]) },
  { name: 'fileName có đường dẫn thì chỉ gửi phần tên', ...form(['x/y/z.pdf', 'x/y/', 'C:\\x\\y.pdf', ''].map((fileName) => file({ src: 'a.txt', fileName }))) },
  { name: 'nhiều file dùng chung một fileName', ...form([file({ src: ['a.txt', 'b.json'], fileName: 'n.txt' })]) },
  { name: 'ô chữ có fileName', ...form([{ ...text, fileName: 'x.txt' }]) },
  { name: 'urlencoded là chuỗi trống thì body trống', collection: { item: [{ name: 'A', request: { method: 'POST', url: '__BASE__/a', body: { mode: 'urlencoded', urlencoded: '' } } }] } },
  { name: 'Content-Type gõ tay có boundary trống', ...form([text], { key: 'Content-Type', value: 'multipart/form-data; boundary=' }) },
  {
    name: 'nội dung base64 của body file thiếu dấu = hoặc có xuống dòng',
    collection: { item: ['Q09OVEVOVA', 'Q09O\nVEVO\r\n VA==', '-_-_'].map((content) => ({ name: 'A', request: { method: 'POST', url: '__BASE__/a', body: { mode: 'file', file: { content } } } })) },
  },
];

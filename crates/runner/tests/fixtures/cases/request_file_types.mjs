// Content-Type đoán theo đuôi file. Các đuôi hay gặp nằm ở request_files.
const url = '__BASE__/a';
const each = (...extensions) => ({
  files: Object.fromEntries(extensions.map((extension) => [`f.${extension}`, 'x'])),
  collection: { item: extensions.map((extension) => ({ name: extension, request: { method: 'POST', url, body: { mode: 'formdata', formdata: [{ key: 'f', type: 'file', src: `f.${extension}` }] } } })) },
});

export default [
  { name: 'Content-Type theo đuôi file: xml và họ hàng', ...each('xml', 'xsd', 'xsl', 'wsdl') },
  { name: 'Content-Type theo đuôi file: js, yaml, toml', ...each('js', 'yaml', 'yml', 'toml') },
  { name: 'Content-Type theo đuôi file: ảnh, âm thanh, phông chữ', ...each('ico', 'psd', 'wav', 'm4a', 'aac', 'flac', 'woff', 'otf') },
  { name: 'Content-Type theo đuôi file: file nén, chứng chỉ', ...each('rar', 'tgz', 'cer') },
  {
    name: 'Content-Type theo đuôi file: các đuôi ít gặp',
    ...each(...(
      'aif aifc aiff amr asc asm c cab cc cfg cjs class cpp cs cxx deb dmg dtd dwg dxf emf es exe h hpp ipa ' +
      'iso java jfif jsx jxl key m3u8 map mdx mid midi msi obj owl parquet pcx pfb py roff rpm rs s step stl ' +
      'stp ts usdz vb vcs wmf wrl xlam xlf xlsb xlsm xslt z'
    ).split(' ')),
  },
];

const fs = require('node:fs');
const path = require('node:path');
const sharp = require('C:/Users/QinGu/.cache/codex-runtimes/codex-primary-runtime/dependencies/node/node_modules/sharp');

// 原始 SVG 只缩放和统一显示颜色，候选预览不改生产图标。
const columns = [
  [
    ['F1', '紧凑叠页', 'Tabler · files', 'lucide-tabler/tabler-files.svg'],
    ['F2', '舒展叠页', 'Lucide · files', 'lucide-tabler/lucide-files.svg'],
    ['F3', '圆角叠页', 'Heroicons · document-duplicate', 'other-libraries/heroicons-document-duplicate.svg'],
    ['F4', '简洁文件夹', 'Phosphor · folder-simple', 'other-libraries/phosphor-folder-simple.svg'],
  ],
  [
    ['C1', '双向差异', 'Tabler · arrows-diff', 'lucide-tabler/tabler-arrows-diff.svg'],
    ['C2', '版本对比', 'Lucide · git-compare-arrows', 'lucide-tabler/lucide-git-compare-arrows.svg'],
    ['C3', '交错差异', 'Phosphor · git-diff', 'other-libraries/phosphor-git-diff.svg'],
    ['C4', '分支变更', 'Phosphor · git-branch', 'other-libraries/phosphor-git-branch.svg'],
  ],
];

function icon(file, x, y, size) {
  const source = fs.readFileSync(path.join(__dirname, file), 'utf8').replace(/<!--[\s\S]*?-->/g, '').trim();
  return source.replace(/<svg\b([^>]*)>/, (_, attrs) => {
    attrs = attrs.replace(/\s(?:width|height|x|y)="[^"]*"/g, '');
    return `<svg${attrs} x="${x}" y="${y}" width="${size}" height="${size}" color="#667085">`;
  });
}

let content = `<rect width="736" height="724" fill="#ffffff"/>
<g font-family="Microsoft YaHei, sans-serif" fill="#101828">
<text x="24" y="35" font-size="21" font-weight="600">文件</text>
<text x="380" y="35" font-size="21" font-weight="600">变更</text>
<text x="24" y="61" font-size="12" fill="#667085">上方放大看造型 · 下方 13px 原版缩放预览</text>`;
for (let column = 0; column < columns.length; column++) {
  for (let row = 0; row < columns[column].length; row++) {
    const [id, label, family, file] = columns[column][row];
    const x = 24 + column * 356;
    const y = 84 + row * 156;
    const shortcut = column === 0 ? 'Ctrl+P' : 'Ctrl+Shift+G';
    const pillW = column === 0 ? 44 : 75;
    content += `<rect x="${x}" y="${y}" width="332" height="136" rx="10" fill="#fafafa"/>
      ${icon(file, x + 16, y + 15, 32)}
      <text x="${x + 64}" y="${y + 29}" font-size="15" font-weight="600">${id} · ${label}</text>
      <text x="${x + 64}" y="${y + 49}" font-size="11" fill="#667085">${family}</text>
      <rect x="${x + 10}" y="${y + 77}" width="312" height="39" rx="8" fill="#ffffff"/>
      ${icon(file, x + 22, y + 90, 13)}
      <text x="${x + 43}" y="${y + 101}" font-size="12">${column === 0 ? '文件' : '变更'}</text>
      <rect x="${x + 310 - pillW}" y="${y + 89}" width="${pillW}" height="17" rx="8.5" fill="#ffffff" stroke="#d0d5dd"/>
      <text x="${x + 310 - pillW / 2}" y="${y + 101}" font-size="10" text-anchor="middle" fill="#667085">${shortcut}</text>`;
  }
}
content += '</g>';
const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="736" height="724" viewBox="0 0 736 724">${content}</svg>`;
fs.writeFileSync(path.join(__dirname, 'icon-candidates.svg'), svg, 'utf8');
sharp(Buffer.from(svg)).png().toFile(path.join(__dirname, 'icon-candidates.png')).then(info => console.log(info));

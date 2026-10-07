const fs = require('node:fs');
const path = require('node:path');
const sharp = require('C:/Users/QinGu/.cache/codex-runtimes/codex-primary-runtime/dependencies/node/node_modules/sharp');
const source = 'C:/Users/QinGu/AppData/Local/Temp/codex-clipboard-5e82958e-2dec-4f7c-ab97-cd3f4c391195.png';
const variant = process.env.ICON_VARIANT || 'trace';

async function raster(file) {
  const svg = fs.readFileSync(path.join(__dirname, file), 'utf8')
    .replace('stroke-width="2"', 'stroke-width="1.5"')
    .replace(/currentColor/g, '#667085')
    .replace('width="24" height="24"', 'width="32" height="32"');
  const raw = await sharp(Buffer.from(svg)).ensureAlpha().raw().toBuffer();
  const down = Buffer.alloc(16 * 16 * 4, 255);
  for (let y = 0; y < 16; y++) for (let x = 0; x < 16; x++) {
    let alpha = 0;
    for (let dy = 0; dy < 2; dy++) for (let dx = 0; dx < 2; dx++) alpha += raw[((y*2+dy)*32+x*2+dx)*4+3];
    alpha /= 4 * 255;
    for (let c = 0; c < 3; c++) down[(y*16+x)*4+c] = Math.round(255 - (255-[102,112,133][c])*alpha);
  }
  return sharp(down,{raw:{width:16,height:16,channels:4}}).png().toBuffer();
}

(async()=>{
  const parts=[];
  for (const [row,name,top] of [[0,'changes',17],[1,'files',105]]) {
    const ref=await sharp(source).extract({left:20,top,width:16,height:16}).png().toBuffer();
    const drawn=await raster(`${name}-${variant}.svg`);
    fs.writeFileSync(path.join(__dirname,`${name}-${variant}-drawn.png`),drawn);
    for (const [col,img] of [[0,ref],[1,drawn]]) {
      parts.push({input:await sharp(img).resize(192,192,{kernel:'nearest'}).png().toBuffer(),left:30+col*242,top:60+row*244});
    }
  }
  const labels=Buffer.from('<svg width="520" height="560"><g font-family="Microsoft YaHei" fill="#475467" font-size="16"><text x="70" y="30">截图原图</text><text x="318" y="30">重绘预览</text><text x="20" y="280">变更</text><text x="20" y="524">文件</text></g></svg>');
  parts.push({input:labels,left:0,top:0});
  await sharp({create:{width:520,height:560,channels:4,background:'#ffffff'}}).composite(parts).png().toFile(path.join(__dirname,`${variant}-comparison.png`));
})();

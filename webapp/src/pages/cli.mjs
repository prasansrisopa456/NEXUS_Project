import { table, block, note } from '../ui.mjs';

// `check.mjs` fails when the compiler has a command that is not here.
export const COMMANDS = [
  ['build', 'nexus build [file.nx] [-o out] [--quick]', 'Compile to a native executable.', 'compile เป็นไฟล์โปรแกรม native'],
  ['run', 'nexus run [file.nx] [--quick]', 'Compile and run.', 'compile แล้วรัน'],
  ['test', 'nexus test [file.nx] [--timeout s] [--quick]', 'Run every function named <code>test_...</code>.', 'รันทุกฟังก์ชันที่ชื่อขึ้นต้นด้วย <code>test_</code>'],
  ['check', 'nexus check [file.nx]', 'Type-check only.', 'ตรวจความถูกต้องอย่างเดียว'],
  ['new', 'nexus new <name>', 'Make a directory with a new package.', 'สร้างโฟลเดอร์แพ็กเกจใหม่'],
  ['get', 'nexus get [path[@v1.2.0]]', 'Fetch a package, or all that <code>nexus.mod</code> requires.', 'ดาวน์โหลดแพ็กเกจ หรือทุกตัวที่ <code>nexus.mod</code> ต้องใช้'],
  ['list', 'nexus list', 'The packages of the program and their <code>unsafe</code> code.', 'แสดงแพ็กเกจของโปรแกรมและโค้ด <code>unsafe</code> ของแต่ละตัว'],
  ['doc', 'nexus doc [file.nx | path] [-o file]', 'What a package declares with <code>pub</code>, as Markdown.', 'สร้างเอกสารจากสิ่งที่ประกาศ <code>pub</code> เป็น Markdown'],
  ['serve', 'nexus serve [--addr host:port]', 'A site with package documentation, and a proxy.', 'เปิดเว็บเอกสารแพ็กเกจและ proxy'],
  ['emit-ir', 'nexus emit-ir [file.nx]', 'Print the NEXUS IR.', 'แสดง NEXUS IR'],
  ['emit-llvm', 'nexus emit-llvm [file.nx]', 'Print the generated LLVM IR.', 'แสดง LLVM IR ที่สร้าง'],
];

export default () => [{
  path: 'docs/cli/',
  section: 'docs/',
  toc: true,
  crumbs: [['docs/', 'Docs', 'เอกสาร']],
  title: { en: 'Command reference', th: 'คำสั่งของ nexus' },
  lead: { en: 'Without a file, a command works on the package of the current directory.', th: 'ถ้าไม่ระบุไฟล์ คำสั่งจะทำกับแพ็กเกจของโฟลเดอร์ปัจจุบัน' },
  body: (t) => `
<h2 id="commands">${t('Commands', 'คำสั่ง')}</h2>
${table([t('Command', 'คำสั่ง'), t('What it does', 'หน้าที่')], COMMANDS.map(([, usage, en, th]) => [`<code>${usage.replace(/</g, '&lt;').replace(/>/g, '&gt;')}</code>`, t(en, th)]))}
<p>${t('<code>--quick</code> leaves the optimization out. The build takes a fraction of the time and the program does the same, only slower. Use it while you write, not for what you measure or put into service.', '<code>--quick</code> ตัดการ optimize ออก build เสร็จเร็วขึ้นมาก โปรแกรมทำงานเหมือนเดิมแต่ช้ากว่า เหมาะกับตอนเขียนโค้ด ไม่เหมาะกับการวัดผลหรือใช้งานจริง')}</p>
<h2 id="c">${t('Programs that call C', 'โปรแกรมที่เรียกภาษา C')}</h2>
<p>${t('<code>-L dir</code> adds a directory to look for libraries in, and <code>-I dir</code> one for headers. Both come after the file.', '<code>-L dir</code> เพิ่มโฟลเดอร์สำหรับค้นหาไลบรารี และ <code>-I dir</code> สำหรับ header โดยเขียนต่อท้ายชื่อไฟล์')}</p>
<h2 id="env">${t('Environment variables', 'ตัวแปร environment')}</h2>
${table([t('Name', 'ชื่อ'), t('Meaning', 'ความหมาย')], [
  ['<code>NEXUS_STD</code>', t('The directory of the standard library, when it is not beside the compiler.', 'โฟลเดอร์ของไลบรารีมาตรฐาน เมื่อไม่ได้อยู่ข้าง compiler')],
  ['<code>NEXUS_HOME</code>', t('Where fetched packages are kept, in place of <code>~/.nexus</code>.', 'ที่เก็บแพ็กเกจที่ดาวน์โหลด แทน <code>~/.nexus</code>')],
  ['<code>NEXUS_PROXY</code>', t('A <code>nexus serve</code> to ask for packages. Add <code>,direct</code> to ask the repository after it.', 'เครื่อง <code>nexus serve</code> สำหรับดึงแพ็กเกจ ใส่ <code>,direct</code> ต่อท้ายเพื่อถาม repository ต่อ')],
  ['<code>NEXUS_NO_CACHE</code>', t('Build without keeping what <code>clang</code> made.', 'build โดยไม่เก็บ cache ของ <code>clang</code>')],
  ['<code>NEXUS_JOBS</code>', t('How many files are compiled at once; one for each processor without it.', 'จำนวนไฟล์ที่ compile พร้อมกัน ถ้าไม่ตั้งคือเท่าจำนวน processor')],
  ['<code>NEXUS_CLANG_FLAGS</code>', t('More options for every run of <code>clang</code>, such as a sanitizer.', 'ตัวเลือกเพิ่มเติมที่ส่งให้ <code>clang</code> ทุกครั้ง เช่น sanitizer')],
  ['<code>NEXUS_GIT_SECONDS</code>', t('How long one run of <code>git</code> may take; 120 seconds without it.', 'เวลาสูงสุดของการรัน <code>git</code> หนึ่งครั้ง ถ้าไม่ตั้งคือ 120 วินาที')],
])}
<h2 id="examples">${t('Examples', 'ตัวอย่าง')}</h2>
${block(`nexus new shop && cd shop && nexus run
nexus test --timeout 30
nexus build main.nx -o shop
nexus doc std/encoding/json.nx
nexus serve --addr 127.0.0.1:8080`, 'text')}
${note(t('A test that runs for more than 10 minutes, or than <code>--timeout</code> seconds, is ended and counts as failed.', 'ชุดทดสอบที่รันนานเกิน 10 นาที หรือเกินจำนวนวินาทีของ <code>--timeout</code> จะถูกหยุดและนับว่าไม่ผ่าน'))}
`,
}];

import { block, table, note, href, REPO } from '../ui.mjs';

const CLONE = `git clone ${REPO}.git
cd NEXUS_Project
cargo build --release
export PATH="$PWD/target/release:$PATH"`;

export default () => [{
  path: 'install/',
  section: 'install/',
  toc: true,
  title: { en: 'Install NEXUS', th: 'ติดตั้ง NEXUS' },
  lead: { en: 'There are no released binaries yet. You build the compiler from source, which takes a few commands.', th: 'ยังไม่มีไฟล์ติดตั้งสำเร็จรูป ต้อง build compiler จากซอร์สโค้ดด้วยคำสั่งไม่กี่บรรทัด' },
  body: (t, lang) => `
<h2 id="requirements">${t('1. What you need', '1. สิ่งที่ต้องมี')}</h2>
<p>${t('The compiler is written in Rust and hands its output to <code>clang</code>. It is built and tested on macOS Apple Silicon and on Linux x86-64. Windows is not supported.', 'compiler เขียนด้วย Rust และส่งผลลัพธ์ให้ <code>clang</code> ทดสอบแล้วบน macOS Apple Silicon และ Linux x86-64 ยังไม่รองรับ Windows')}</p>
<div class="tabs">
<div role="tablist" aria-label="${t('Operating system', 'ระบบปฏิบัติการ')}"><button role="tab" type="button" id="tab-mac" aria-controls="os-mac" aria-selected="true">macOS</button><button role="tab" type="button" id="tab-linux" aria-controls="os-linux" aria-selected="false">Debian / Ubuntu</button></div>
<div role="tabpanel" id="os-mac" aria-labelledby="tab-mac">
<p>${t('Xcode command line tools give you <code>git</code> and <code>clang</code>. <code>rustup</code> gives you <code>cargo</code>.', 'Xcode command line tools ให้ <code>git</code> และ <code>clang</code> ส่วน <code>rustup</code> ให้ <code>cargo</code>')}</p>
${block(`xcode-select --install
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
# ${t('for TLS, HTTPS, and MySQL, Redis, AWS', 'สำหรับ TLS, HTTPS, MySQL, Redis และ AWS')}
brew install openssl pkg-config`, 'text')}
</div>
<div role="tabpanel" id="os-linux" aria-labelledby="tab-linux" hidden>
${block(`sudo apt-get update
sudo apt-get install git clang curl pkg-config libssl-dev libsqlite3-dev
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`, 'text')}
</div>
</div>

<h2 id="build">${t('2. Get the source and build', '2. ดาวน์โหลดซอร์สและ build')}</h2>
${block(CLONE, 'text')}
<p>${t('Add the <code>export</code> line, with the full path, to <code>~/.zshrc</code> or <code>~/.bashrc</code> to keep <code>nexus</code> on your path. Keep the cloned directory: the compiler finds the standard library in <code>std/</code> above itself. If you move the binary elsewhere, set <code>NEXUS_STD</code> to that directory.', 'ถ้าต้องการให้เรียก <code>nexus</code> ได้ทุกครั้ง ให้ใส่บรรทัด <code>export</code> พร้อม path เต็มลงใน <code>~/.zshrc</code> หรือ <code>~/.bashrc</code> และเก็บโฟลเดอร์ที่ clone มาไว้ เพราะ compiler หาไลบรารีมาตรฐานจาก <code>std/</code> ที่อยู่เหนือตัวมัน ถ้าย้ายไฟล์ binary ไปที่อื่น ให้ตั้ง <code>NEXUS_STD</code> ชี้ไปที่โฟลเดอร์นั้น')}</p>

<h2 id="first">${t('3. Your first program', '3. โปรแกรมแรก')}</h2>
${block(`cd ..
nexus new hello
cd hello
nexus run`, 'text')}
<div class="output"><span>${t('Output', 'ผลลัพธ์')}</span><pre>Hello, NEXUS</pre></div>
<p>${t('<code>nexus new</code> makes a directory with two files: <code>nexus.mod</code>, which names the package, and <code>main.nx</code>.', '<code>nexus new</code> สร้างโฟลเดอร์ที่มีสองไฟล์ คือ <code>nexus.mod</code> สำหรับตั้งชื่อแพ็กเกจ และ <code>main.nx</code>')}</p>

<h2 id="libraries">${t('Libraries for parts of the library', 'ไลบรารีที่บางส่วนต้องใช้')}</h2>
<p>${t('A program that does not import these parts builds without them.', 'โปรแกรมที่ไม่ได้ import ส่วนเหล่านี้ build ได้โดยไม่ต้องติดตั้ง')}</p>
${table([t('To use', 'ถ้าจะใช้'), t('Install', 'ต้องติดตั้ง')], [
  [t('TLS, HTTPS, public-key signatures, <code>database/mysql</code>, <code>database/redis</code>, <code>aws</code>, <code>packages/postgres</code>', 'TLS, HTTPS, ลายเซ็นแบบ public key, <code>database/mysql</code>, <code>database/redis</code>, <code>aws</code>, <code>packages/postgres</code>'), 'OpenSSL 3.0+, <code>pkg-config</code>'],
  ['<code>packages/sqlite</code>', 'SQLite 3.37+ (<code>libsqlite3-dev</code>)'],
  [t('<code>nexus get</code>, <code>nexus serve</code>', '<code>nexus get</code>, <code>nexus serve</code>'), t('<code>git</code>, and <code>curl</code> for a proxy', '<code>git</code> และ <code>curl</code> ถ้าใช้ proxy')],
])}

<h2 id="verify">${t('Check the installation', 'ตรวจว่าติดตั้งถูกต้อง')}</h2>
<p>${t('From the cloned directory. The test suite also needs the address sanitizer of <code>clang</code> (<code>libclang-rt-dev</code>) and the zlib header (<code>zlib1g-dev</code>) on Linux.', 'รันในโฟลเดอร์ที่ clone มา ชุดทดสอบต้องใช้ address sanitizer ของ <code>clang</code> (<code>libclang-rt-dev</code>) และ header ของ zlib (<code>zlib1g-dev</code>) บน Linux')}</p>
${block(`cargo run -- run examples/fizzbuzz.nx
cargo test`, 'text')}

<h2 id="update">${t('Update and remove', 'อัปเดตและถอนการติดตั้ง')}</h2>
${block(`git pull && cargo build --release    # ${t('update', 'อัปเดต')}
rm -rf NEXUS_Project ~/.nexus        # ${t('remove, with fetched packages', 'ลบ พร้อมแพ็กเกจที่ดาวน์โหลดไว้')}`, 'text')}
${note(t(`Stuck? <a href="${REPO}/issues">Open an issue</a> with your operating system and the full message.`, `ติดปัญหา? <a href="${REPO}/issues">เปิด issue</a> พร้อมแจ้งระบบปฏิบัติการและข้อความ error ทั้งหมด`))}
<p><a class="button primary" href="${href(lang, 'learn/')}">${t('Next: tour of the language', 'ถัดไป: ทัวร์ภาษา')}</a></p>
`,
}];

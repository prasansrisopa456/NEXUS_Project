import { block, table, note, href, REPO } from '../ui.mjs';
import { RELEASE } from './download.mjs';

const BUILD = `git clone ${REPO}.git
cd NEXUS_Project
cargo build --release`;

const RUSTUP = `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
. "$HOME/.cargo/env"`;

const addToPath = (file) => `echo "export PATH=\\"$PWD/target/release:\\$PATH\\"" >> ${file}`;

/** The steps that are the same on every system, from the source to a check. */
const steps = (t, profile) => `
<li>${t('Get the source and build the compiler.', 'ดาวน์โหลดซอร์สโค้ดแล้ว build compiler')}
${block(BUILD, 'text')}</li>
<li>${t(`Add the compiler to your <code>PATH</code>. Run this in the <code>NEXUS_Project</code> directory; it writes one line to <code>${profile}</code>.`, `เพิ่ม compiler ลงใน <code>PATH</code> โดยรันคำสั่งนี้ในโฟลเดอร์ <code>NEXUS_Project</code> คำสั่งจะเขียนหนึ่งบรรทัดลงใน <code>${profile}</code>`)}
${block(addToPath(profile), 'text')}
${t('Keep the cloned directory: the compiler finds the standard library in <code>std/</code> above itself. If you move the binary elsewhere, set <code>NEXUS_STD</code> to that directory.', 'เก็บโฟลเดอร์ที่ clone มาไว้ เพราะ compiler หาไลบรารีมาตรฐานจาก <code>std/</code> ที่อยู่เหนือตัวมัน ถ้าย้ายไฟล์ binary ไปที่อื่น ให้ตั้ง <code>NEXUS_STD</code> ชี้ไปที่โฟลเดอร์นั้น')}</li>
<li>${t('Open a <strong>new</strong> terminal and run <code>nexus</code>. It prints its list of commands.', 'เปิด terminal <strong>ใหม่</strong> แล้วพิมพ์ <code>nexus</code> จะเห็นรายการคำสั่งทั้งหมด')}
${block('nexus', 'text')}</li>`;

const TABS = [['linux', 'Linux', 'Linux'], ['mac', 'macOS', 'Mac'], ['windows', 'Windows', 'Windows']];

export default () => [{
  path: 'install/',
  section: 'download/',
  toc: true,
  title: { en: 'Download and install', th: 'ดาวน์โหลดและติดตั้ง' },
  lead: { en: 'Install NEXUS with the steps below. There are no released files yet, so you build the compiler from its source.', th: 'ติดตั้ง NEXUS ตามขั้นตอนด้านล่าง ตอนนี้ยังไม่มีไฟล์สำเร็จรูป จึงต้อง build compiler จากซอร์สโค้ด' },
  body: (t, lang) => `
<p class="actions"><a class="button primary" href="${href(lang, 'download/')}">${RELEASE ? `${t('Download', 'ดาวน์โหลด')} (${RELEASE.version})` : t('Download (coming soon)', 'ดาวน์โหลด (เร็ว ๆ นี้)')}</a></p>

<h2 id="install">${t('NEXUS installation', 'การติดตั้ง NEXUS')}</h2>
<p>${t('Select the tab for your operating system, then follow its steps.', 'เลือกแท็บของระบบปฏิบัติการที่ใช้ แล้วทำตามขั้นตอน')}</p>
<div class="tabs boxed">
<div role="tablist" aria-label="${t('Operating system', 'ระบบปฏิบัติการ')}">${TABS.map(([id, name, os], i) => `<button role="tab" type="button" id="tab-${id}" data-os="${os}" aria-controls="os-${id}" aria-selected="${i === 0}">${name}</button>`).join('')}</div>
<div role="tabpanel" id="os-linux" aria-labelledby="tab-linux">
<p>${t('For Debian and Ubuntu. CI tests Linux on x86-64. On ARM64 the tests have been run by hand in Docker, and CI does not run them.', 'สำหรับ Debian และ Ubuntu CI ทดสอบ Linux บน x86-64 ส่วน ARM64 เคยรันชุดทดสอบด้วยมือใน Docker และ CI ไม่ได้รันให้')}</p>
<ol>
<li>${t('Install <code>git</code>, <code>clang</code>, and the libraries that some packages use.', 'ติดตั้ง <code>git</code>, <code>clang</code> และไลบรารีที่บางแพ็กเกจต้องใช้')}
${block(`sudo apt-get update
sudo apt-get install git clang curl pkg-config libssl-dev libsqlite3-dev zlib1g-dev libnghttp2-dev`, 'text')}</li>
<li>${t('Install Rust with <code>rustup</code>. The second line makes <code>cargo</code> available in this terminal.', 'ติดตั้ง Rust ด้วย <code>rustup</code> บรรทัดที่สองทำให้เรียก <code>cargo</code> ได้ใน terminal นี้')}
${block(RUSTUP, 'text')}</li>${steps(t, '~/.bashrc')}
</ol>
</div>
<div role="tabpanel" id="os-mac" aria-labelledby="tab-mac" hidden>
<p>${t('For a Mac with Apple Silicon.', 'สำหรับ Mac ที่ใช้ Apple Silicon')}</p>
<ol>
<li>${t('Install the Xcode command line tools. They give you <code>git</code> and <code>clang</code>.', 'ติดตั้ง Xcode command line tools จะได้ <code>git</code> และ <code>clang</code>')}
${block('xcode-select --install', 'text')}</li>
<li>${t('Install Rust with <code>rustup</code>. The second line makes <code>cargo</code> available in this terminal.', 'ติดตั้ง Rust ด้วย <code>rustup</code> บรรทัดที่สองทำให้เรียก <code>cargo</code> ได้ใน terminal นี้')}
${block(RUSTUP, 'text')}</li>
<li>${t('Only for TLS, HTTPS, public-key signatures, MySQL, Redis, AWS, and PostgreSQL: install OpenSSL with <a href="https://brew.sh">Homebrew</a>.', 'เฉพาะถ้าจะใช้ TLS, HTTPS, ลายเซ็นแบบ public key, MySQL, Redis, AWS และ PostgreSQL: ติดตั้ง OpenSSL ด้วย <a href="https://brew.sh">Homebrew</a>')}
${block('brew install openssl pkg-config', 'text')}</li>${steps(t, '~/.zshrc')}
</ol>
</div>
<div role="tabpanel" id="os-windows" aria-labelledby="tab-windows" hidden>
<p>${t(`NEXUS does not run on Windows yet. Windows x86-64 is one of the platforms in the <a href="${href(lang, 'docs/01-project-charter/')}">project charter</a>, and the work has not started.`, `NEXUS ยังรันบน Windows ไม่ได้ Windows x86-64 เป็นหนึ่งในแพลตฟอร์มตาม<a href="${href(lang, 'docs/01-project-charter/')}">เอกสารตั้งต้นของโครงการ</a> แต่ยังไม่ได้เริ่มทำ`)}</p>
<p>${t('The Linux steps inside WSL2 have not been tested.', 'ยังไม่ได้ทดสอบการทำตามขั้นตอนของ Linux ภายใน WSL2')}</p>
</div>
</div>

<h2 id="first">${t('Your first program', 'โปรแกรมแรก')}</h2>
${block(`cd ~
nexus new hello
cd hello
nexus run`, 'text')}
<div class="output"><span>${t('Output', 'ผลลัพธ์')}</span><pre>Hello, NEXUS</pre></div>
<p>${t('<code>nexus new</code> makes a directory with two files: <code>nexus.mod</code>, which names the package, and <code>main.nx</code>.', '<code>nexus new</code> สร้างโฟลเดอร์ที่มีสองไฟล์ คือ <code>nexus.mod</code> สำหรับตั้งชื่อแพ็กเกจ และ <code>main.nx</code>')}</p>

<h2 id="libraries">${t('Libraries for parts of the library', 'ไลบรารีที่บางส่วนต้องใช้')}</h2>
<p>${t('A program that does not import these parts builds without them.', 'โปรแกรมที่ไม่ได้ import ส่วนเหล่านี้ build ได้โดยไม่ต้องติดตั้ง')}</p>
${table([t('To use', 'ถ้าจะใช้'), t('Install', 'ต้องติดตั้ง')], [
  [t('TLS, HTTPS, public-key signatures, <code>database/mysql</code>, <code>database/redis</code>, <code>aws</code>, <code>packages/postgres</code>, the public keys of <code>packages/jwt</code>, <code>examples/service</code>', 'TLS, HTTPS, ลายเซ็นแบบ public key, <code>database/mysql</code>, <code>database/redis</code>, <code>aws</code>, <code>packages/postgres</code>, public key ของ <code>packages/jwt</code>, <code>examples/service</code>'), 'OpenSSL 3.0+, <code>pkg-config</code>'],
  ['<code>net/http2</code>, <code>net/https2</code>', t('nghttp2 (<code>libnghttp2-dev</code>, on macOS <code>brew install libnghttp2</code>), <code>pkg-config</code>', 'nghttp2 (<code>libnghttp2-dev</code> ส่วน macOS ใช้ <code>brew install libnghttp2</code>), <code>pkg-config</code>')],
  ['<code>packages/sqlite</code>', 'SQLite 3.37+ (<code>libsqlite3-dev</code>)'],
  ['<code>compress/gzip</code>, <code>net/http/compress</code>', t('zlib (<code>zlib1g-dev</code> on Linux; macOS has it with the command line tools)', 'zlib (บน Linux ติดตั้ง <code>zlib1g-dev</code> ส่วน macOS มีมากับ command line tools)')],
  [t('<code>nexus get</code>, <code>nexus serve</code>', '<code>nexus get</code>, <code>nexus serve</code>'), t('<code>git</code>, and <code>curl</code> for a proxy', '<code>git</code> และ <code>curl</code> ถ้าใช้ proxy')],
])}

<h2 id="verify">${t('Run the test suite', 'รันชุดทดสอบ')}</h2>
<p>${t('From the cloned directory. On Linux the test suite also needs the address sanitizer of <code>clang</code> (<code>libclang-rt-dev</code>) and the zlib header (<code>zlib1g-dev</code>).', 'รันในโฟลเดอร์ที่ clone มา บน Linux ชุดทดสอบต้องใช้ address sanitizer ของ <code>clang</code> (<code>libclang-rt-dev</code>) และ header ของ zlib (<code>zlib1g-dev</code>) ด้วย')}</p>
${block(`cargo run -- run examples/fizzbuzz.nx
cargo test`, 'text')}

<h2 id="update">${t('Update and remove', 'อัปเดตและถอนการติดตั้ง')}</h2>
${block(`git pull && cargo build --release    # ${t('update', 'อัปเดต')}
rm -rf NEXUS_Project ~/.nexus        # ${t('remove, with fetched packages', 'ลบ พร้อมแพ็กเกจที่ดาวน์โหลดไว้')}`, 'text')}
<p>${t('After removing, delete the <code>export PATH</code> line from <code>~/.zshrc</code> or <code>~/.bashrc</code>.', 'เมื่อลบแล้ว ให้ลบบรรทัด <code>export PATH</code> ออกจาก <code>~/.zshrc</code> หรือ <code>~/.bashrc</code> ด้วย')}</p>
${note(t(`Stuck? <a href="${REPO}/issues">Open an issue</a> with your operating system and the full message.`, `ติดปัญหา? <a href="${REPO}/issues">เปิด issue</a> พร้อมแจ้งระบบปฏิบัติการและข้อความ error ทั้งหมด`))}
<p><a class="button primary" href="${href(lang, 'learn/')}">${t('Next: tour of the language', 'ถัดไป: ทัวร์ภาษา')}</a></p>
`,
}];

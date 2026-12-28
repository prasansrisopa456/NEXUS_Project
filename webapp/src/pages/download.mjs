import { esc, table, note, href, REPO } from '../ui.mjs';

// Nothing is released yet. At the first release, set this to
//   { version: '…', files: { 'darwin-arm64.tar.gz': { url, size, sha256 }, … } }
// with the ids of FILES; the cards, the table, and the buttons follow from it.
export const RELEASE = null;

const FILES = [
  { id: 'src.tar.gz', kind: ['Source', 'ซอร์ส'], os: '', arch: '' },
  { id: 'darwin-arm64.tar.gz', kind: ['Archive', 'ไฟล์บีบอัด'], os: 'macOS', arch: 'ARM64' },
  { id: 'linux-amd64.tar.gz', kind: ['Archive', 'ไฟล์บีบอัด'], os: 'Linux', arch: 'x86-64' },
  { id: 'linux-arm64.tar.gz', kind: ['Archive', 'ไฟล์บีบอัด'], os: 'Linux', arch: 'ARM64' },
];

const SOURCE_NOW = `${REPO}/archive/refs/heads/master.tar.gz`;

const fileName = (id) => `nexus-${RELEASE?.version ?? '<version>'}.${id}`;

/** The button of a released file, or one that waits for the release. */
function fileButton(t, id) {
  const file = RELEASE?.files[id];
  return file
    ? `<a class="button primary" href="${esc(file.url)}">${esc(fileName(id))}</a>`
    : `<button class="button" type="button" disabled>${t('Coming soon', 'เร็ว ๆ นี้')}</button>`;
}

const card = (title, text, action) => `<div class="card"><h3>${title}</h3><p>${text}</p>${action}</div>`;

export default () => [{
  path: 'download/',
  section: 'download/',
  title: { en: 'Downloads', th: 'ดาวน์โหลด' },
  lead: RELEASE
    ? { en: 'Released files of the NEXUS compiler.', th: 'ไฟล์ของ NEXUS compiler รุ่นที่ออกแล้ว' }
    : { en: 'No version has been released yet. These buttons wait for the first release. Until then, build the compiler from its source.', th: 'ยังไม่ได้ออกรุ่นใดเลย ปุ่มในหน้านี้รอรุ่นแรก ระหว่างนี้ให้ build compiler จากซอร์สโค้ด' },
  body: (t, lang) => `
<p><a href="${href(lang, 'install/')}">${t('Installation instructions', 'วิธีติดตั้ง')}</a> ${t('for Linux, macOS, and Windows.', 'สำหรับ Linux, macOS และ Windows')}</p>

<h2 id="featured">${t('Featured downloads', 'ดาวน์โหลดหลัก')}</h2>
<div class="cards">
${card('Apple macOS', t('Apple Silicon (ARM64)', 'Apple Silicon (ARM64)'), fileButton(t, 'darwin-arm64.tar.gz'))}
${card('Linux', t('x86-64. The ARM64 file is in the table below.', 'x86-64 ส่วนไฟล์ ARM64 อยู่ในตารางด้านล่าง'), fileButton(t, 'linux-amd64.tar.gz'))}
${card('Microsoft Windows', t('NEXUS does not run on Windows yet.', 'NEXUS ยังรันบน Windows ไม่ได้'), `<button class="button" type="button" disabled>${t('Not supported yet', 'ยังไม่รองรับ')}</button>`)}
${card(t('Source', 'ซอร์สโค้ด'), RELEASE
    ? t('The source of this release.', 'ซอร์สโค้ดของรุ่นนี้')
    : t('The development code as it is now, not a release.', 'โค้ดที่กำลังพัฒนาอยู่ตอนนี้ ไม่ใช่รุ่นที่ออกอย่างเป็นทางการ'),
  RELEASE ? fileButton(t, 'src.tar.gz') : `<a class="button primary" href="${SOURCE_NOW}">master.tar.gz</a>`)}
</div>

<h2 id="versions">${t('Stable versions', 'รุ่นเสถียร')}</h2>
<p class="version-bar">${RELEASE ? `nexus ${esc(RELEASE.version)}` : t('No release yet', 'ยังไม่มีรุ่นที่ออก')}</p>
<div class="files">
${table(
  [t('File name', 'ชื่อไฟล์'), t('Kind', 'ชนิด'), t('OS', 'ระบบปฏิบัติการ'), t('Arch', 'สถาปัตยกรรม'), t('Size', 'ขนาด'), 'SHA256 Checksum'],
  FILES.map(({ id, kind, os, arch }) => {
    const file = RELEASE?.files[id];
    const name = esc(fileName(id));
    return [
      file ? `<a href="${esc(file.url)}">${name}</a>` : `<span class="waiting">${name}</span>`,
      t(...kind), os, arch,
      file ? esc(file.size) : '—',
      file ? `<code>${esc(file.sha256)}</code>` : '—',
    ];
  }),
)}
</div>
${RELEASE ? '' : note(t('File names, sizes, and checksums are filled in when a version is released. A file that is not listed here was not published by this project.', 'ชื่อไฟล์ ขนาด และ checksum จะใส่เมื่อออกรุ่น ไฟล์ที่ไม่อยู่ในรายการนี้ ไม่ใช่ไฟล์ที่โครงการเผยแพร่'))}
`,
}];

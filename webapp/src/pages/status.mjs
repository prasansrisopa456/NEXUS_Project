import { table, href, REPO } from '../ui.mjs';

export default () => [{
  path: 'status/',
  section: 'status/',
  toc: true,
  title: { en: 'Status and roadmap', th: 'สถานะและแผนงาน' },
  lead: { en: 'NEXUS is experimental. The architecture documents are a proposal, and the compiler implements part of it.', th: 'NEXUS เป็นงานทดลอง เอกสารสถาปัตยกรรมคือข้อเสนอ และ compiler สร้างได้บางส่วนแล้ว' },
  body: (t, lang) => {
    const done = `<span class="state done">${t('Built', 'สร้างแล้ว')}</span>`;
    const partly = `<span class="state partly">${t('Built in part', 'สร้างบางส่วน')}</span>`;
    const no = `<span class="state">${t('Not built', 'ยังไม่สร้าง')}</span>`;
    return `
<h2 id="now">${t('What works today', 'สิ่งที่ใช้ได้แล้ว')}</h2>
<ul>
<li>${t('Ownership, borrows, arenas and handles, <code>Shared</code>, generics, traits with static dispatch, <code>Option</code> and <code>Result</code>, C FFI, <code>Drop</code>.', 'ความเป็นเจ้าของ การยืม arena และ handle, <code>Shared</code>, generic, trait แบบ static dispatch, <code>Option</code> และ <code>Result</code>, เรียก C และ <code>Drop</code>')}</li>
<li>${t('Packages with <code>nexus get</code>, <code>nexus.sum</code>, <code>nexus doc</code>, and <code>nexus serve</code>.', 'ระบบแพ็กเกจ: <code>nexus get</code>, <code>nexus.sum</code>, <code>nexus doc</code> และ <code>nexus serve</code>')}</li>
<li>${t('A standard library with HTTP/1.1, TLS, JSON, cryptography, SQL, MySQL, Redis, and AWS.', 'ไลบรารีมาตรฐานที่มี HTTP/1.1, TLS, JSON, การเข้ารหัส, SQL, MySQL, Redis และ AWS')}</li>
<li>${t('Threads owned by groups, a mutex, atomics, channels, and cancellation.', 'thread ที่มี group เป็นเจ้าของ mutex, atomic, channel และการสั่งหยุด')}</li>
<li>${t('<code>task.attempt</code>, which returns from a failed call instead of ending the program.', '<code>task.attempt</code> ที่กลับออกมาจากการเรียกที่ผิดพลาด โดยโปรแกรมไม่หยุด')}</li>
</ul>
<h2 id="plan">${t('Production plan', 'แผนสู่การใช้งานจริง')}</h2>
<p>${t('The target of the plan: a REST service with JSON, signed tokens, and a SQL database, behind a proxy that speaks TLS.', 'เป้าหมายของแผน คือ REST service ที่มี JSON, token ที่ลงลายเซ็น และฐานข้อมูล SQL อยู่หลัง proxy ที่ทำ TLS')}</p>
${table([t('Step', 'ขั้น'), t('Contents', 'เนื้อหา'), t('State', 'สถานะ')], [
  ['M0', t('What the language needs for the rest', 'สิ่งที่ภาษาต้องมีก่อน'), done],
  ['M1', t('Encodings, hashes, JWT', 'การเข้ารหัสข้อมูล hash และ JWT'), done],
  ['M2', t('Time, files, network, HTTP/1.1', 'เวลา ไฟล์ เครือข่าย HTTP/1.1'), partly],
  ['M3', t('SQL interface and SQLite', 'ส่วนต่อประสาน SQL และ SQLite'), done],
  ['M4', t('Concurrency', 'การทำงานพร้อมกัน'), done],
  ['M5', t('TLS, PostgreSQL, MySQL', 'TLS, PostgreSQL, MySQL'), done],
  ['M6', 'HTTP/2', no],
  ['M7', 'HTTP/3', no],
  ['M8', t('A failure that does not end the program', 'ความผิดพลาดที่ไม่ทำให้โปรแกรมหยุดทั้งตัว'), partly],
  ['M9', t('A connection another task can write to', 'การเชื่อมต่อที่ task อื่นเขียนได้'), no],
  ['M10', t('WebSocket, publish and subscribe', 'WebSocket และ publish/subscribe'), no],
  ['M11', t('Tasks that cost little', 'task ต้นทุนต่ำ'), partly],
  ['M12', t('Operating it, several machines', 'การดูแลระบบและหลายเครื่อง'), no],
])}
<p>${t('M1 is built, but no package has been fetched from a real host yet. M2 is without four of the things listed for it.', 'M1 สร้างแล้ว แต่ยังไม่เคยดึงแพ็กเกจจาก host จริง ส่วน M2 ยังขาดสี่รายการจากที่ระบุไว้')} ${t('In M8, tasks and the server do not catch a failure on their own yet.', 'ส่วน M8 task และ server ยังไม่จับความผิดพลาดให้เอง')} <a href="${href(lang, 'docs/24-production-plan/')}">${t('The full plan', 'อ่านแผนฉบับเต็ม')}</a></p>
<h2 id="open">${t('Open questions', 'คำถามที่ยังเปิดอยู่')}</h2>
<ul>
<li>${t('Go developers have not tried the tutorial. If the borrow rules cannot be taught, the design has to change.', 'ยังไม่มีนักพัฒนา Go ลองบทเรียน ถ้าสอนกฎการยืมไม่ได้ การออกแบบต้องเปลี่ยน')}</li>
<li>${t('The name NEXUS has not been checked for availability or trademarks.', 'ยังไม่ได้ตรวจว่าชื่อ NEXUS ใช้ได้หรือชนเครื่องหมายการค้า')}</li>
<li>${t('The repository has no license file, so reuse of the code is not granted yet.', 'repository ยังไม่มีไฟล์ license จึงยังไม่ได้ให้สิทธิ์นำโค้ดไปใช้ต่อ')}</li>
</ul>
<h2 id="help">${t('Take part', 'ร่วมโครงการ')}</h2>
<p><a href="${REPO}">${t('Source on GitHub', 'ซอร์สบน GitHub')}</a> · <a href="${REPO}/issues">${t('Report a problem', 'แจ้งปัญหา')}</a> · <a href="${href(lang, 'learn/')}#next">${t('Try the exercise', 'ลองแบบฝึกหัด')}</a></p>
`;
  },
}];

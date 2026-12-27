import { example, block, table, note, href, REPO } from '../ui.mjs';

export default (ctx) => [{
  path: 'learn/',
  section: 'learn/',
  toc: true,
  title: { en: 'Tour of the language', th: 'ทัวร์ภาษา NEXUS' },
  lead: { en: 'About twenty minutes. If you know Go or Rust, most of this reads like home; the rules about borrowing are what is new.', th: 'ใช้เวลาประมาณ 20 นาที ถ้าเคยเขียน Go หรือ Rust จะคุ้นตาเป็นส่วนใหญ่ สิ่งใหม่คือกฎเรื่องการยืม' },
  body: (t, lang) => {
    const ex = (name) => example(ctx.web, t, name);
    return `
<h2 id="hello">${t('Hello', 'สวัสดี')}</h2>
<p>${t('A program starts at <code>main</code>. Save this as <code>hello.nx</code> and run <code>nexus run hello.nx</code>.', 'โปรแกรมเริ่มที่ <code>main</code> บันทึกเป็น <code>hello.nx</code> แล้วรัน <code>nexus run hello.nx</code>')}</p>
${ex('hello')}

<h2 id="basics">${t('Values, structs, and match', 'ค่า struct และ match')}</h2>
<p>${t('<code>let</code> names a value that does not change; <code>let mut</code> one that does. <code>enum</code> cases can carry data, and <code>match</code> has to cover every case. The last expression of a function is its value. There is no <code>nil</code>.', '<code>let</code> คือค่าที่เปลี่ยนไม่ได้ ส่วน <code>let mut</code> เปลี่ยนได้ <code>enum</code> แต่ละแบบเก็บข้อมูลได้ และ <code>match</code> ต้องครบทุกกรณี นิพจน์สุดท้ายของฟังก์ชันคือค่าที่คืนกลับ ภาษานี้ไม่มี <code>nil</code>')}</p>
${ex('basics')}

<h2 id="owner">${t('One owner', 'เจ้าของคนเดียว')}</h2>
<p>${t('A value that owns memory, such as a <code>String</code>, a <code>List</code>, or a struct that holds one, has one owner. Assigning it, passing it to a function, and returning it <b>move</b> it. The old name cannot be used any more.', 'ค่าที่ถือหน่วยความจำ เช่น <code>String</code>, <code>List</code> หรือ struct ที่มีสิ่งเหล่านี้ มีเจ้าของคนเดียว การกำหนดค่า ส่งเข้าฟังก์ชัน หรือ return คือการ <b>ย้าย</b> และชื่อเดิมจะใช้ต่อไม่ได้')}</p>
${ex('moved')}
<p>${t('Ask which you meant: the function only needs to look (lend it), you need two values (<code>string_clone</code>), or the function should give it back (return it).', 'ให้ถามตัวเองว่าต้องการแบบไหน ฟังก์ชันแค่ต้องการดู (ให้ยืม) ต้องการสองชุด (<code>string_clone</code>) หรือให้ฟังก์ชันคืนกลับมา (return)')}</p>

<h2 id="lending">${t('Lending', 'การให้ยืม')}</h2>
<p>${t('<code>&amp;x</code> lends for reading, <code>&amp;mut x</code> for writing. The function states which one it takes, and the caller writes the same mark, so you can see at the call what may change.', '<code>&amp;x</code> ให้ยืมเพื่ออ่าน <code>&amp;mut x</code> ให้ยืมเพื่อแก้ ฟังก์ชันระบุว่าต้องการแบบไหน และผู้เรียกต้องเขียนเครื่องหมายเดียวกัน จึงเห็นได้จากจุดเรียกว่าอะไรอาจถูกแก้')}</p>
${ex('ownership')}

<h2 id="borrow-rule">${t('Where a borrow can be', 'การยืมอยู่ที่ไหนได้บ้าง')}</h2>
<p>${t('<b>A borrow can be an argument, the value of a <code>let</code>, or the result of a function. It cannot be stored</b> in a struct field or a list. This is why there are no lifetimes.', '<b>การยืมเป็น argument ค่าของ <code>let</code> หรือผลลัพธ์ของฟังก์ชันได้ แต่เก็บไว้ไม่ได้</b> ทั้งใน field ของ struct และใน list นี่คือเหตุผลที่ไม่ต้องมี lifetime')}</p>
${block('struct Cursor { words: &List<String>, at: i32 }   // error: expected a type, found `&`', 'nexus')}
${table([t('Instead of storing a reference', 'แทนการเก็บ reference'), t('Do this', 'ให้ทำแบบนี้')], [
  [t('A cursor into a list', 'ตัวชี้ตำแหน่งใน list'), t('Store the position, pass the list each time', 'เก็บตำแหน่ง แล้วส่ง list เข้าไปทุกครั้ง')],
  [t('A struct that is the natural owner', 'struct ที่ควรเป็นเจ้าของ'), t('Own it: <code>words: List&lt;String&gt;</code>', 'ให้เป็นเจ้าของ: <code>words: List&lt;String&gt;</code>')],
  [t('Values that refer to each other', 'ค่าที่อ้างถึงกัน'), t('An arena and handles', 'ใช้ arena และ handle')],
  [t('Several owners of one value', 'หลายเจ้าของของค่าเดียว'), '<code>Shared&lt;T&gt;</code>'],
])}

<h2 id="errors">${t('Errors are values', 'ข้อผิดพลาดคือค่า')}</h2>
<p>${t('What can fail returns <code>Result&lt;T, E&gt;</code>; what may be absent is <code>Option&lt;T&gt;</code>. <code>?</code> returns the error to the caller.', 'สิ่งที่ล้มเหลวได้จะคืน <code>Result&lt;T, E&gt;</code> สิ่งที่อาจไม่มีค่าคือ <code>Option&lt;T&gt;</code> เครื่องหมาย <code>?</code> ส่ง error กลับไปให้ผู้เรียก')}</p>
${ex('errors')}

<h2 id="arenas">${t('Arenas and handles', 'Arena และ handle')}</h2>
<p>${t('An <code>Arena&lt;T&gt;</code> owns all the values; a <code>Handle&lt;T&gt;</code> names one. A handle is copied like a number and can be stored anywhere. Using the handle of a removed value stops the program.', '<code>Arena&lt;T&gt;</code> เป็นเจ้าของค่าทั้งหมด ส่วน <code>Handle&lt;T&gt;</code> ใช้อ้างถึงหนึ่งค่า handle คัดลอกได้เหมือนตัวเลขและเก็บที่ไหนก็ได้ ถ้าใช้ handle ของค่าที่ถูกลบแล้ว โปรแกรมจะหยุด')}</p>
${ex('arena')}

<h2 id="shared">Shared&lt;T&gt;</h2>
<p>${t('A counted value with several owners, freed with the last one. A write through one owner does not show through the others: the writer gets its own copy first.', 'ค่าที่มีหลายเจ้าของโดยนับจำนวนไว้ และถูกคืนเมื่อเจ้าของคนสุดท้ายจบ การแก้ผ่านเจ้าของคนหนึ่งจะไม่กระทบคนอื่น เพราะผู้แก้ได้สำเนาของตัวเองก่อน')}</p>
${ex('shared')}

<h2 id="traits">${t('Traits and generics', 'Trait และ generic')}</h2>
<p>${t('A <code>trait</code> names the methods a type must have. Generic functions ask for it with a bound. Dispatch is static.', '<code>trait</code> กำหนดว่าชนิดข้อมูลต้องมี method อะไร ฟังก์ชัน generic ระบุเงื่อนไขด้วย bound การเรียกเป็นแบบ static')}</p>
${ex('traits')}

<h2 id="tasks">${t('Tasks', 'การทำงานพร้อมกัน')}</h2>
<p>${t('There is no <code>go</code> statement. A task is a thread owned by a group, and the group waits for its tasks when its block ends. What tasks change together sits in a mutex, an atomic number, or a channel.', 'ไม่มีคำสั่งแบบ <code>go</code> task คือ thread ที่มี group เป็นเจ้าของ และ group จะรอทุก task เมื่อจบบล็อก ข้อมูลที่หลาย task แก้ร่วมกันต้องอยู่ใน mutex, atomic หรือ channel')}</p>
${ex('tasks')}

<h2 id="tests">${t('Tests', 'การทดสอบ')}</h2>
<p>${t('Every function whose name starts with <code>test_</code> is a test. <code>nexus test</code> runs them.', 'ฟังก์ชันที่ชื่อขึ้นต้นด้วย <code>test_</code> คือชุดทดสอบ รันด้วย <code>nexus test</code>')}</p>
${ex('testing')}
${block('nexus test testing.nx', 'text')}

<h2 id="modules">${t('Modules and packages', 'โมดูลและแพ็กเกจ')}</h2>
<p>${t('<code>import shapes</code> loads <code>shapes.nx</code> and makes its <code>pub</code> declarations usable. <code>import "std/..."</code> reaches the standard library. A package is a directory with a <code>nexus.mod</code>.', '<code>import shapes</code> โหลดไฟล์ <code>shapes.nx</code> และใช้สิ่งที่ประกาศ <code>pub</code> ได้ <code>import "std/..."</code> ใช้ไลบรารีมาตรฐาน ส่วนแพ็กเกจคือโฟลเดอร์ที่มี <code>nexus.mod</code>')}</p>
${block(`module github.com/someone/shop
require github.com/someone/textkit v1.2.0`, 'text', 'nexus.mod')}

<h2 id="next">${t('Try it yourself', 'ลองทำเอง')}</h2>
<p>${t(`The repository has a one-hour exercise in <a href="${REPO}/blob/master/tutorial/inventory.nx"><code>tutorial/inventory.nx</code></a>: the stock of a small shop, six functions to write, and four tests. Note where you get stuck and tell the project.`, `ใน repository มีแบบฝึกหัดประมาณหนึ่งชั่วโมงที่ <a href="${REPO}/blob/master/tutorial/inventory.nx"><code>tutorial/inventory.nx</code></a> เป็นระบบสต็อกร้านเล็ก ๆ มี 6 ฟังก์ชันให้เขียนและ 4 ชุดทดสอบ ถ้าติดตรงไหนช่วยจดแล้วแจ้งโครงการด้วย`)}</p>
<p>${t('Longer versions:', 'อ่านฉบับละเอียด:')} <a href="${href(lang, 'docs/23-tutorial-for-go-developers/')}">${t('NEXUS for Go developers', 'NEXUS สำหรับนักพัฒนา Go')}</a> · <a href="${href(lang, 'how-it-works/memory/')}">${t('The memory model', 'โมเดลหน่วยความจำ')}</a></p>
`;
  },
}];

<!-- source: 1387099ec4c82058 -->
### ชนิดข้อมูล

#### Rules

@@code@@

จะบีบอัดอะไร และบีบแรงแค่ไหน

### ฟังก์ชัน

#### gzip

@@code@@

บีบอัดคำตอบด้วย gzip ถ้า `Accept-Encoding` ของ
request รับ (`gzip` หรือ `*` ที่มีน้ำหนักไม่ใช่ 0),
body มีอย่างน้อย `rules.least` byte และ `Content-Type` ของมันเป็น
ข้อความ, JSON, XML, JavaScript, YAML หรือ WebAssembly คำตอบจะคง
ตามเดิมถ้าส่งเป็นส่วน ๆ หรือเปลี่ยน protocol, มี status 204,
206 หรือ 304, มี `Content-Encoding`, `Content-Range` หรือ
checksum ของ byte ของมัน, บีบแล้วไม่สั้นลง หรือ handler ของมัน
เรียก `leave`

คำตอบที่ถูกบีบอัดให้ client บางรายจะมี `Vary:
Accept-Encoding` สำหรับทุกราย `ETag` แบบ strong จะเป็นแบบ weak เมื่อ
body ถูกบีบอัด: `"a"` ถูกส่งเป็น `W/"a"` ซึ่ง client ส่ง
กลับมาใน `If-None-Match` handler ที่เปรียบเทียบค่านี้จึงต้องข้าม
`W/` คำตอบของ `HEAD` มี header เหมือนคำตอบของ `GET`
พร้อมความยาวหลังบีบอัด ถ้า handler ของมันให้ body เดียวกับที่ `GET`
มี อย่างที่ router ยอมให้ทำ

อย่าครอบสิ่งนี้รอบคำตอบที่มีความลับและทวน
บางอย่างจาก request: ความยาวของคำตอบจะบอกความลับออกมา แม้ผ่าน
TLS (BREACH) ดู `leave` โปรแกรมหยุดถ้า level ไม่ได้อยู่
ระหว่าง 1 ถึง 9 หรือ `least` ต่ำกว่า 0

#### leave

@@code@@

ให้คำตอบของ request นี้ไม่ถูกบีบอัด สำหรับ handler ที่คำตอบ
มีความลับอยู่ข้างสิ่งที่ client ส่งมา

#### rules

@@code@@

level 6 และ body ตั้งแต่ 1024 byte ขึ้นไป

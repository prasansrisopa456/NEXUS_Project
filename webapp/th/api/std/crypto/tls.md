<!-- source: 0bfaed62ce629f45 -->
### ชนิดข้อมูล

#### Config

@@code@@

สิ่งที่ฝั่งหนึ่งของ TLS ยึดใช้ สำหรับ client คือ root ที่มันเชื่อถือ สำหรับ
server คือ certificate และ key ของมัน สร้างครั้งเดียวแล้วใช้กับ
connection ได้ไม่จำกัดจำนวน รวมถึงจากหลาย thread พร้อมกัน

### ฟังก์ชัน

#### accept

@@code@@

เริ่ม TLS บน connection ในฐานะ server ซึ่ง `server` เป็นผู้สร้าง
การตั้งค่าให้ handshake จะเกิดขึ้นในการอ่านและเขียนที่ตาม
มา ฟังก์ชันนี้จึงไม่มีการรอ

#### accept_any_certificate

@@code@@

หยุดตรวจ certificate ของ server โดย connection ยังเข้ารหัส
อยู่ และใครก็ตามที่ตอบมาจะถูกเชื่อว่าเป็น server ใช้กับ
โปรแกรมที่คุยกับตัวเองใน test เท่านั้น ห้ามใช้ที่อื่น

#### add_root

@@code@@

เชื่อถือ certificate ใน `pem` เป็น root เพิ่มด้วย สำหรับ server ที่ระบบ
ไม่รู้จัก certificate ของมัน คืนจำนวนที่อ่านได้ และถ้าอ่าน
ไม่ได้เลยจะเป็น error

#### client

@@code@@

การตั้งค่าของ client ที่เชื่อถือ root ของระบบ

#### connect

@@code@@

เริ่ม TLS บน connection ในฐานะ client และทำ handshake
certificate ของ server ต้องเป็นของ `name` ซึ่งเป็นชื่อหรือ
ที่อยู่ `wait` คือเวลาที่ให้ handshake ใช้ได้ เป็นหน่วย nanosecond
ถ้าต่ำกว่าศูนย์จะรอไม่มีกำหนด หลังเกิด error แล้ว connection ใช้
ต่อไม่ได้

#### dial

@@code@@

connection ไปยัง `port` ของ `host` ที่มี TLS อยู่บนนั้น `wait` คือเวลา
สำหรับการเชื่อมต่อ และให้อีกเท่ากันสำหรับ handshake

#### protocol

@@code@@

protocol ที่ ALPN ตกลงกันได้ หรือค่าว่าง

#### protocols

@@code@@

protocol ของ ALPN คั่นด้วยเครื่องหมายจุลภาค เช่น `h2,http/1.1`
client เป็นผู้เสนอรายการ ส่วน server เลือกตัวแรกในรายการของตัวเอง
ที่ client เสนอมา และปฏิเสธ client ที่เสนอแต่ตัวอื่น

#### server

@@code@@

การตั้งค่าของ server ที่มี certificate และ key ของมัน เหมือนที่ใช้กับ
`use_certificate`

#### use_certificate

@@code@@

แสดง certificate ให้อีกฝั่งดู เป็นสิ่งที่ server ทำเสมอ
และ client ทำเมื่อ server ขอ `chain` คือ
certificate ตามด้วยตัวที่อยู่ระหว่างมันกับ root ของมัน ส่วน `key` คือ
private key ของตัวแรก ทั้งสองเป็น PEM

#### version

@@code@@

เวอร์ชันของ TLS ที่ connection ใช้ เช่น `TLSv1.3`
จะว่างถ้าไม่มี TLS และก่อนที่ handshake จะเสร็จ

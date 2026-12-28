<!-- source: 3ab93795a1cbadd7 -->
### ค่าคงที่

#### DRIVER

@@code@@

code ของ error จาก driver นี้ที่ไม่ได้มาจาก server ได้แก่
connection ที่ fail, คำตอบที่ไม่ตรงตาม protocol หรือ
การใช้งานผิดวิธี

### ชนิดข้อมูล

#### Config

@@code@@

server อยู่ที่ไหน และใครเป็นผู้ขอใช้

#### Database

@@code@@

connection ไปยัง database เมื่อเจ้าของจบการทำงาน connection จะถูกปิด หรือ
ถ้ามาจาก `Pool` จะถูกคืนให้ pool

#### Pool

@@code@@

connection ไปยัง database เดียวกัน ที่เปิดค้างไว้ระหว่างผู้ใช้แต่ละราย server
มี pool หนึ่งเดียว และ request แต่ละรายการหยิบ connection จาก pool นั้น pool
มี connection ได้ไม่เกินจำนวนที่กำหนดตอนสร้าง request ที่
พบว่าทุก connection ถูกใช้อยู่จะรอจนมีตัวว่าง

connection ที่ server ปิดไปแล้ว เช่น ตอนที่ database ถูก
restart จะถูกตรวจพบตอนที่หยิบมาใช้ แล้วจะสร้างตัวใหม่แทน

### ฟังก์ชัน

#### config

@@code@@

การตั้งค่าสำหรับ port 3306 ที่ใช้ TLS ตรวจ certificate ของ server
และรอนาน 30 วินาที

#### connect

@@code@@

เชื่อมต่อแล้ว log in

#### drain_pool

@@code@@

ปิด connection ที่ไม่มีใครใช้อยู่ แล้วบอกว่ามีกี่
ตัว

#### from_env

@@code@@

การตั้งค่าจาก environment ซึ่ง `os.load_env` เติมให้ได้จาก
file `.env` ได้แก่ `DB_HOST` (`127.0.0.1` ถ้าไม่ได้ตั้ง), `DB_PORT` (3306),
`DB_USER`, `DB_PASSWORD`, `DB_NAME`, `DB_CA` (file PEM ของ root ที่จะ
เชื่อถือ) และ `DB_TLS` ซึ่งจะปิด TLS เมื่อมีค่าเป็น `off`

#### kept

@@code@@

จำนวน statement ที่ connection prepare เก็บไว้ ไม่เกิน 32

#### pool

@@code@@

pool ที่มี connection ไม่เกิน `most` ตัว ค่าที่ต่ำกว่า 1 ถือเป็น 1 จะยังไม่สร้าง
connection จนกว่าจะมีการหยิบใช้

#### same

@@code@@

pool เดียวกัน สำหรับเจ้าของอีกรายหนึ่ง

#### take

@@code@@

connection หนึ่งตัวจาก pool อาจเป็นตัวที่รออยู่ หรือตัวใหม่ มันจะกลับเข้า pool
เมื่อเจ้าของจบการทำงาน เว้นแต่มันเสียแล้วหรืออยู่ใน transaction ซึ่งกรณีนั้น
transaction จะถูกยกเลิกด้วยการปิด connection เมื่อ connection ทุกตัวถูกใช้อยู่ ฟังก์ชันนี้
จะรอตัวว่างไม่เกินเวลา `wait` ในการตั้งค่า แล้วจึงเป็น
error ชนิด `Busy` สิ่งอื่นที่ statement ตั้งไว้บน connection
เช่น ตัวแปรของ session หรือ temporary table จะยัง
อยู่ให้ผู้ที่หยิบไปใช้เป็นรายถัดไป

#### trust

@@code@@

เชื่อถือ certificate ของ `pem` เพิ่มด้วย สำหรับ server ที่
ระบบไม่รู้จัก certificate ของมัน certificate ที่ MySQL สร้าง
ให้ตัวเองไม่ได้ระบุชื่อ host ใด และจะไม่ถูกยอมรับ ให้ใส่ certificate
ที่มีชื่อของ server ให้ server

#### usable

@@code@@

บอกว่า connection ยังใช้ได้หรือไม่ หลัง network fail
แล้วจะใช้ไม่ได้ และ statement ทุกคำสั่งจะ fail

#### use_tls

@@code@@

ใช้การตั้งค่า TLS ชุดนี้ เช่น สำหรับ client certificate

#### without_tls

@@code@@

ไม่ใช้ TLS โดย statement และแถวข้อมูลจะวิ่งผ่าน network แบบไม่เข้ารหัส
ใช้สำหรับ server ที่อยู่บนเครื่องเดียวกัน server ที่ยังไม่เคยเห็น
รหัสผ่านของผู้ใช้รายนั้นมาก่อนต้องใช้ TLS จึงจะรับรหัสผ่านได้
(`caching_sha2_password`) และ connection จะ fail ในกรณีนั้น

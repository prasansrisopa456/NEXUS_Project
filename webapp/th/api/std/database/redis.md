<!-- source: 8a4a714d753ad1f0 -->
### ชนิดข้อมูล

#### Client

@@code@@

connection ไปยัง server เมื่อเจ้าของจบการทำงาน connection จะถูกปิด หรือถ้า
มาจาก `Pool` จะถูกคืนให้ pool

#### Config

@@code@@

server อยู่ที่ไหน และใครเป็นผู้ขอใช้

#### Error

@@code@@

#### Kind

@@code@@

ประเภทของความผิดพลาดที่โปรแกรมจัดการต่างกัน

#### Message

@@code@@

สิ่งที่เข้ามาบน channel ที่ subscribe ไว้

#### Pool

@@code@@

connection ไปยัง server เดียวกัน ที่เปิดค้างไว้ระหว่างผู้ใช้แต่ละราย server
มี pool หนึ่งเดียว และ request แต่ละรายการหยิบ connection จาก pool นั้น

#### Reply

@@code@@

สิ่งที่ server ตอบกลับมา

### ฟังก์ชัน

#### arg

@@code@@

#### arg_int

@@code@@

#### args

@@code@@

คำต่างๆ ของคำสั่ง โดยเริ่มด้วยชื่อคำสั่ง ให้เพิ่มคำที่เหลือด้วย
`arg` และ `arg_int` แล้วรันด้วย `command`

#### command

@@code@@

ส่งคำสั่งหนึ่งคำสั่งแล้วให้ reply ใช้กับสิ่งที่ไม่มีฟังก์ชัน
ในที่นี้ เช่น `args("ZADD")` แล้วตามด้วย `arg` ทีละคำ การปฏิเสธของ
server ถือเป็น error ส่วน `SUBSCRIBE`, `MULTI`, `SELECT` และคำสั่งอื่น
ที่เปลี่ยนสถานะของ connection จะทำให้ connection นั้นไม่ถูกคืนเข้า pool หลังจากนั้น

#### config

@@code@@

การตั้งค่าที่ใช้ TLS ตรวจ certificate ของ server ไม่มี
รหัสผ่าน ใช้ database 0 และรอนาน 30 วินาที server ที่อยู่บน
เครื่องเดียวกันมักไม่มี TLS ดู `without_tls`

#### connect

@@code@@

เชื่อมต่อ log in แล้วเลือก database

#### delete

@@code@@

ลบ key แล้วบอกว่า key นั้นเคยมีอยู่หรือไม่

#### drain_pool

@@code@@

ปิด connection ที่ไม่มีใครใช้อยู่ แล้วบอกว่ามีกี่
ตัว

#### exists

@@code@@

#### expire

@@code@@

ทำให้ key หายไปหลังครบ `seconds` วินาที ได้ false ถ้าไม่มี key นั้น

#### from_env

@@code@@

การตั้งค่าจาก environment ซึ่ง `os.load_env` เติมให้ได้จาก
file `.env` ได้แก่ `REDIS_HOST` (`127.0.0.1` ถ้าไม่ได้ตั้ง), `REDIS_PORT`
(6379), `REDIS_USERNAME`, `REDIS_PASSWORD`, `REDIS_DB` (0),
`REDIS_CA` (file PEM ของ root ที่จะเชื่อถือ) และ `REDIS_TLS` ซึ่ง
จะปิด TLS เมื่อมีค่าเป็น `off`

#### get

@@code@@

ค่าของ key หรือไม่มีค่าเลยถ้าไม่มี key นั้น

#### hash_all

@@code@@

field ทั้งหมดของ hash พร้อมค่าของแต่ละ field ได้ค่าว่างถ้าไม่มี hash นั้น

#### hash_delete

@@code@@

#### hash_get

@@code@@

#### hash_set

@@code@@

ตั้งค่า field หนึ่งของ hash แล้วบอกว่าเป็น field ใหม่หรือไม่

#### increment

@@code@@

บวก `by` เข้ากับตัวเลขของ key ซึ่งถือเป็น 0 ถ้ายังไม่มี key นั้น แล้ว
ให้ตัวเลขใหม่ client สองรายที่บวกพร้อมกันจะถูกนับทั้งคู่

#### ping

@@code@@

`PING` คือตรวจว่า server ตอบหรือไม่

#### pool

@@code@@

pool ที่มี connection ไม่เกิน `most` ตัว ค่าที่ต่ำกว่า 1 ถือเป็น 1 จะยังไม่สร้าง
connection จนกว่าจะมีการหยิบใช้

#### pop_back

@@code@@

#### pop_front

@@code@@

#### pop_front_wait

@@code@@

หยิบตัวแรกของ list โดยรอไม่เกิน `seconds` วินาทีให้มีข้อมูลเข้ามา
ซึ่งเป็นวิธีที่ worker หยิบงานถัดไป ค่า 0 หรือต่ำกว่าคือรอไปเรื่อยๆ

#### publish

@@code@@

ส่งข้อความให้ผู้ที่ subscribe channel อยู่ในขณะนั้น แล้วบอกว่า
มีกี่ราย ข้อความไม่ถูกเก็บไว้ให้ผู้ที่มาทีหลัง

#### push_back

@@code@@

เพิ่มที่ท้าย list แล้วให้ความยาวของ list

#### push_front

@@code@@

เพิ่มที่หัว list แล้วให้ความยาวของ list

#### range

@@code@@

element ตั้งแต่ `first` ถึง `last` รวมทั้งสองตัว นับจาก 0
จำนวนลบนับจากท้าย ดังนั้น 0 และ -1 คือทั้งหมด

#### receive

@@code@@

ข้อความถัดไปของ channel ที่ connection นี้ subscribe ไว้
โดยรอไม่เกิน `wait` นาโนวินาที (ต่ำกว่า 0 คือรอไปเรื่อยๆ) ได้ค่าว่างถ้า
ไม่มีข้อความเข้ามาทันเวลา

#### same

@@code@@

pool เดียวกัน สำหรับเจ้าของอีกรายหนึ่ง

#### set

@@code@@

#### set_add

@@code@@

เพิ่มเข้าไปใน set แล้วบอกว่าก่อนหน้านี้ยังไม่อยู่ใน set ใช่หรือไม่

#### set_for

@@code@@

ตั้ง key ที่จะหายไปหลังครบ `seconds` วินาที อย่างที่ cache ทำ

#### set_has

@@code@@

#### set_if_absent

@@code@@

ตั้ง key เฉพาะเมื่อยังไม่มี key นั้น ให้อยู่ได้ `seconds` วินาที แล้วบอกว่า
ได้ตั้งหรือไม่ นี่คือวิธียึด lock ระหว่างโปรแกรม โดยให้
ใส่ค่าที่มีเพียงผู้ถือ lock เท่านั้นที่รู้

#### set_members

@@code@@

สมาชิกของ set โดยไม่มีลำดับที่พึ่งพาได้

#### set_remove

@@code@@

#### subscribe

@@code@@

ให้ connection subscribe channel หลังจากนี้ connection จะใช้
สำหรับ `receive` และจะไม่ถูกคืนเข้า pool

#### take

@@code@@

connection หนึ่งตัวจาก pool อาจเป็นตัวที่รออยู่ หรือตัวใหม่ มันจะกลับเข้า pool
เมื่อเจ้าของจบการทำงาน เว้นแต่มันเสียแล้วหรือถูกเปลี่ยนสถานะไป (ดู
`command`) เมื่อ connection ทุกตัวถูกใช้อยู่ ฟังก์ชันนี้จะรอตัวว่างไม่เกิน
เวลา `wait` ในการตั้งค่า แล้วจึงเป็น error ชนิด
`Busy`

#### time_to_live

@@code@@

จำนวนวินาทีที่ key เหลืออยู่ โดย -1 คืออยู่ตลอดไป และ -2 คือ
ไม่มี key นั้น

#### trust

@@code@@

เชื่อถือ certificate ของ `pem` เพิ่มด้วย สำหรับ server ที่
ระบบไม่รู้จัก certificate ของมัน

#### usable

@@code@@

บอกว่า connection ยังใช้ได้หรือไม่ หลัง network fail
แล้วจะใช้ไม่ได้ และคำสั่งทุกคำสั่งจะ fail

#### use_tls

@@code@@

ใช้การตั้งค่า TLS ชุดนี้ เช่น สำหรับ client certificate

#### without_tls

@@code@@

ไม่ใช้ TLS โดยรหัสผ่าน key และค่าต่างๆ จะวิ่งผ่าน network แบบ
ไม่เข้ารหัส ใช้สำหรับ server ที่อยู่บนเครื่องเดียวกันหรือใน private network

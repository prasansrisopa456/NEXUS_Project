<!-- source: 3641c9298bab28d7 -->
# postgres

PostgreSQL ในฐานะ driver ของ `std/database/sql` เขียนด้วย NEXUS บน `std/net` และ `std/crypto` มี TLS มี pool และไม่มี `unsafe` ใน package

package นี้อยู่ใน repository นี้จนกว่าจะมี repository ของตัวเอง โปรแกรมดึงมันด้วย:

    nexus get github.com/prasansrisopa456/NEXUS_Project/packages/postgres

คำสั่งนี้ใช้ tag ล่าสุดของ repository และเขียนลงใน `nexus.mod` กับ `nexus.sum` โปรแกรมที่อยู่ข้างสำเนาของ repository ระบุไดเรกทอรีใน `nexus.mod` แทนได้:

    require github.com/prasansrisopa456/NEXUS_Project/packages/postgres ../../packages/postgres

TLS เป็นของ `std/crypto/tls` ซึ่งต้องมี OpenSSL 3.0 ขึ้นไปพร้อม header ของมันและ `pkg-config` โดยบน Debian หรือ Ubuntu คือ package `libssl-dev` และ `pkg-config` ส่วนบน macOS ใช้ `brew install openssl pkg-config`

## การเชื่อมต่อ

`postgres.config(host, user, password, database)` ใช้กับ port 5432 มี TLS ตรวจทั้ง certificate และชื่อของ server และรอ 30 วินาที field `port` และ `wait` ตั้งค่าได้ `postgres.trust(&mut config, &pem)` ให้ยอมรับ certificate ที่ระบบไม่รู้จักเพิ่มด้วย `postgres.use_tls(&mut config, settings)` รับการตั้งค่า `std/crypto/tls` ของคุณเอง สำหรับ client certificate ส่วน `postgres.without_tls(&mut config)` ส่งทุกอย่างแบบไม่เข้ารหัส สำหรับ server ที่อยู่บนเครื่องเดียวกัน

ตัวอย่างระบุ server ที่ไม่มีอยู่จริง จึงรันได้ทุกที่และแสดงให้เห็นว่าโปรแกรมจะเจออะไรในกรณีนั้น

@@code@@

@@code@@

## Pool

server สร้าง pool หนึ่งตัวและหยิบ connection จากมันสำหรับแต่ละ request connection จะกลับเข้า pool เมื่อเจ้าของของมันจบลง connection ถูกสร้างไม่เกินจำนวนที่บอก pool ไว้ request ที่พบว่าทุกตัวถูกใช้อยู่จะรอให้ว่างสักตัว ไม่เกิน `wait` connection ที่ server ปิดไปแล้ว เช่นเมื่อฐานข้อมูลถูก restart จะถูกพบตอนหยิบ และมีการสร้างตัวใหม่แทน ตัวที่ถูกทิ้งค้างไว้ใน transaction หรือเสียหาย จะถูกปิดและไม่แจกออกไปอีก สิ่งอื่นที่ตั้งไว้บน connection เช่นตัวแปรของ session หรือตารางชั่วคราว จะคงอยู่สำหรับผู้ที่หยิบมันไปคนถัดไป

@@code@@

@@code@@

`postgres.same(&pool)` คือ pool สำหรับอีก thread หนึ่ง `postgres.drain_pool(&pool)` ปิด connection ที่ไม่มีใครใช้ และ `postgres.usable(&db)` บอกว่า connection ยังใช้ได้อยู่หรือไม่

## Statement

parameter ของ statement คือ `?` เหมือนกับ driver ทุกตัวของ `std/database/sql` และถูกส่งแยกจากข้อความ ไม่มีวันถูกใส่รวมลงไปในข้อความ ส่วน `?` ที่ตั้งใจให้ PostgreSQL เช่น operator ของ `jsonb` ให้เขียนเป็น `??` PostgreSQL ไม่มี key ของแถวที่เพิ่มล่าสุด (`last_id` เป็น 0) statement ที่ต้องการค่านี้ให้ลงท้ายด้วย `RETURNING id` แล้วรันด้วย `query`

| PostgreSQL | ค่า |
|---|---|
| `int2`, `int4`, `int8`, `oid` | `Int` |
| `float4`, `float8` | `Real` |
| `bool` | `Int` เป็น 1 หรือ 0 |
| `bytea` | `Blob` |
| type อื่นทั้งหมด รวมถึง `numeric` และวันที่ | `Text` ตามที่ PostgreSQL เขียนออกมา |

`COPY ... FROM STDIN` จะถูกปฏิเสธ message หนึ่งจาก server มีขนาดได้ไม่เกิน 256 MiB

## Error

ความผิดพลาดคือ `sql.Error` โดย `code` ของมันคือ SQLSTATE เช่น 23505 เมื่อเป็นตัวเลขล้วน และเป็น 0 เมื่อมีตัวอักษร ส่วน message ลงท้ายด้วย SQLSTATE สำหรับความผิดพลาดที่ server ไม่ได้รายงาน `code` จะเป็น `postgres.DRIVER` (-1)

| `sql.Kind` | เมื่อใด |
|---|---|
| `Constraint` | class 23: กฎของตารางปฏิเสธการเปลี่ยนแปลง |
| `Busy` | 40001, 40P01, 55P03: statement แพ้ให้ statement อื่น หรือ connection ใน pool ถูกใช้อยู่ทุกตัว |
| `Lost` | connection ล้มเหลว, class 08 หรือ 57P: server กำลังหยุดหรือกำลังเริ่ม |
| `Other` | statement ที่ผิด password ที่ผิด และกรณีอื่นๆ |

หลังได้ `Lost` จะไม่รู้ว่า statement มีผลแล้วหรือไม่ โปรแกรมควรรันซ้ำเฉพาะสิ่งที่รันสองครั้งได้อย่างปลอดภัย

## การ login

ใช้ SCRAM-SHA-256 และ server ต้องพิสูจน์ด้วยว่ารู้ password server ที่ขอตัว password เองจะได้รับคำตอบเฉพาะผ่าน TLS เท่านั้น server ที่ตั้งให้เชื่อถือ user จะไม่ขออะไร และในกรณีนั้นมันก็ไม่ได้พิสูจน์อะไรเช่นกัน ไม่รองรับ MD5: user ที่ password ถูกเก็บด้วยวิธีนั้นต้องตั้งใหม่หลังจากกำหนด `password_encryption = scram-sha-256`

สิ่งที่ยังไม่มี: การยืนยันตัวตนแบบ MD5 และ GSS, client certificate จากไฟล์ของ `libpq`, `LISTEN` และ `NOTIFY`, `COPY`, การเชื่อมต่อผ่าน Unix socket และการเก็บ statement ที่ prepare ไว้ใช้ข้ามสองครั้ง (แต่ละครั้งถูกส่งพร้อม parameter ใน round trip เดียว)

## Test

`scripts/test-databases.sh` ซึ่งรันจาก root ของ repository จะเริ่ม PostgreSQL ใน container ที่รับเฉพาะ TLS รัน `lib_test.nx` กับมัน และ restart มันขณะที่ `examples/service` กำลังส่ง load สคริปต์นี้ต้องใช้ Docker ถ้าไม่มี server `nexus test lib_test.nx` จะรัน test ที่ไม่ต้องใช้ server ส่วน test ที่ต้องใช้จะไม่ทำอะไรและแสดงเป็น `ok`

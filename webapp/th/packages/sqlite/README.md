<!-- source: 7823489f2997b704 -->
# sqlite

SQLite ในฐานะ driver ของ `std/database/sql` คือฐานข้อมูลในไฟล์เดียว หรือในหน่วยความจำ โดยไม่ต้องรัน server มันเรียก SQLite ของระบบผ่านไฟล์ C ไฟล์เดียวคือ `sqlite.c` และ block `unsafe` ทุก block ใน package เป็นการเรียกไฟล์นั้น

package นี้อยู่ใน repository นี้จนกว่าจะมี repository ของตัวเอง โปรแกรมดึงมันด้วย:

    nexus get github.com/prasansrisopa456/NEXUS_Project/packages/sqlite

คำสั่งนี้ใช้ tag ล่าสุดของ repository และเขียนลงใน `nexus.mod` กับ `nexus.sum` โปรแกรมที่อยู่ข้างสำเนาของ repository ระบุไดเรกทอรีใน `nexus.mod` แทนได้:

    require github.com/prasansrisopa456/NEXUS_Project/packages/sqlite ../../packages/sqlite

ต้องมี SQLite 3.37 ขึ้นไปพร้อม header ของมัน macOS มีอยู่แล้ว ส่วนบน Debian หรือ Ubuntu คือ package `libsqlite3-dev`

## Statement และ parameter

@@code@@

@@code@@

ข้อความของ statement เป็น `str` ซึ่งคือข้อความที่เขียนไว้ใน source ส่วน `String` คือข้อความที่โปรแกรมประกอบขึ้น compiler จะไม่ยอมให้ผ่าน

    let statement = string_from("DELETE FROM people WHERE name = '")
    ...
    db.execute(statement, &sql.params())      // error: expected `str`, found `String`

ดังนั้นสิ่งที่ผู้ใช้ส่งมาจะเข้าไปได้ในฐานะ parameter เท่านั้น ซึ่ง SQLite ไม่มีวันอ่านมันเป็น SQL อีกสองกฎปิดช่องที่เหลือ

- ข้อความต้องเป็น statement เดียวพอดี `"DELETE FROM a; DROP TABLE b"` จะไม่รันทั้งสองคำสั่ง และ fail ด้วย code `sqlite.MISUSE`
- จำนวน parameter ต้องเท่ากับจำนวนเครื่องหมาย `?` ตัว SQLite เองจะใส่ null ตรงตำแหน่งที่ขาด

`execute` ให้ `sql.Done` ที่มี `changed` และ `last_id` ซึ่ง SQLite เก็บไว้ประจำ connection สองค่านี้บอกว่า `INSERT`, `UPDATE` หรือ `DELETE` ครั้งล่าสุดทำอะไร ดังนั้นหลัง statement ชนิดอื่น ค่าทั้งสองยังเป็นของครั้งก่อนหน้า

## Statement ที่เลือกรูปร่างตอน runtime และการอ่านทีละแถว

การค้นหาที่ผู้ใช้เลือก filter ได้ ต้องใช้ statement ที่ประกอบขึ้นตอนโปรแกรมรัน `sql.Statement` คือสิ่งนั้น ได้แก่ชิ้นส่วนข้อความจาก source ที่ต่อกันตามลำดับที่โปรแกรมเพิ่ม แต่ละชิ้นเป็น `str` จึงยังคงไม่มีทางใส่ `String` ลงใน statement ได้

`sql.each` ส่งแถวให้ฟังก์ชันทีละแถว statement ที่มีหนึ่งล้านแถวจึงใช้หน่วยความจำเท่ากับหนึ่งแถว ฟังก์ชันคืน false เพื่อหยุด

@@code@@

@@code@@

| | |
|---|---|
| `sql.statement(first)`, `sql.add(&mut statement, part)` | statement ที่ประกอบจากชิ้นส่วนข้อความจาก source |
| `sql.each(&mut db, &statement, &with, &mut state, row)` | รัน statement และเรียก `row(&mut state, &rows)` สำหรับแต่ละแถว ซึ่งอยู่ที่ตำแหน่ง 0 ของ `rows` และให้จำนวนแถวที่ `row` ได้รับ |
| `sql.run(&mut db, &statement, &with)` | `execute` สำหรับ `Statement` |
| `sql.rows(&mut db, &statement, &with)` | `query` สำหรับ `Statement` |

ขณะที่ `each` ทำงาน connection ถูกให้มันยืมอยู่ ฟังก์ชันจึงรัน statement อื่นบน connection เดียวกันไม่ได้ compiler ไม่ยอมให้ผ่าน

## ค่า

| ใน SQLite | `sql.Value` | อ่านด้วย |
|---|---|---|
| `INTEGER` | `Int(i64)` | `sql.int_at`, `sql.real_at` |
| `REAL` | `Real(f64)` | `sql.real_at` |
| `TEXT` | `Text(String)` | `sql.text_at` |
| `BLOB` | `Blob(String)` | `sql.text_at` |
| `NULL` | `Null` | `sql.is_null` ส่วนตัวอื่นให้ `Option.None` |

null ไม่ใช่ศูนย์และไม่ใช่ข้อความว่าง ฟังก์ชัน `_at` แต่ละตัวให้ `Option` และโปรแกรมเป็นผู้บอกว่าค่าที่ไม่มีหมายความว่าอะไร `query` อ่านทุกแถวก่อนคืน statement ที่ให้หนึ่งล้านแถวจึงต้องใช้หน่วยความจำสำหรับทั้งหมดนั้น ให้ขอเพียงบางส่วนด้วย `LIMIT` หรืออ่านด้วย `sql.each` ข้างต้น

## Transaction

@@code@@

@@code@@

`sql.transaction` รันฟังก์ชันระหว่าง `BEGIN` กับ `COMMIT` และ `ROLLBACK` ถ้าฟังก์ชันคืน error ฟังก์ชันนั้นสร้างด้วย `bind(state, function)` จึงพกสิ่งที่ต้องใช้ติดไปด้วย ส่วน `sql.begin`, `sql.commit` และ `sql.rollback` มีไว้สำหรับโค้ดที่ต้องใช้แยกกัน

## Error

ความผิดพลาดคือ `sql.Error` ประกอบด้วย `kind`, `code` ของ SQLite (แบบ extended เช่น 2067 สำหรับค่าที่ต้องไม่ซ้ำแต่ซ้ำ) และ `message` คือเหตุผลตามคำของ SQLite

| `sql.Kind` | เมื่อใด | server ทำอย่างไร |
|---|---|---|
| `Constraint` | กฎของตารางปฏิเสธการเปลี่ยนแปลง: `UNIQUE`, `NOT NULL`, `CHECK`, foreign key | ตอบ 409 หรือ 422 |
| `Busy` | connection อื่นถือฐานข้อมูลอยู่ และรอจนหมดเวลา | ตอบ 503 หรือลองใหม่ |
| `Other` | statement ที่ผิด ไฟล์ที่เปิดไม่ได้ disk ที่เต็ม | บันทึก log แล้วตอบ 500 |

`sql.Kind.Lost` เป็น kind ของ driver สำหรับฐานข้อมูลแบบ server เมื่อ connection ล้มเหลว SQLite เป็นไฟล์ และ package นี้ไม่เคยให้ kind นี้

## การเปิด

| ฟังก์ชัน | |
|---|---|
| `sqlite.open(&path)` | ไฟล์ที่ `path` สร้างขึ้นถ้ายังไม่มี ส่วน path ที่ขึ้นต้นด้วย `file:` จะถูกอ่านเป็น URI |
| `sqlite.open_existing(&path)` | ไฟล์ที่ต้องมีอยู่แล้ว |
| `sqlite.open_to_read(&path)` | เหมือนกัน และปฏิเสธการเขียนทุกครั้ง |
| `sqlite.memory()` | ฐานข้อมูลในหน่วยความจำ หายไปเมื่อ connection จบ |
| `sqlite.close(db)` | ปิดทันทีและบอกว่าสำเร็จหรือไม่ |
| `sqlite.wait(&mut db, time.SECOND)` | statement จะรอ connection อื่นนานเท่าไร เป็น 5 วินาทีจนกว่าจะเรียกฟังก์ชันนี้ |

`Database` ถูกปิดเมื่อเจ้าของของมันจบลง ในทุกเส้นทางที่ออกจากฟังก์ชัน มันคือ connection เดียว สำหรับ thread เดียว

## Pool สำหรับ server

การเปิด connection ต้องอ่าน schema ของฐานข้อมูล ซึ่งมีต้นทุนมากกว่า statement เล็กๆ server จึงเปิด connection ค้างไว้ระหว่าง request

    let pool = sqlite.pool(&path, 32)          // once, at the start
    ...
    let mut db = sqlite.take(&pool)?           // in a handler
    db.query("SELECT ...", &with)?
    // `db` goes back to the pool here

- `sqlite.pool(&path, most)` เปิด connection ค้างไว้ไม่เกิน `most` ตัวขณะที่ไม่มีใครใช้ ส่วนจำนวนที่ใช้งานพร้อมกันมีได้เท่าที่ถูกขอ
- `sqlite.same(&pool)` คือ pool เดียวกันสำหรับเจ้าของอีกคน handler แต่ละตัวของ server ถือไว้หนึ่งตัว
- `sqlite.take(&pool)` ให้ connection ที่รออยู่ หรือเปิดตัวใหม่ ไฟล์ต้องมีอยู่แล้ว
- เมื่อเจ้าของของ connection จบลง มันจะกลับเข้า pool transaction ที่ยังเปิดค้างจะถูกยกเลิกก่อน handler ที่ return ก่อนกำหนดด้วย `?` จึงไม่ทิ้งอะไรไว้ให้ request ถัดไป และเวลาที่ statement รอจะกลับเป็น 5 วินาที ส่วน `PRAGMA` หรือตารางชั่วคราวยังอยู่บน connection
- `sqlite.drain(&pool)` ปิดตัวที่รออยู่ การจบของเจ้าของคนสุดท้ายของ pool ก็ทำอย่างเดียวกัน

pool เขียนด้วย NEXUS คือ connection ที่รออยู่เป็น list ใน `sync.Mutex` ที่เจ้าของ pool ทุกคนใช้ร่วมกัน และ connection ที่กลับมาถูก `Drop` ใส่เข้าไปใน list

ใน `examples/service` client 16 ตัวอ่านหนึ่งแถวได้ 128,000 ครั้งต่อวินาทีผ่าน pool แต่เมื่อเปิด connection ใหม่ทุก request ได้ 40,000 ครั้ง

## สิ่งที่ไม่ได้ทำ

- การเชื่อถือ cursor โดย `start`, `next` และ `end` มีไว้สำหรับ `sql.each` โปรแกรมที่เรียกมันเองจะถือ `sql.Cursor` ซึ่งเป็นค่าที่มันอาจส่งให้ connection อื่น หรือเก็บไว้หลัง statement จบไปแล้ว connection จึงหา cursor ในบรรดา statement ที่ตัวเองเปิดอยู่ก่อนใช้: `next` fail ด้วย `MISUSE` สำหรับ cursor ที่มันไม่รู้จัก และ `end` จะไม่แตะต้องมัน `Database` เขียนออกมาเป็น literal หรือคัดลอกไม่ได้ connection จึงมีเจ้าของคนเดียว

- statement ที่โปรแกรมถือแบบ prepare ไว้ในฐานะค่าหนึ่ง connection ทำสิ่งนี้เอง: มันเก็บ statement 32 ตัวล่าสุดที่รันไว้ตามข้อความ และ statement ที่ถูกรันซ้ำ SQLite ไม่ต้องอ่านใหม่ `sqlite.kept(&db)` บอกว่าเก็บไว้กี่ตัว connection หนึ่งเปิด statement พร้อมกันได้ 64 ตัว คือ 32 ตัวที่เก็บไว้กับอีก 32 ตัว ตัวที่เกินจะถูกปฏิเสธด้วย code `MISUSE` query เล็กๆ ใช้เวลา 0.54 microsecond ด้วยวิธีนี้ และ 1.32 ถ้าไม่ใช้ วัดบน Apple M4 Max
- ชื่อของ parameter (`:name`) และฟังก์ชันหรือ collation ที่โปรแกรมกำหนดเอง
- SQLite ฉบับของตัวเอง มันใช้ของระบบ ซึ่งเวอร์ชันและ option ต่างกันไปในแต่ละระบบ
- ฐานข้อมูลอื่น PostgreSQL และ MySQL คือ `packages/postgres` และ `std/database/mysql` ซึ่งใช้ interface เดียวกันของ `std/database/sql`

## Test

รัน `nexus test lib_test.nx` ในไดเรกทอรีนี้ ครอบคลุมค่าทุกชนิดทั้งขาเข้าและขาออก ข้อความที่จะเปลี่ยน statement ได้ถ้าถูกต่อเข้าไป สอง statement ในข้อความเดียว จำนวน parameter ที่ผิด ความผิดพลาดแต่ละชนิดตาม code ที่ระบุไว้ในเอกสาร transaction ไฟล์ สอง connection บนไฟล์เดียว pool การอ่านทีละแถว statement ที่ประกอบจากชิ้นส่วน และ statement ที่ connection เก็บไว้ ชุด test ของ compiler รัน test เหล่านี้ และรันตัวอย่างข้างต้นเทียบกับ output ที่แสดง

<!-- source: 5751757d18af8260 -->
### ชนิดข้อมูล

#### Cors

@@code@@

หน้าใดของเว็บไซต์อื่นที่ browser ยอมให้อ่านคำตอบได้

### ฟังก์ชัน

#### access_log

@@code@@

เขียนหนึ่งบรรทัดสำหรับ request ทุกรายการเมื่อสร้างคำตอบของมันเสร็จ ได้แก่ method,
path, status, จำนวน byte ของ body, เวลาที่ใช้เป็นหนึ่งในล้าน
ของวินาที, address ของ client และ id ของ request
ถ้ามี `request_id` อยู่ก่อนหน้า ส่วน query จะไม่ถูกเขียน เพราะเป็นที่ที่
token และชื่อมักไปโผล่

#### bearer

@@code@@

ให้ request ผ่านเฉพาะเมื่อมี `Authorization: Bearer <token>` และมี
token ที่ `check` ยอมรับ โดย `check` ได้รับ token แล้วให้ว่า token นั้น
แทนใคร หรือไม่ให้ค่าเลย handler ที่ตามมาหาค่านั้นได้ด้วย
`http.value(request, "subject")` กรณีอื่นทั้งหมดได้ 401

สำหรับ JWT ให้ `check` เป็นฟังก์ชันที่เรียก `jwt.verify` แล้วให้ค่า
claim `sub` โดย bind ไว้กับ key (ดูคู่มือของ package)

#### body_limit

@@code@@

ตอบ 413 ให้ request ที่ body ยาวเกิน `most` byte
ใช้กับ route ที่รับน้อยกว่าที่ server ทั้งตัวรับ ถึงจุดนี้
body ถูกอ่านเข้ามาแล้ว ขีดจำกัดที่กัน body ไม่ให้เข้าสู่หน่วยความจำคือ
`Limits.body` ของ server มันไม่เห็น body ที่เข้ามาระหว่างที่ handler
ทำงาน (`early` ของ `std/net/http2`): handler แบบนั้นนับสิ่งที่อ่านเอง

#### cors

@@code@@

บอก browser ว่าหน้าใดของเว็บไซต์อื่นอ่านคำตอบได้
request ที่ไม่มี header `Origin` จะผ่านไปตามเดิม คำถามที่
browser ถามก่อน (`OPTIONS` พร้อม `Access-Control-Request-Method`)
จะถูกตอบตรงนี้ด้วย 204 และไปไม่ถึง handler เว็บไซต์
ที่ไม่ได้รับอนุญาตจะได้คำตอบที่ไม่มี header เหล่านั้น หน้าของมัน
จึงอ่านคำตอบไม่ได้ นี่เป็นกฎสำหรับ browser ไม่ใช่การตรวจว่า
ใครมีสิทธิ์เรียก service

#### cors_for

@@code@@

กฎที่อนุญาตให้เว็บไซต์เดียวใช้ `GET`, `POST`, `PUT`, `PATCH` และ
`DELETE` พร้อม header `Content-Type` และ `Authorization` โดยจำ
คำตอบของคำถามแต่ละครั้งไว้สิบนาที และไม่มี cookie

#### rate_limit

@@code@@

ให้ address ของ client แต่ละรายส่ง request ได้ `most` ครั้งในทุกช่วง `window`
นาโนวินาที และตอบครั้งที่เหลือด้วย 429 พร้อม `Retry-After`
address คือ `request.remote` ถ้าอยู่หลัง proxy client ทุกรายจะมี
address ของ proxy ในกรณีนั้นขีดจำกัดจึงควรอยู่ที่ proxy

ขีดจำกัดแต่ละตัวมีตารางนับจำนวนของตัวเอง อยู่ใน `sync.Mutex`
ที่ thread ของ server ใช้ร่วมกัน ตารางเก็บได้ครั้งละ 8192
address ถ้ามีมากกว่านั้น บาง address จะใช้ตัวนับร่วมกัน ซึ่งอาจ
ปฏิเสธ client เร็วเกินควร แต่ไม่มีวันปล่อยให้เกินผ่านไป โปรแกรมจะหยุด
ถ้า `most` หรือ `window` ไม่มากกว่า 0

#### request_id

@@code@@

ให้ id แก่ request ทุกรายการ คือค่าใน header `X-Request-Id` ของมัน
ถ้าค่านั้นเป็นตัวอักษร ตัวเลข `-`, `_` และ `.` ไม่เกิน 64 ตัว มิฉะนั้น
จะใช้เลขฐาน 16 แบบสุ่ม 16 หลัก handler ที่ตามมาหา id ได้ด้วย
`http.value(request, "request-id")` และคำตอบมี id นี้อยู่ใน
`X-Request-Id`

#### secure_headers

@@code@@

เพิ่ม header ให้คำตอบทุกรายการที่ยังไม่มี header ชื่อนั้น ได้แก่ ห้ามเดา
ชนิดของ body, ห้ามแสดงหน้านี้ใน
frame, ไม่ส่ง address ต่อให้เว็บไซต์อื่น, ไม่โหลดอะไร
จากหน้านี้ และไม่ให้ cache เก็บอะไรไว้ ค่าเหล่านี้เหมาะกับ service
ที่ตอบด้วยข้อมูล ส่วน service ที่ส่งหน้าให้ browser ต้องตั้ง
`Content-Security-Policy` และ `Cache-Control` เอง
ไม่มีการตั้ง `Strict-Transport-Security` เพราะเป็นหน้าที่ของผู้ที่เป็นจุดจบ
ของ TLS คือ proxy ที่อยู่ด้านหน้า

#### time_limit

@@code@@

จำกัดเวลาของ handler ที่ตามมาไว้ที่ `most` นาโนวินาที ค่า 0 หรือ
ต่ำกว่าคือไม่จำกัด และถ้ามีขีดจำกัดสองตัว ตัวที่ครบก่อนจะมีผล
ไม่มีอะไรหยุด handler จากภายนอกได้ เมื่อถึงขีดจำกัด การรอของมันจะยอมเลิก
แบบเดียวกับการรอของ task ที่ถูกขอให้หยุด (`task.stopped()` เป็น
true, การอ่าน connection จะ fail, `time.sleep` จะ return) แล้ว
handler ก็ตอบสิ่งที่มันจะตอบในตอนนั้น handler ที่คำนวณอย่างเดียว
จะทำต่อไปจนกว่าจะถาม `task.stopped()`

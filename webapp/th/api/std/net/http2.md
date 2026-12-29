<!-- source: 9cbf189fde9b4c88 -->
### ชนิดข้อมูล

#### Limits

@@code@@

สิ่งที่ client ทำให้ server ใช้ได้ และเวลาที่ server รอ client

### ฟังก์ชัน

#### limits

@@code@@

`http.limits()` สำหรับแต่ละ request, 100 request พร้อมกันบนหนึ่ง
connection, 1024 handler, body 8 MiB ต่อหนึ่ง connection, reset 1000
ครั้งและเพิ่มอีก 33 ในแต่ละวินาที และ overhead 1 MiB ทุก request
มาแบบครบทั้งก้อน

#### run

@@code@@

รับ connection จนกว่าจะมีการเรียก `net.stop` และตอบทุก
request ด้วย `handler` เหมือนที่ `http.run` ทำกับ HTTP/1.1 client
ที่เริ่มด้วย byte แรก ๆ ของ HTTP/2 ได้คำตอบเป็น HTTP/2 ส่วนตัวอื่น
ได้คำตอบเหมือนที่ `http.run` ตอบ ด้วยขีดจำกัดของ `each`: พอร์ตเดียวและ
handler ตัวเดียวใช้ได้กับทั้งสองแบบ ตัวนี้ไม่มี TLS ซึ่งมีแต่
client ที่รู้จัก server เท่านั้นที่พูด HTTP/2; สำหรับ browser ใช้
`std/net/https2`

เมื่อเป็น HTTP/2:

thread ที่อ่าน request มาเป็นตัวเรียก handler ทีละตัวต่อกันไป ถ้าใช้เวลา
เกินหนึ่งหรือสอง millisecond connection จะทำงานต่อโดยไม่มี thread นั้น
และ request แต่ละตัวที่ยังรออยู่ได้ task ของตัวเอง ดังนั้น handler
ที่ช้าไม่ถ่วงใคร ตัวที่ fail จะถูกตอบด้วย 500 connection ไม่มี thread
ขณะที่ client ของมันเงียบ (`park_after`)

คำตอบของ
`http.streamed` หรือ `http.events` ถูกส่งออกไปตามที่ถูก post; ส่วนคำตอบของ
`http.switch_protocols` จะกลายเป็น 500 เพราะ HTTP/2 ไม่มี
สิ่งนี้

หลัง `net.stop` client ทุกตัวได้รับ `GOAWAY`, handler ที่กำลังทำงาน
ทำจนจบและคำตอบของมันถูกส่งออกไป ส่วนสิ่งที่ยังมาไม่ครบจะถูก
ปฏิเสธ

#### run_over

@@code@@

`run` ที่เรียก `start` ให้กับ connection ใหม่แต่ละเส้น เหมือนของ
`http.run_over`: ใช้วาง layer อย่าง TLS บน connection ถ้า
layer นั้นเป็นตัวตัดสิน version `asked` บอกว่าเป็น HTTP/2 หรือไม่ และ
ถูกเรียกเมื่อ handshake เสร็จแล้ว

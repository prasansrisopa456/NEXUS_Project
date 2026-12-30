<!-- source: e602f8ff0e2b8c9b -->
### ชนิดข้อมูล

#### Call

@@code@@

request ที่คำตอบยังไม่มา

#### Client

@@code@@

ถาม server ผ่าน HTTP/2 จาก task กี่ตัวพร้อมกันก็ได้: ใส่มันใน `Shared`
เพื่อส่งให้ task เหล่านั้น มันมี connection เดียวต่อหนึ่ง server ซึ่งเปิดเมื่อ
ต้องใช้ครั้งแรก และ request ทั้งหมดไปยัง server นั้นวิ่งเคียงกันบน
connection นี้ server รับได้ทีละจำนวนหนึ่งซึ่งมันบอกเอง ปกติคือ 100
ขึ้นไป; ตัวที่เกินจากนั้นรอคิว

เมื่อเจ้าของของมันจบ connection ทั้งหมดถูกปิด และสิ่งที่ยังรอคำตอบอยู่
ได้ error

#### ClientOptions

@@code@@

client ถามอย่างไร และรับอะไรได้แค่ไหน เวลามีหน่วยเป็น nanosecond

#### Limits

@@code@@

สิ่งที่ client ทำให้ server ใช้ได้ และเวลาที่ server รอ client

### ฟังก์ชัน

#### answer

@@code@@

รอ header ของคำตอบ ส่วน body อ่านด้วย `http.answer_body`: server
ส่งได้เร็วเท่าที่มีการอ่านเท่านั้น โดยล่วงหน้าได้ 4 MiB ใครที่ปล่อย call
หรือปล่อยคำตอบของมันก่อนจบ ถือว่าจบ call นั้น

#### client

@@code@@

client สำหรับ server ที่ไม่มี TLS ซึ่งต้องรู้อยู่ก่อนว่าพูด HTTP/2
(`h2c` แบบ prior knowledge) สำหรับ `https://` มี `https2.client`
ของ `std/net/https2` ซึ่งให้ `Client` สำหรับใช้กับ function
ในหน้านี้

#### client_options

@@code@@

30 วินาที, คำตอบยาวได้ถึง 16 MiB พร้อม header ได้ถึง 64 KiB,
connection ที่เก็บไว้ 45 วินาที ซึ่งสั้นกว่าที่ server เก็บ และไม่ส่ง
`PING`

#### client_over

@@code@@

client ที่ connection สำหรับ `https://` ของมันมี layer อย่าง TLS:
`start` ถูกเรียกพร้อม connection, ชื่อของ server และเวลาที่ใช้ได้
แล้วบอกว่า server พูด HTTP/2 หรือไม่ ถ้าไม่ `get` และ `fetch`
จะถามด้วย HTTP/1.1 โดยใช้ connection ใหม่ทุก request

#### fetch

@@code@@

ส่ง request หนึ่งตัว และให้คำตอบเมื่อมาครบแล้ว `headers` คือสิ่งที่จะ
ส่งเพิ่ม; ชื่อถูกส่งเป็นตัวพิมพ์เล็ก และตัวที่บอกว่าข้อความถูกส่งอย่างไร
(`Host`, `Content-Length`, `Connection` และตัวแบบเดียวกัน) จะไม่
เอาจากโปรแกรม คำตอบที่มี status ใดก็ถือเป็นคำตอบ และไม่ตาม redirect
header หลัง body อยู่ใน `http.trailers`

error เกิดเมื่อ URL ผิด, ไปไม่ถึง server หรือ server จบ request,
หมดเวลา และเมื่อคำตอบไม่ใช่ HTTP หรือยาวเกินไป request ที่ server
ยังไม่ได้แตะ (`untouched`) ถูกส่งซ้ำได้ถึงเก้าครั้ง ครั้งแรกทันที
ที่เหลือกระจายในหนึ่งถึงสามวินาที; ตัวอื่นถูกส่งครั้งเดียว เพราะ
server อาจทำตามไปแล้ว

#### get

@@code@@

คำตอบของ `GET url`

#### limits

@@code@@

`http.limits()` สำหรับแต่ละ request, 100 request พร้อมกันบนหนึ่ง
connection, 1024 handler, body 8 MiB ต่อหนึ่ง connection, reset 1000
ครั้งและเพิ่มอีก 33 ในแต่ละวินาที และ overhead 1 MiB ทุก request
มาแบบครบทั้งก้อน

#### open

@@code@@

เริ่ม request ที่ body ถูกส่งไปตามที่ post เข้า `box` เหมือนที่
`http.streamed` ทำกับคำตอบ จนถึง `net.finish` และอ่านคำตอบไปพร้อม
กับที่มันเข้ามา ทั้งสองทางเดินพร้อมกันได้ ตัวนี้จึงมีไว้สำหรับการเรียกแบบ
gRPC และ body ที่ใหญ่เกินกว่าจะถือไว้ทั้งก้อน

    let box = net.mailbox(65536)
    let to = net.sender(&box)
    let call = http2.open(&client, "POST", &url, &headers, box)?
    net.post_within(&to, message, 10 * time.SECOND)
    net.finish(&to)
    let mut response = http2.answer(call)?
    let after = http.trailers(&mut response)
    let mut body = http.answer_body(&mut response)
    // read `body` to its end, and then
    let fields = http.trailer_fields(&after)

mailbox จะว่างลงเมื่อ server มีที่ให้สิ่งที่อยู่ในนั้นแล้วเท่านั้น
`net.post` จึงเป็น false เมื่อมันเต็ม ส่วน `net.post_within` จะรอ
ทั้งสองเป็น false เมื่อ call จบแล้ว: เมื่อคำตอบมาครบ ไม่ว่ายังเหลืออะไร
ให้ส่ง, เมื่อ server จบ call และเมื่อไม่มีใครอ่านคำตอบแล้ว ต้องใช้กับ
server ที่พูด HTTP/2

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

หลัง `net.stop` client ทุกตัวได้รับ `GOAWAY` และสิ่งที่มันถามไว้
ก่อนจะรู้ยังได้รับคำตอบ รวมถึง request ที่ยังมาไม่ครบ
`http.events` จบลง ส่วนคำตอบอื่นที่ถูกส่งตามที่ถูก post และ body ที่
handler อ่านตามที่มันมา (`early`) มีเวลา `write_time` ให้ไปถึงจุดจบ

#### run_over

@@code@@

`run` ที่เรียก `start` ให้กับ connection ใหม่แต่ละเส้น เหมือนของ
`http.run_over`: ใช้วาง layer อย่าง TLS บน connection ถ้า
layer นั้นเป็นตัวตัดสิน version `asked` บอกว่าเป็น HTTP/2 หรือไม่ และ
ถูกเรียกเมื่อ handshake เสร็จแล้ว

#### untouched

@@code@@

error ของ request บอกหรือไม่ว่า server ยังไม่ได้ทำอะไรกับมัน จึงส่งซ้ำ
ได้ไม่ว่ามันจะขออะไร: server ปฏิเสธมัน หรือกำลังจะปิด connection
`get` และ `fetch` ลองซ้ำให้แล้ว

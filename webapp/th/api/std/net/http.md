<!-- source: 1dfc2abc614e8a40 -->
### ชนิดข้อมูล

#### Body

@@code@@

body ของ request หรือของคำตอบ ที่อ่านทีละชิ้น: เป็น `io.Reader`

#### Chunks

@@code@@

body แบบ chunk ในขณะที่ถูกแยกออกจากกัน แต่ละ chunk คือขนาดของมันใน
เลขฐาน 16 บนหนึ่งบรรทัด ตามด้วย byte ของมันและการขึ้นบรรทัดใหม่ chunk
ขนาด 0 คือจุดจบของ body และอาจมีบรรทัดตามมาได้จนถึงบรรทัดว่าง

#### Client

@@code@@

วิธีที่ client ส่ง request

#### Drained

@@code@@

จำนวน byte ที่ใช้เสร็จแล้วตั้งแต่การเรียกครั้งก่อน และไม่มีใครอ่าน body
นี้อีกแล้วหรือไม่

#### Header

@@code@@

#### Inflow

@@code@@

อีกฝั่งของ body ที่อ่านไปพร้อมกับที่มันเข้ามา: สำหรับ server ซึ่งให้มันแก่
request ด้วย `comes_by` และใส่สิ่งที่เข้ามาลงไป

#### Limits

@@code@@

สิ่งที่ client บังคับให้ server ใช้ได้ และเวลาที่ server รอ client
เวลามีหน่วยเป็นนาโนวินาที

#### Request

@@code@@

#### Response

@@code@@

#### Router

@@code@@

handler แยกตาม method และ path

#### Talk

@@code@@

connection ของ HTTP/1.1 ใน server ที่พูดอีก version หนึ่งด้วย
และพบแล้วว่า client ตัวนี้ไม่พูด อย่างที่ `std/net/http2` ทำ:
คือสิ่งที่ `run` เก็บไว้ให้ connection ระหว่าง turn

#### Trailers

@@code@@

header ที่ไปหลัง body ของคำตอบ: สิ่งที่รู้ได้เมื่อสร้าง body เสร็จแล้วเท่านั้น
เช่น status ของการเรียกแบบ gRPC

#### Url

@@code@@

ปลายทางของ request

### ฟังก์ชัน

#### add_header

@@code@@

เพิ่ม header ลงใน response ส่วน `Content-Length`, `Connection` และ
`Transfer-Encoding` เป็นเรื่องที่ server กำหนดเอง ค่าที่ให้มาสำหรับ header เหล่านี้
จะไม่ถูกส่ง การขึ้นบรรทัดใหม่ในค่าจะถูกส่งเป็นช่องว่าง

#### add_trailer

@@code@@

เพิ่ม header หลัง body หนึ่งตัว เหมือนใน `add_header` ตัวที่เป็นหน้าที่ของ
server จะไม่ถูกส่ง

#### answer_body

@@code@@

body ของคำตอบในรูปที่อ่านได้ แทน `response.body`: ใช้กับคำตอบที่ client
ให้มาก่อนที่จะมาครบ (`answer` ของ `std/net/http2`) ซึ่ง server
ส่งได้เร็วเท่าที่มีการอ่านเท่านั้น และใช้กับคำตอบที่ครบแล้วได้ด้วย การอ่าน
แต่ละครั้งรอนานเท่าที่ client กำหนด หรือตามที่ `body_within` บอก error
ของมันคือการรอที่นานเกินไป หรือส่วนที่เหลือที่จะไม่มาแล้ว

ใครที่ปล่อยมัน หรือปล่อยคำตอบ ก่อนถึงจุดจบ ถือว่าบอก server ว่าไม่ต้องการ
ส่วนที่เหลือแล้ว

#### answer_comes_by

@@code@@

`comes_by` สำหรับคำตอบ ใช้โดย client

#### answer_to

@@code@@

สิ่งที่ handler ตอบ `request` หรือ 500 ถ้ามัน fail: เป็นวิธีที่
server เรียก handler เหตุผลไปที่ stderr ไม่ใช่ไปที่ client

#### answered

@@code@@

คำตอบที่มี header ตามนี้พอดี: สำหรับ client ของ HTTP version อื่น
ซึ่งส่งต่อสิ่งที่ server ส่งมา

#### asked_span

@@code@@

span ของ request ที่ไปหา server อื่น ภายในตัวที่ task อยู่ สำหรับ module
ที่ส่ง request ด้วยวิธีของตัวเอง

#### authority

@@code@@

host ของ URL ตามที่ request ใช้เรียก: มี port ด้วย เว้นแต่เป็นตัวที่ URL
แบบนั้นใช้อยู่แล้ว และ address ของ version 6 อยู่ในวงเล็บเหลี่ยม

#### beats

@@code@@

บอกว่าคำตอบที่ส่งออกไปตามที่ถูก post จะได้บรรทัด comment
เมื่อเงียบนาน `beat_time` หรือไม่: เป็นจริงสำหรับคำตอบของ `events`

#### body

@@code@@

body ของ request ในรูปที่อ่านได้ (`io.Reader`) แทน `request.body`
ซึ่งว่างตั้งแต่จุดนี้ไป

request ส่วนใหญ่มาถึง handler แบบครบทั้งก้อน และ function นี้ให้สิ่งที่มีอยู่
server ของ HTTP/2 เรียก handler ได้ทันทีที่ header มาถึง (`early` ของ limits):
เมื่อนั้นการอ่านจะรอสิ่งที่จะเข้ามาต่อ นาน `body_time` ของ server หรือตามที่
`body_within` บอก และ client ส่งได้เร็วเท่าที่มันถูกอ่านเท่านั้น handler ที่อ่าน
body ด้วยวิธีนี้จึงใช้ได้กับทั้งสองแบบ

    let mut body = http.body(request)
    let mut piece = string_new()
    while body.read(&mut piece, 65536)? > 0 {
        ...
        piece = string_new()
    }

ย้ายมันไปอยู่กับ task ที่อ่านต่อหลัง handler ให้คำตอบแล้วได้ error คือการรอที่
นานเกินไป (`net.timed_out`) หรือส่วนที่เหลือที่จะไม่มาแล้ว: client เลิก request
หรือจากไป, server หยุด หรือคำตอบถูกส่งครบแล้ว

#### body_length

@@code@@

ความยาวของ body ที่ตามหลังส่วนหัวของ request หรือ -1
สำหรับ body แบบ chunk ส่วน error คือ status ที่ต้องใช้ตอบ

#### body_within

@@code@@

การอ่าน body แต่ละครั้งรอ client ได้นานเท่าไร หน่วยเป็นนาโนวินาที; 0 หรือ
น้อยกว่าคือไม่จำกัด

#### break_off

@@code@@

ส่วนที่เหลือจะไม่มาแล้ว body ที่มาครบแล้วยังอ่านได้

#### chunks

@@code@@

เริ่มที่ตำแหน่ง `at` ใน buffer

#### client

@@code@@

30 วินาที และคำตอบขนาดไม่เกิน 16 MiB

#### comes_by

@@code@@

ให้ body ของ `request` เข้ามาทาง `inflow` `tell` ถูกเรียกจาก thread ใดก็ได้
เมื่อ `drained` มีอะไรจะบอก และ `wait` คือเวลาที่การอ่านหนึ่งครั้งรอ เว้นแต่
โปรแกรมจะบอกเป็นอย่างอื่น

#### copy

@@code@@

request อีกหนึ่งชุด สำหรับผู้ที่ต้องดูมันหลังจาก handler
return ไปแล้ว body ที่ยังเข้ามาอยู่ (`body`) อยู่กับตัวแรก

#### describe

@@code@@

สิ่งที่ span บอกเกี่ยวกับ request ที่ไปหา server อื่น ไม่รวม path: กับบาง
service ในนั้นมีรหัสผ่านอยู่

#### drained

@@code@@

`eager` บอกว่าตั้งแต่จุดนี้ไป server ต้องการรู้ถึงการอ่านทุกครั้งหรือไม่

#### event

@@code@@

ข้อความของ server-sent event หนึ่งรายการ ได้แก่ชื่อของมัน ซึ่งว่างได้ และ
ข้อมูลของมัน โดยแต่ละบรรทัดของข้อมูลเป็นหนึ่งบรรทัดของ event

#### events

@@code@@

`streamed` สำหรับ server-sent events อย่างที่ browser อ่านด้วย
`EventSource` โดยแต่ละข้อความต้องเป็น `event` หนึ่งรายการ

#### fetch

@@code@@

ส่ง request หนึ่งรายการแล้วอ่านคำตอบ ผ่าน connection ของ
ตัวเอง `Host`, `Content-Length` และ `Connection: close` ถูกเพิ่มให้
ส่วน `headers` คือสิ่งอื่นที่จะส่งด้วย คำตอบที่มี status ใดก็ตามนับเป็น
คำตอบ error มีไว้สำหรับ URL ที่ผิด (ดู `parse_url`)
server ที่ติดต่อไม่ได้ เวลาที่หมดลง และคำตอบ
ที่ไม่ใช่ HTTP หรือยาวเกินไป ไม่มีการตาม redirect ส่วน URL
แบบ `https://` ใช้ `std/net/https`

#### get

@@code@@

คำตอบของ `GET url`

#### handler

@@code@@

router ในรูปของ handler โดย request จะไปที่ route แรกที่
ตรงกับ path และ method ของมัน path ที่ไม่ตรง route ใดจะได้ 404 ส่วน path
ที่ตรงแต่เป็น method อื่นจะได้ 405 พร้อมรายการ method ใน
`Allow`

#### head_end

@@code@@

จุดที่ส่วนหัวของ request จบใน `buffer` คือ index ถัดจาก
บรรทัดว่าง หรือ -1 ถ้าบรรทัดว่างยังมาไม่ถึง `from` คือจุดที่
การตรวจครั้งก่อนหยุดไว้

#### header

@@code@@

ค่าของ header หนึ่งของ request ในตำแหน่งที่มันอยู่ โดยไม่มีการคัดลอก
การเทียบชื่อไม่สนตัวพิมพ์เล็กใหญ่

#### inflow

@@code@@

`enough` คือจำนวน byte ที่ต้องถูกอ่านก่อนที่ server จะต้องการรู้

#### is_method

@@code@@

method นี้เป็นคำเดียวหรือไม่ ซึ่งต้องเป็นอย่างนั้นจึงจะส่งได้

#### is_whole

@@code@@

body ของ response คือคำตอบทั้งหมดหรือไม่: false สำหรับคำตอบ
ของ `streamed`, `events` หรือ `switch_protocols`

#### json_response

@@code@@

response ที่มี body เป็นค่า JSON

#### keeps_open

@@code@@

บอกว่า connection ยังเปิดต่อหลังจากตอบ `request` หรือไม่

#### limits

@@code@@

header 8 KiB, body 1 MiB, เวลา 10 วินาทีสำหรับ header, 30 สำหรับ
body, 60 ระหว่าง request, 30 สำหรับการเขียน, 1024 connection และ
บรรทัด comment หนึ่งบรรทัดเมื่อ stream ของ event เงียบครบ 30 วินาที
ทุกคำตอบถูกส่งทันที

#### param

@@code@@

ส่วนของ path ที่ route ตั้งชื่อว่า `name` สำหรับ route
`/users/:id` และ path `/users/42` ค่าของ `param(request, "id")` คือ `42`

#### parse_head

@@code@@

อ่านส่วนหัวของ request ได้แก่ request line และ header จนถึง
และรวมบรรทัดว่าง ส่วน error คือ status ที่ต้องใช้ตอบ

#### parse_url

@@code@@

ส่วนต่างๆ ของ URL เช่น `http://example.com:8080/a?b=1` หรือ
`https://example.com/` ได้ค่าว่างถ้าเป็น URL ชนิดอื่น ไม่มี
host มี port ที่ไม่ใช่ port หรือมีช่องว่างหรือ control byte
สิ่งที่ตามหลัง `#` จะไม่ถูกส่ง

#### post_json

@@code@@

คำตอบของ request ที่มี body เป็นค่า JSON

#### pour

@@code@@

ส่วนถัดไปของ body และมันเป็นส่วนสุดท้ายหรือไม่

#### put_trailers

@@code@@

เพิ่ม header ตามที่ server ส่งมา สำหรับ client ของ HTTP
version อื่น

#### query_value

@@code@@

ค่าของ `name` ใน query ของ request เช่น
`a=1&b=two` โดย decode แล้ว

#### reason

@@code@@

คำที่มาคู่กับ status code

#### received

@@code@@

request ที่เข้ามาในรูปแบบอื่นที่ไม่ใช่ของ HTTP/1.1 สำหรับส่งให้
handler ของมัน: ใช้กับ server ของ HTTP version อื่น `target` คือ
path พร้อม query ตามที่ถูกส่งมา, `remote` คือ address ของ
client และ `secure` บอกว่ามันมาบน TLS หรือไม่ error คือ
status ที่จะใช้ตอบ: 400 สำหรับ target ที่ไม่ได้ขึ้นต้นด้วย `/`,
มีช่องว่าง, มี control byte หรือมี `%` ที่ไม่มี byte ตามหลัง และสำหรับ
request ที่ไม่ได้มี `Host` หนึ่งตัวพอดี; 414 สำหรับ target ที่ยาวเกินไป

#### request

@@code@@

request ที่ไม่ได้มาทาง connection ใช้สำหรับ test
ของ handler โดย `target` คือ path พร้อม query เช่น `/a?b=1`

#### respond

@@code@@

response ที่มี body ตามชนิดที่ระบุ

#### response_header

@@code@@

ค่าของ header หนึ่งของ response

#### route

@@code@@

เพิ่ม route โดย `pattern` คือ path ที่ส่วน `:name` รับส่วนใดก็ได้
หนึ่งส่วน และส่วนสุดท้าย `*name` รับทุกอย่างที่เหลือ

    /users              only `/users`
    /users/:id          `/users/42`, with `param(request, "id")` 42
    /files/*path        `/files/a/b.txt`, with `path` being `a/b.txt`

route แรกที่ตรงจะถูกใช้ จึงต้องเพิ่ม `/users/me` ก่อน
`/users/:id` route สำหรับ `GET` ตอบ `HEAD` ด้วย โปรแกรม
จะหยุดถ้า pattern ไม่ได้ขึ้นต้นด้วย `/`

#### router

@@code@@

router ที่ไม่มี route เลย ทุก request จะได้ 404

#### run

@@code@@

รับ connection ไปเรื่อยๆ จนกว่าจะมีการเรียก `net.stop` และตอบทุก
request ด้วย `handler` ซึ่งเป็นฟังก์ชันที่อาจมี state ของตัวเอง
(`bind(state, function)` หรือ `bound(function)` ถ้าไม่มี)
connection มี thread ในขณะที่ handler ของมันทำงาน และอีกช่วง
สั้นๆ หลังจากนั้น แต่ไม่มีในขณะที่ request ยังเดินทางเข้ามาหรือคำตอบ
กำลังเดินทางออกไป ทุก thread เป็นเจ้าของ handler โดย state ของมัน
ถูกใช้ร่วมกันและแก้ไขไม่ได้ การเรียก handler ที่ fail จะถูก
ตอบด้วย 500

#### run_over

@@code@@

`run` ที่เรียก `start` ให้กับ connection ใหม่แต่ละเส้นก่อนจะอ่านอะไร
จากมัน `start` ใช้วาง layer อย่าง TLS บน connection ซึ่ง
`std/net/https` ทำแบบนี้ connection ที่ `start` คืนค่า false จะถูก
ปิด `start` ทำงานบน thread และต้องไม่รอ

#### secure

@@code@@

บอกว่า request มาทาง TLS หรือไม่ ถ้าอยู่หลัง proxy ที่เป็นจุดจบของ TLS
ถือว่าไม่ได้มาทาง TLS โดย proxy จะบอกสิ่งที่มันได้รับมาไว้ใน header

#### send_over

@@code@@

ส่ง request หนึ่งรายการบน connection ที่ต่อไปยัง host ของ
`url` อยู่แล้ว และอ่านคำตอบ คือ `fetch` ที่ไม่มีขั้นตอนการเชื่อมต่อ

#### serve

@@code@@

ให้บริการ request ของ connection หนึ่งเส้นทีละรายการ จนกว่า
client จะปิด ขอให้ปิด ใช้เวลานานเกินไป หรือ
ส่งสิ่งที่ไม่ใช่ HTTP มา

#### set_header

@@code@@

กำหนดค่าให้ header หนึ่งของ response แทนค่าเดิมที่มี

#### set_request_header

@@code@@

กำหนด header ให้ request แทนค่าเดิมที่มี ใช้สำหรับ test

#### set_value

@@code@@

เก็บข้อมูลบางอย่างเกี่ยวกับ request ไว้ให้ handler ที่ตามมา

#### status_only

@@code@@

response ที่บอกเพียงความหมายของ status

#### streamed

@@code@@

คำตอบที่ body ถูกส่งไปตามที่สร้างขึ้น สิ่งที่ post เข้า
sender ของ `box` (`net.sender`) จะไปถึง client ตามลำดับ
ที่ post จนกว่าจะ `net.finish` หลังจากนั้น connection จะไปต่อที่
request ถัดไป ระหว่างนั้นไม่มี thread ใดรออยู่

    let box = net.mailbox(64 * 1024)
    let to = net.sender(&box)      // for whoever posts
    http.streamed(200, "text/plain", box)

`net.post` จะได้ false เมื่อ client ไปแล้ว และ client ที่ไม่
อ่านจะถูกจำกัดด้วย `write_time` client แบบ HTTP/1.0 จะได้ body
โดยไม่มี chunk และจบด้วยการสิ้นสุดของ connection มีเพียง `run` และ
`run_over` ที่ส่งคำตอบแบบนี้ได้ ส่วน `serve` จะตอบ 500

#### switch_protocols

@@code@@

คำตอบที่ส่งมอบ connection ให้ protocol อื่น โดยส่วน
หัวของมันคือ `response` ที่มี status 101 และ header ตามที่
protocol นั้นต้องการ และนับจากนั้น turn ทุกครั้งของ connection คือ
การเรียก `turn` พร้อม byte ที่มาถึงแล้วแต่ยังไม่ได้ใช้ และ
ที่ที่มันกำลังทำงาน เหมือน turn ของ `net.serve_turns` โดย `turn` จะนำ
สิ่งที่ใช้แล้วออกจาก byte เหล่านั้น การเรียกครั้งแรกเกิดบน thread เมื่อ
ส่วนหัวถูกส่งไปแล้ว มีเพียง `run` และ `run_over` ที่ส่งคำตอบแบบนี้ได้
ส่วน `serve` ซึ่งไม่มี loop จะตอบ 500

#### take_chunks

@@code@@

รับสิ่งที่ `buffer` มีตั้งแต่ `chunks.at` เป็นต้นไป คืนค่า 0 ถ้ายังต้องมี
byte มาอีก, 1 ถ้า body ครบแล้ว โดย `chunks.at` อยู่ถัดจากจุดจบ
ของมัน หรือคืน status ที่ต้องใช้ตอบถ้า body ผิดรูปแบบหรือยาวเกิน
`most`

#### take_stream

@@code@@

หยิบ mailbox ออกจากคำตอบของ `streamed` หรือ `events`: สำหรับ
server ของ HTTP version อื่น ซึ่งส่งสิ่งที่ถูก post ด้วยตัวเอง

#### take_trailers

@@code@@

เอา header หลัง body ออกจากคำตอบ: สำหรับ server ของ HTTP version อื่น
ซึ่งอ่านมันด้วย `trailer_fields` เมื่อ body จบแล้ว

#### talk

@@code@@

`begun` คือสิ่งที่อ่านจาก connection มาแล้ว

#### talk_on

@@code@@

turn หนึ่งของ `net.serve_turns` สำหรับ connection นั้น เหมือนที่ `run`
ให้

#### text

@@code@@

response ที่เป็นข้อความธรรมดาหนึ่งบรรทัด

#### told

@@code@@

ใส่ผลของ request ลงใน span ของมัน แล้วคืนผลนั้นกลับมา

#### trace_headers

@@code@@

header ที่พา trace ต่อไป (`trace.headers`) หรือไม่มีเลยถ้าไม่มี trace หรือถ้า
`headers` ซึ่งเป็นของโปรแกรม มีมันอยู่แล้ว

#### trailer_fields

@@code@@

สิ่งที่ถูกเพิ่มไว้จนถึงตอนนี้ สำหรับคำตอบที่ client ได้มา คือสิ่งที่ตามหลัง
body ของมัน เมื่ออ่าน body จนจบแล้ว

#### trailers

@@code@@

header หลัง body ของ `response` สิ่งที่เพิ่มลงไป (`add_trailer`) ก่อน body จบ
จะถูกส่ง: สำหรับคำตอบของ `streamed` จุดจบคือ `net.finish` ดังนั้นผู้ที่ post
body เอามันไปด้วยได้ และบอกตอนจบว่าผลเป็นอย่างไร

    let mut response = http.streamed(200, "text/plain", box)
    let after = http.trailers(&mut response)
    // later, in the task that posts
    http.add_trailer(&after, "checksum", &sum)
    net.finish(&to)

บน HTTP/1.1 body แบบนี้ถูกส่งเป็น chunk client และ proxy ของ HTTP/1.1
จำนวนมากทิ้ง header เหล่านี้ ส่วน HTTP/1.0, คำตอบของ `HEAD` และ status ที่
ไม่มี body ไม่มีที่ให้มัน

#### value

@@code@@

สิ่งที่ middleware ก่อน handler ตัวนี้เก็บไว้ภายใต้ `name`

#### write_response

@@code@@

byte ของ response โดย `keep` บอกว่า connection ยังเปิดต่อ
หรือไม่ และ `with_body` เป็น false สำหรับคำตอบของ request แบบ `HEAD`
คำตอบที่มี status 204 หรือ 304 จะถูกเขียนโดยไม่มี body

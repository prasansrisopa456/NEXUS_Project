<!-- source: 59db3fba7c271a75 -->
### ชนิดข้อมูล

#### Address

@@code@@

address และ port

#### Conn

@@code@@

connection หนึ่งเส้น ถูกปิดเมื่อเจ้าของจบการทำงาน

#### Listener

@@code@@

socket ที่รอรับ connection ถูกปิดเมื่อเจ้าของจบ
การทำงาน

#### Mailbox

@@code@@

ปลายของ mailbox ที่ connection ถืออยู่ ตัวที่ถูกทำลาย (drop) ไม่ว่าจะ
attach แล้วหรือไม่ จะถูกปิด และ post อะไรเข้าไปไม่ได้อีก

#### On

@@code@@

ที่ที่ turn ของ `serve_turns` ทำงาน

#### Sender

@@code@@

ปลายของ mailbox ที่ task ต่างๆ post เข้ามา `same` ให้เพิ่มอีกหนึ่งตัว

#### Turn

@@code@@

สิ่งที่ turn ของ `serve_turns` บอกเกี่ยวกับ connection ของมัน

#### Udp

@@code@@

socket สำหรับ packet ถูกปิดเมื่อเจ้าของจบการทำงาน

### ฟังก์ชัน

#### accept

@@code@@

connection ถัดไปที่เข้ามาหา listener โดย `wait` คือเวลาที่จะรอ
หน่วยเป็นนาโนวินาที ค่าต่ำกว่าศูนย์คือรอไม่มีกำหนด

#### also_wake

@@code@@

ผูก `box` เข้ากับ connection ซึ่งมี mailbox จาก `attach` อยู่แล้ว: การ post
เข้า `box` จะปลุก connection ด้วย ผู้เรียกเก็บ `box` ไว้เอง และ turn
หยิบของจากมันด้วย `take_from` มีไว้สำหรับ protocol ที่ส่งข้อความของ
หลาย mailbox บน connection เดียว อย่างที่ HTTP/2 ทำ
ได้ false ถ้า connection ไม่มี mailbox

#### attach

@@code@@

ให้ mailbox แก่ connection เพื่อให้การ post ปลุก connection ขึ้นมาทำ
turn connection ถือได้ตัวเดียว ตัวใหม่จะเข้ามาแทนที่ และตัวแรก
จะถูกปิด mailbox ถูกปิดไปพร้อมกับ connection ได้ false และ mailbox
ถูกปิด ถ้าไม่มี loop ของ `serve_turns` ให้บริการ connection นั้นอยู่

#### box_ended

@@code@@

`mail_ended` สำหรับ mailbox ที่ `also_wake` ผูกไว้กับ connection

#### busy_connections

@@code@@

จำนวน connection ของ `serve_turns` ที่มี thread อยู่ตอนนี้ ส่วนที่เหลือ
ของ `open_connections` รออยู่โดยไม่ใช้ thread

#### connect

@@code@@

connection ไปยัง `port` ของ `host` ซึ่งเป็นชื่อหรือ address ก็ได้ `wait` คือ
เวลาที่ให้กับ address แต่ละตัวของชื่อนั้น หน่วยเป็นนาโนวินาที ค่าต่ำกว่า
ศูนย์คือปล่อยให้ระบบกำหนดเอง ซึ่งอาจใช้เวลาหลายนาที

#### connect_local

@@code@@

connection ไปยังโปรแกรมที่ listen อยู่บนไฟล์ที่ `path`

#### drive

@@code@@

turn ของ connection เดียวที่โปรแกรมเปิดเอง บน task ที่เรียกมัน:
สำหรับ client ของ protocol ที่ส่งแทน task หลายตัวบน connection
เดียว อย่างที่ HTTP/2 ทำ `turn` ได้ connection กับ `kept` ทำสิ่งที่
ทำได้ตอนนี้ แล้วบอกว่าต่อไปเป็นอะไร เหมือน turn ของ `serve_turns`
บน `On.Thread` connection มี mailbox ได้ (`attach`, `also_wake`)
ซึ่งปลุกมันให้ได้ turn และตัวที่รอเขียนอยู่ก็ได้ turn เมื่อมีอะไรให้อ่านด้วย

จบเมื่อ turn บอก `Turn.Close` หรือหลัง turn แรกที่ทำงานเมื่อ task
ถูกขอให้หยุดแล้ว ตอนนั้น connection ถูกปิด แล้ว `kept` จบตามหลัง
เป็น false โดยไม่มี turn เลย ถ้าระบบไม่มีที่สำหรับสิ่งที่ต้องใช้ในการรอ

#### encrypted

@@code@@

บอกว่ามี layer อย่าง TLS อยู่บน connection หรือไม่ คือสิ่งที่อ่านจาก
connection และเขียนลงไปไม่ได้วิ่งไปตามรูปเดิม

#### end_writing

@@code@@

บอกว่าจะไม่เขียนอะไรอีก เพื่อให้อีกฝั่ง
อ่านเจอจุดสิ้นสุด สิ่งที่อีกฝั่งส่งมายังอ่านได้

#### error_of

@@code@@

error ที่ผลลัพธ์ต่ำกว่าศูนย์ของ `net.c` หรือของ layer บน connection
หมายถึง มีไว้สำหรับ module ที่วาง layer บน
connection

#### finish

@@code@@

บอกว่าจะไม่มีการ post อีก สิ่งที่รออยู่ยังคงถูกหยิบไป

#### inherited_listener

@@code@@

socket ที่โปรแกรมแม่เปิดไว้แล้วส่งต่อมา อย่างที่
systemd ทำกับ socket unit การเรียกแต่ละครั้งให้ตัวถัดไป
ในบรรดาที่ `LISTEN_FDS` นับ ตามลำดับ ถ้า `LISTEN_PID` ระบุ
process นี้; socket ที่ไม่ใช่ TCP socket ที่ listen อยู่ถูกข้าม
ไป และดูอย่างมาก 16 ตัว ได้ค่าว่างเมื่อให้ครบทุกตัว
แล้ว โปรแกรมแม่ถือ socket เหล่านั้นไว้ระหว่างที่โปรแกรมถูก restart:
ผู้ที่เชื่อมต่อเข้ามาในช่วงนั้นจะรออยู่ใน socket และไม่ถูกปฏิเสธ

#### inherited_on

@@code@@

เหมือน `inherited_listener` แต่ให้ตัวถัดไปในบรรดาที่ใช้พอร์ตนี้

#### is_passed

@@code@@

บอกว่ามีโปรแกรมอื่นถือ socket ของ listener นี้อยู่ด้วยหรือไม่ เช่นหลัง
`inherited_listener`

#### listen

@@code@@

listen บน `port` ของ address `host` ของเครื่องนี้ โดย
`127.0.0.1` คือเฉพาะเครื่องนี้ ส่วน host ที่ว่างคือทุก address
ที่เครื่องมี port 0 ให้ระบบเลือกให้ แล้วดูได้จาก `port`

#### listen_local

@@code@@

listen บนไฟล์ของเครื่องนี้ ไม่ใช่บนเครือข่าย (socket ชนิด
`AF_UNIX`) สำหรับโปรแกรมของผู้ใช้คนเดียวกัน: คนอื่นนอกจากผู้ดูแล
เครื่องต่อเข้ามาไม่ได้ socket ที่โปรแกรมซึ่งจบไปแล้วทิ้งไว้ที่ `path`
จะถูกแทนที่ ถ้าเป็นอย่างอื่น หรือมีโปรแกรมที่ listen อยู่ที่นั่น ถือเป็น
error ไฟล์จะถูกลบเมื่อ listener จบ path ยาวได้ไม่เกิน 103 byte
`port` ของ listener แบบนี้คือ 0 และ `peer` ของ connection ของมัน
ไม่มี host

#### listener_number

@@code@@

หมายเลข socket ของ listener สำหรับ module แบบนั้น

#### listener_of

@@code@@

listener สำหรับ TCP socket ที่ listen อยู่ ซึ่ง module หนึ่งได้มาด้วยวิธี
ของตัวเอง (`std/service`); socket ถูกปิดพร้อมกับ listener `passed`
บอกว่ามีโปรแกรมอื่นถือ socket นี้อยู่ด้วย และจะให้บริการผู้ที่เชื่อมต่อเข้ามา
หลังจากตัวนี้หยุดแล้ว

#### lookup

@@code@@

address ของชื่อหนึ่ง ตามที่ระบบค้นเจอ คือดูจาก file ของระบบก่อน
แล้วจึง DNS ถ้าให้ address มาจะได้ตัวมันเอง

#### mail_ended

@@code@@

บอกว่ามีการเรียก `finish` กับ mailbox ของ connection แล้ว และ
ทุกอย่างที่ post ไว้ถูกหยิบไปหมดแล้วหรือไม่

#### mailbox

@@code@@

mailbox ที่มี byte รอส่งอยู่ได้ไม่เกิน `most` byte
connection ของ `serve_turns` รับมันไปด้วย `attach` และ task ใดก็ post
เข้ามาได้ผ่าน `sender`

#### number

@@code@@

หมายเลขที่ระบบใช้รู้จัก connection มีไว้สำหรับ module ที่
วาง layer บน connection ในภาษา C อย่างที่ `std/crypto/tls` ทำ

#### open_connections

@@code@@

จำนวน connection ที่ `serve` หรือ `serve_turns` เปิดอยู่ตอนนี้

#### peer

@@code@@

address และ port ของอีกฝั่ง

#### port

@@code@@

port ที่ listener ใช้อยู่

#### post

@@code@@

ใส่ `message` ลง mailbox ให้ connection ของมันส่ง ไม่มีการ
รอ ได้ false ถ้าข้อความไม่ได้เข้าคิว คือ mailbox ถูกปิดหรือ
finish แล้ว หรือจะมี byte สะสมเกินที่ถือได้

#### post_shared

@@code@@

`post` สำหรับข้อความที่มีผู้รับจำนวนมาก สำเนาเดียวใช้กับทุกราย

#### post_within

@@code@@

`post` ที่รอให้มีที่ว่าง นานไม่เกิน `wait` นาโนวินาที หรือนานเท่าที่ต้องใช้
ถ้าเป็น 0 หรือน้อยกว่า: สำหรับ task ที่สร้างข้อความเร็วกว่าที่ client
ของมันอ่าน ได้ false ถ้า mailbox ถูกปิด เช่นเมื่อ client ไปแล้ว หรือถูก
finish แล้ว ถ้าไม่มีที่ว่างทันเวลา ถ้าข้อความยาวกว่าที่ mailbox ถือได้
หรือถ้า task ถูกขอให้หยุด

#### queued_requests

@@code@@

จำนวน request ที่รอ handler อยู่ในคิวของ server ของ
`std/net/http2`: มีเข้ามาพร้อมกันมากกว่าที่ `Limits.handlers` หรือ
processor รับไหว

#### quiet

@@code@@

บอกว่า connection ยังเปิดอยู่และอีกฝั่งไม่ได้ส่งอะไรที่
ยังไม่ได้อ่านมาเลยหรือไม่ คือลักษณะของ connection ที่เก็บไว้ใช้ภายหลังแล้ว
ยังใช้ได้อยู่ ฟังก์ชันนี้ไม่รอ

#### read_within

@@code@@

ทุกอย่างที่อ่านนับจากนี้ต้องเสร็จภายใน `length`
นาโนวินาที โดยนับการอ่านทุกครั้งรวมกัน การอ่านหลังจากนั้นจะ fail ด้วย
error ที่ `timed_out` เป็น true ค่า 0 หรือต่ำกว่าคือยกเลิกกำหนดเวลานี้
ค่าที่น้อยกว่าหนึ่งไมโครวินาทีถือว่าไม่มีเวลาเลย การอ่านจะหยิบสิ่งที่มีอยู่แล้ว
และไม่รอ จึงไม่ได้บอกว่า task ของมันถูกขอให้หยุด

#### receive

@@code@@

หยิบ packet ถัดไป โดยเพิ่ม byte ของมันลงใน `into` ไม่เกิน `most` byte
(ส่วนที่เหลือของ packet ที่ยาวกว่านั้นจะหายไป) แล้วบอกว่ามาจากที่ไหน
`wait` คือเวลาที่จะรอ หน่วยเป็นนาโนวินาที ค่าต่ำกว่าศูนย์
คือรอไม่มีกำหนด

#### same

@@code@@

sender อีกตัวหนึ่ง สำหรับอีก task หนึ่ง

#### send_to

@@code@@

ส่ง packet หนึ่งอันไปยัง `port` ของ `host` packet อาจสูญหายระหว่าง
ทาง และไม่มีอะไรบอกให้รู้

#### sender

@@code@@

sender ของ mailbox

#### serve

@@code@@

รับ connection ไปเรื่อยๆ จนกว่าจะมีการเรียก `stop` แต่ละ connection ได้
thread ของตัวเอง ซึ่งเรียก `handler` พร้อมส่ง connection ให้ และ
connection จะถูกปิดเมื่อการเรียกนั้นเลิกใช้มันแล้ว

เมื่อมี connection เปิดอยู่ `most` เส้น เส้นที่เกินมาจะถูกปิดทันที ซึ่งเป็นขีดจำกัด
ของ thread และหน่วยความจำที่ client บังคับให้ server ใช้ได้
connection ยังถูกนับจนกว่าจะถูกปิด ในขณะที่มีการเรียก `handler`
ทำงานอยู่ `most` ครั้ง แม้ connection ที่เปิดอยู่จะน้อยกว่านั้น เส้นถัดไป
จะต้องรอ

ทุก thread เป็นเจ้าของ `handler` (`bind(state, function)` หรือ
`bound(function)` ถ้าไม่มี state) และ state ของมันถูกอ่านอย่างเดียว
สิ่งที่ connection ต่างๆ แก้ไขร่วมกันต้องเป็น `sync.Mutex` หรือ
`sync.Atomic` ใน state นั้น การเรียก `handler` ที่ fail จะจบแบบเดียวกับที่
task จบ (`std/task`) คือ connection ของมันถูกปิด และ server ทำงาน
ต่อ ฟังก์ชันจะ return เมื่อมีการเรียก `stop` แล้ว และ
ทุก connection จบแล้ว

#### serve_turns

@@code@@

server สำหรับ connection ที่เงียบหรือช้าเป็นส่วนใหญ่
อย่าง connection ของ HTTP ในช่วงระหว่าง request คือ connection มี thread
เฉพาะตอนที่มีงานให้ทำ เวลาที่เหลือจะรออยู่ในชุดที่ระบบ
เฝ้าดู (`kqueue`, `epoll`) ดังนั้น connection ที่ว่างหนึ่งหมื่น
เส้นจึงใช้ socket หนึ่งหมื่นตัวและไม่ใช้ thread เลย

`turn` ถูกเรียกพร้อม connection, สิ่งที่ server เก็บไว้ให้
connection นั้น ซึ่ง `fresh` สร้างไว้ตอนที่ connection เข้ามา (byte ที่
อ่านมาแล้วแต่ยังไม่ได้ใช้ และสิ่งที่ยังต้องส่ง) และที่ที่มันกำลัง
ทำงาน มันทำสิ่งที่ทำได้ แล้วบอกว่าจะให้เกิดอะไรกับ
connection ต่อไป

turn บน `On.Loop` จะมาก่อน เมื่อมีข้อมูลเข้ามา
เมื่อมีที่ว่างให้เขียน เมื่อถึงเวลาที่กำหนดไว้ของ connection หรือ
เมื่อมีข้อความถูก post เข้า mailbox ของมัน (`attach`)
turn นี้ต้องไม่รอ turn ที่มาเพราะข้อความไม่มีอะไรให้อ่าน ดังนั้น turn
ของ connection ที่มี mailbox จึงอ่านภายในเวลาที่กำหนด (`read_within`) มันอ่านเท่าที่มีอยู่หรือเขียนเท่าที่รับได้ แล้ว
คืน `Turn.Thread` เมื่อมีงานต้องทำ ดังนั้น client ที่
ส่งหรืออ่านทีละนิดจึงไม่ใช้ thread เลย ส่วน turn บน
`On.Thread` ซึ่ง connection ใหม่ได้รับทันที อาจใช้เวลานาน
เท่าที่งานของมันต้องใช้ turn ที่รอ client ของมันจะถือ thread ไว้
จึงควรรอเพียงช่วงสั้นๆ แล้ว return

connection ที่รอด้วย `Turn.Wait` นานกว่า `idle`
นาโนวินาทีจะถูกปิด ค่า 0 หรือต่ำกว่าคือปล่อยให้รอไม่มีกำหนด turn
ที่มาเพราะข้อความจะเริ่มนับเวลาใหม่

connection ที่มี mailbox ต้องหยิบ mail ของมัน (`take_mail`) ในทุก
turn ก่อนจะรออ่าน และอาจทิ้งไว้ก่อนได้ในขณะที่มันยังมี
ข้อมูลของตัวเองที่ต้องเขียนอยู่ ข้อความที่ turn หนึ่งทิ้งไว้
จะปลุกมันอีกครั้งเมื่อมีข้อความอื่นถูก post เข้ามาเท่านั้น เมื่อมี
connection เปิดอยู่ `most` เส้น เส้นที่เกินมาจะถูกปิดทันที

mail ที่ส่งถึง connection จำนวนมากพร้อมกันจะถูกเขียนด้วยหลาย thread
turn บน `On.Loop` จึงอาจทำงานเคียงกันได้ เหมือน turn บน
thread และ thread จะว่างอีกครั้งเมื่อเขียนเสร็จ

ทุก thread เป็นเจ้าของ `turn` และ state ของมันถูกอ่านอย่างเดียว turn
ที่ fail หรือ `fresh` ที่ fail จะทำให้ connection ของมันถูกปิด โดยมีหนึ่งบรรทัดบน
stderr และ server ทำงานต่อ
ฟังก์ชันจะ return เมื่อมีการเรียก `stop` หรือเมื่อ task ที่ให้บริการอยู่ถูกขอให้
หยุด หลัง `stop` ผู้ที่เชื่อมต่อเข้ามาแล้วยังได้ turn ส่วนผู้ที่มาทีหลัง
จะถูกปฏิเสธ หรือรอโปรแกรมที่จะมาแทนตัวนี้
(`inherited_listener`, `std/service`) connection ที่รออ่านด้วย
`Turn.Wait` หรือ `Turn.WaitUntil` จะถูกปิด ส่วนเส้นที่อยู่ใน turn จะทำ turn จนจบ แล้ว
ถูกปิดเมื่อถึงคราวรอแบบนั้นครั้งถัดไป เส้นที่มีอะไรจะส่ง
ตลอดเวลาจึงไม่ทำให้ server ต้องค้างอยู่ ส่วนเส้นที่รอ
เขียนจะได้รับบริการจนครบเวลาของมัน และเส้นของ `Turn.WaitOrStop`
จะได้รับบริการจนกว่า turn ของมันจะปิดมัน

#### settling

@@code@@

บอกว่า layer บน connection ยังทำสิ่งที่ต้องทำ
ก่อนที่ byte จะผ่านได้ไม่เสร็จหรือไม่ เช่น handshake ของ TLS `serve_turns` ให้
connection ลักษณะนี้ทำ turn บน thread

#### stop

@@code@@

ทำให้ server ทุกตัวของโปรแกรม return ทั้ง `serve` และ `serve_turns`
เมื่อ connection ที่เปิดอยู่จบแล้ว (ดู `serve_turns` สำหรับเส้นที่รออยู่)
server ที่เริ่มก่อนที่ตัวสุดท้ายจะ return ก็จบด้วย และถ้ายังไม่มีตัวไหนรันอยู่
ตัวแรกที่เริ่มก็จบเช่นกัน หลังจากนั้นตัวถัดไปจะรันจนกว่าจะถูกสั่งหยุดเอง
ถ้าจะจบเพียงตัวเดียวจากหลายตัว ให้ใช้ `task.stop` บน group ของ task ของมัน

#### stopped

@@code@@

เป็น true ถ้าการรอจบลงเพราะ task ที่รออยู่ถูกขอให้
หยุด (`task.stop` หรือเวลาของ `task.stop_after`) การรอทุกแบบของ
module นี้จบลงในลักษณะนั้นใน task ที่ถูกขอให้หยุด โดยจบทันทีและเป็นเช่นนั้นตลอดหลังจากนั้น

#### stopping

@@code@@

บอกว่ามีการเรียก `stop` แล้วและ server ยัง return ไม่ครบทุกตัวหรือไม่: สำหรับ
turn ของ connection ที่มีงานต้องทำให้จบ
(`Turn.WaitOrStop`)

#### take_from

@@code@@

`take_mail` สำหรับ mailbox ที่ `also_wake` ผูกไว้กับ connection

#### take_mail

@@code@@

สิ่งที่ถูก post ให้ connection และยังไม่ถูกหยิบไป เรียงตาม
ลำดับที่ post ได้ค่าว่างถ้าไม่มี mailbox

#### timed_out

@@code@@

บอกว่า error นั้นหมายถึงเวลาที่กำหนดไว้สำหรับการอ่าน การเขียน หรือ
การเชื่อมต่อหมดลงหรือไม่

#### udp

@@code@@

socket สำหรับ packet บน `port` ของ address `host` ของ
เครื่องนี้ port 0 ให้ระบบเลือกให้ ซึ่งเพียงพอสำหรับ socket ที่
ถามแล้วรับคำตอบอย่างเดียว

#### udp_port

@@code@@

port ที่ socket ใช้อยู่

#### write_part

@@code@@

เขียนส่วนของ `bytes` ตั้งแต่ `from` เป็นต้นไป เท่าที่ connection รับได้ตอนนี้ หลังจาก
รอไม่เกิน `wait` นาโนวินาทีให้มันรับได้บ้าง แล้วบอกว่า
เขียนไปเท่าใด โดยได้ 0 ถ้าอีกฝั่งยังไม่มีที่ว่างให้ เมื่อ `wait`
เป็น 0 หรือต่ำกว่าจะไม่รอเลย ซึ่ง turn บน `On.Loop` ต้องไม่รอ
`write_within` ไม่มีผลกับฟังก์ชันนี้

#### write_within

@@code@@

แบบเดียวกันสำหรับการเขียน

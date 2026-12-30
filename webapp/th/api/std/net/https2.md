<!-- source: 24986ce19cd0f7f3 -->
### ฟังก์ชัน

#### client

@@code@@

client สำหรับ `http2.get`, `http2.fetch` และ `http2.open` ที่รับ
URL แบบ `https://` สำหรับ server ที่มี certificate ซึ่งระบบรู้จัก
ใน handshake มันเสนอทั้ง HTTP/2 และ HTTP/1.1; server ที่มีแค่แบบหลัง
ถูกถามด้วยแบบนั้นโดย `get` และ `fetch` โดยใช้ connection ใหม่ทุก
request ส่วน `open` ให้ error

URL แบบ `http://` ถูกถามด้วย HTTP/2 โดยไม่มี TLS เหมือนที่
`http2.client` ทำ

#### client_with

@@code@@

`client` ที่ใช้ค่าของตัวเอง ซึ่ง `tls.client` สร้าง: root ที่ระบบไม่รู้จัก
หรือ certificate ที่จะแสดงให้ server ดู protocol ที่ `config` มีอยู่
ก่อนถูกแทนที่

#### run

@@code@@

`http2.run` บน TLS โดยใช้ certificate และ key ของ `config` ซึ่ง
สร้างด้วย `tls.server` client ที่เสนอ `h2` ใน handshake (ALPN) ได้
คำตอบเป็น HTTP/2 ส่วนตัวที่เสนอ HTTP/1.1 หรือไม่บอกอะไรได้คำตอบเหมือนที่
`https.run` ตอบ; protocol ที่ `config` มีอยู่ก่อนถูกแทนที่
handshake ต้องเสร็จภายใน `each.head_time`

WebSocket ต้องใช้ HTTP/1.1 browser เปิด connection ของมันเองสำหรับ
`wss://` และเสนอแค่แบบนั้น server ตัวเดียวกันจึงใช้ได้ทั้งสองอย่าง

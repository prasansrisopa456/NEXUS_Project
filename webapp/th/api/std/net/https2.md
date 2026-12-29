<!-- source: ec3a1587c4b8b37f -->
### ฟังก์ชัน

#### run

@@code@@

`http2.run` บน TLS โดยใช้ certificate และ key ของ `config` ซึ่ง
สร้างด้วย `tls.server` client ที่เสนอ `h2` ใน handshake (ALPN) ได้
คำตอบเป็น HTTP/2 ส่วนตัวที่เสนอ HTTP/1.1 หรือไม่บอกอะไรได้คำตอบเหมือนที่
`https.run` ตอบ; protocol ที่ `config` มีอยู่ก่อนถูกแทนที่
handshake ต้องเสร็จภายใน `each.head_time`

WebSocket ต้องใช้ HTTP/1.1 browser เปิด connection ของมันเองสำหรับ
`wss://` และเสนอแค่แบบนั้น server ตัวเดียวกันจึงใช้ได้ทั้งสองอย่าง

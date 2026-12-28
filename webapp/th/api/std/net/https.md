<!-- source: 5a8e25f7a00dd6e6 -->
### ฟังก์ชัน

#### fetch

@@code@@

`fetch_with` สำหรับ server ที่มี certificate ซึ่งระบบรู้จัก

#### fetch_with

@@code@@

ส่ง request หนึ่งรายการไปยัง URL แบบ `https://` หรือ `http://` แล้วอ่าน
คำตอบ เหมือนที่ `http.fetch` ทำ certificate ของ server จะ
ถูกตรวจตามที่ `config` กำหนด ซึ่งสร้างด้วย `tls.client`

#### get

@@code@@

คำตอบของ `GET url`

#### run

@@code@@

`http.run` บน TLS โดยใช้ certificate และ key ของ `config` ซึ่ง
สร้างด้วย `tls.server` connection รอโดยไม่ใช้ thread เช่นเดียวกับภายใต้
`http.run` และ handshake ของมันต้องเสร็จภายใน `head_time`

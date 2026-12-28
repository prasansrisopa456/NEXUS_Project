<!-- source: 427c15f9639b9dbe -->
### ฟังก์ชัน

#### connect

@@code@@

`connect_with` สำหรับ server ที่มี certificate ซึ่งระบบรู้จัก

#### connect_with

@@code@@

เปิด WebSocket ไปยัง URL แบบ `wss://` หรือ `ws://` เหมือนที่
`websocket.connect` ทำ certificate ของ server ถูกตรวจตามที่
`config` ซึ่ง `tls.client` สร้างกำหนด: ต้องมาจาก root ที่
`config` ไว้ใจ และเป็นของ host ใน URL เวลา `wait` ของ
options ใช้กับ handshake ของ TLS ด้วย

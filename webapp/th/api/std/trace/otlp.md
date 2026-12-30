<!-- source: c20cd6a28eaa2bdd -->
### ฟังก์ชัน

#### encode

@@code@@

batch ในรูป JSON ที่ OTLP ต้องการที่ `/v1/traces` พร้อม header
`Content-Type: application/json` `service` คือชื่อที่ใช้แสดง span เหล่านี้

#### sender

@@code@@

สิ่งที่ `trace.open` รับ สำหรับ collector ที่ `url` เช่น
`http://127.0.0.1:4318`: แต่ละ batch ไปที่ `/v1/traces` ที่นั่น batch ที่
ส่งไม่ได้จะไม่ถูกส่งซ้ำ; มีหนึ่งบรรทัดบน stderr บอกไว้

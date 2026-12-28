<!-- source: d90f9f8b43e77ef9 -->
### ชนิดข้อมูล

#### Sponge

@@code@@

sponge โดย byte เข้าไปด้วย `absorb` และออกมาด้วย `squeeze`
นับตั้งแต่มีการขอ byte แรกออกมา

### ฟังก์ชัน

#### absorb

@@code@@

รับ `bytes` เข้าไป โปรแกรมจะหยุดถ้าเรียก `squeeze` ไปก่อนแล้ว

#### shake128

@@code@@

SHAKE128 สำหรับ absorb เข้าไปและ squeeze ออกมา

#### shake256

@@code@@

SHAKE256 สำหรับ absorb เข้าไปและ squeeze ออกมา

#### squeeze

@@code@@

output จำนวน `count` byte ถัดไป

#### squeeze_into

@@code@@

เติม output จำนวน `count` byte ถัดไปลงใน `into` การเรียกครั้งแรก
เป็นการปิด input

#### sum_256

@@code@@

ค่า hash แบบ SHA3-256 ของ `bytes` ขนาด 32 byte

#### sum_384

@@code@@

ค่า hash แบบ SHA3-384 ของ `bytes` ขนาด 48 byte

#### sum_512

@@code@@

ค่า hash แบบ SHA3-512 ของ `bytes` ขนาด 64 byte

#### sum_shake128

@@code@@

SHAKE128 ของ `bytes` จำนวน `count` byte

#### sum_shake256

@@code@@

SHAKE256 ของ `bytes` จำนวน `count` byte

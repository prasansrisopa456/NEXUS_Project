<!-- source: a67e315adb85be58 -->
### ค่าคงที่

#### SEED_SIZE

@@code@@

จำนวน byte ของ seed ซึ่งก็คือ private key

### ชนิดข้อมูล

#### Level

@@code@@

ชุดพารามิเตอร์ ได้แก่ ML-DSA-44, ML-DSA-65 หรือ ML-DSA-87

### ฟังก์ชัน

#### public_key

@@code@@

public key ของ seed ขนาด 32 byte ซึ่งก็คือ private key
ให้เก็บ seed ซึ่งได้จาก `rand.bytes(32)` ไว้ และแจก public key นี้ออกไป
โปรแกรมจะหยุดถ้า seed ไม่ได้มีขนาด 32 byte

#### public_key_size

@@code@@

จำนวน byte ของ public key

#### sign

@@code@@

signature ของ `message` ด้วย key ของ `seed` โดย `context` ให้
เว้นว่างไว้ เว้นแต่ protocol จะกำหนดเป็นอย่างอื่น และยาวได้ไม่เกิน 255 byte
`random` คือ 32 byte จาก `rand.bytes` ซึ่งทำให้ signature สองครั้ง
ของ message เดียวกันต่างกัน ส่วน byte ศูนย์ 32 ตัวจะให้ signature
แบบเดียวตายตัวที่ test เอามาเปรียบเทียบได้ โปรแกรมจะหยุดเมื่อ seed หรือ `random`
ไม่ได้มีขนาด 32 byte หรือ context ยาวเกินไป

#### signature_size

@@code@@

จำนวน byte ของ signature

#### verify

@@code@@

บอกว่า `signature` เป็นของ `message` ภายใต้ `public_key` หรือไม่
ด้วย context ที่ผู้ sign ให้ไว้ ซึ่งว่างเปล่าเว้นแต่ protocol จะกำหนด
เป็นอย่างอื่น สิ่งใดก็ตามที่ความยาวผิดไม่ใช่ signature

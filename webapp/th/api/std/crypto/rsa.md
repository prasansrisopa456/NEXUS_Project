<!-- source: 9d057b3d62378fdd -->
### ฟังก์ชัน

#### generate

@@code@@

key ใหม่ขนาด `size` bit ตั้งแต่ 2048 ถึง 8192

#### sign

@@code@@

signature ของ `message` มีจำนวน byte เท่ากับ modulus ของ key
key ที่ไม่ใช่ RSA หรือสั้นกว่า 2048 bit จะไม่ sign
อะไรเลย

#### verify

@@code@@

บอกว่า `signature` เป็นของ `message` หรือไม่ key ที่ไม่ใช่ RSA
หรือสั้นกว่า 2048 bit จะ verify อะไรไม่ผ่านเลย

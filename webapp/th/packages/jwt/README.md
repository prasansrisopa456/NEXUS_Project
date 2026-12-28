<!-- source: 55c9a25b12719aa3 -->
# jwt

JSON Web Tokens (RFC 7519) โดย `lib.nx` sign token ด้วย HMAC (HS256, HS384, HS512) หรือด้วย ML-DSA ซึ่งเป็น signature แบบ post-quantum (ML-DSA-44, ML-DSA-65, ML-DSA-87) และเขียนด้วย NEXUS บนไลบรารีมาตรฐานโดยไม่มี `unsafe` ส่วน `pk.nx` sign ด้วย RS256, ES256 และ EdDSA และอ่านชุดของ key (JWKS) มันใช้ `std/crypto/pkey` ซึ่งต้องมี OpenSSL 3.0 ขึ้นไป

package นี้อยู่ใน repository นี้จนกว่าจะมี repository ของตัวเอง โปรแกรมดึงมันด้วย:

@@code@@

คำสั่งนี้ใช้ tag ล่าสุดของ repository และเขียนลงใน `nexus.mod` กับ `nexus.sum` โปรแกรมที่อยู่ข้างสำเนาของ repository ระบุไดเรกทอรีใน `nexus.mod` แทนได้:

@@code@@

## Sign และ verify

`sign(claims, key, algorithm)` สร้าง token จาก JSON object ส่วน `verify(token, key, rules)` คืน claim กลับมาถ้า signature เป็นของ key นั้นและ token ผ่านกฎ มิฉะนั้นจะได้สาเหตุเป็น `jwt.Error`

@@code@@

@@code@@

## กฎ

`rules(algorithm, now)` ตรวจ signature, `exp` และ `nbf` สาม field ของผลลัพธ์ตั้งค่าได้

| Field | ความหมาย | ตอนแรก |
|---|---|---|
| `issuer` | `iss` ที่ token ต้องมี | ว่าง: ค่าใดก็ได้ |
| `audience` | `aud` ที่ token ต้องระบุ จะระบุเดี่ยวหรืออยู่ใน list ก็ได้ | ว่าง: ค่าใดก็ได้ |
| `leeway` | จำนวนวินาทีที่นาฬิกาสองฝั่งต่างกันได้ | 0 |

@@code@@

@@code@@

## ใช้ public key: ML-DSA

กับ HMAC ผู้ที่ verify ถือ key ที่ใช้ sign อยู่ จึง sign เองได้ด้วย กับ ML-DSA (FIPS 204) ผู้ sign เก็บ seed ขนาด 32 byte ไว้ ส่วนผู้ที่ verify ถือเพียง public key ของมัน ซึ่ง sign ไม่ได้ ยังไม่เป็นที่รู้ว่าคอมพิวเตอร์ควอนตัมจะทำลายมันได้ อย่างที่จะทำลาย RS256 และ ES256 ซึ่งเก่ากว่า ราคาที่ต้องจ่ายคือขนาด token หนึ่งมีความยาวประมาณ 3,300 ตัวอักษรเมื่อใช้ ML-DSA-44, 4,500 เมื่อใช้ ML-DSA-65 และ 6,300 เมื่อใช้ ML-DSA-87 ซึ่งเกินกว่าที่ server บางตัวรับได้ใน header เดียว

| `jwt.Algorithm` | `alg` ใน token | Public key ได้จาก |
|---|---|---|
| `MLDSA44` | `ML-DSA-44` | `mldsa.public_key(mldsa.Level.L44, &seed)` |
| `MLDSA65` | `ML-DSA-65` | `mldsa.public_key(mldsa.Level.L65, &seed)` |
| `MLDSA87` | `ML-DSA-87` | `mldsa.public_key(mldsa.Level.L87, &seed)` |

@@code@@

@@code@@

token สองใบของ claim ชุดเดียวกันจะต่างกัน เพราะ signature แต่ละครั้งใช้ byte สุ่มชุดใหม่ token ที่ OpenSSL 4.1 sign จะได้รับการยอมรับ และ OpenSSL 4.1 ก็ยอมรับ token เหล่านี้ การ sign ยังไม่ได้รับการตรวจทานว่าเวลาที่ใช้เปิดเผยอะไรเกี่ยวกับ seed บ้าง (ดู `std/crypto/mldsa` ในคู่มือของไลบรารีมาตรฐาน) ให้ sign บนเครื่องที่ไม่มีคนอื่นจับเวลาได้

## ใช้ public key: RS256, ES256, EdDSA

นี่คือแบบที่ผู้ให้บริการยืนยันตัวตนใช้กัน ให้ import `jwt/pk` ด้วย ชนิดของ key คืออัลกอริทึม key แบบ RSA (2048 bit ขึ้นไป โดย `pk.sign` และ `pk.verify` ปฏิเสธ key ที่สั้นกว่านั้นทั้งคู่) sign แบบ RS256, key แบบ P-256 sign แบบ ES256 และ key แบบ Ed25519 sign แบบ EdDSA `verify` รับ public key และปฏิเสธ token ที่ระบุอัลกอริทึมอื่น รวมถึง token ที่สร้างด้วย HMAC จากข้อความของ public key

ชุดของ key (JWKS) คือ JSON ที่ผู้ให้บริการใช้เผยแพร่ public key ของตน `parse_set` อ่านมันและตัด key ชนิดที่ package นี้ไม่ใช้ออก (key RSA ที่ต่ำกว่า 2048 bit ยังอยู่ในชุดและ verify อะไรไม่ผ่าน) ส่วน `verify_with_set` หยิบ key ที่ `kid` ของ token ระบุ หรือสำหรับ token ที่ไม่มี `kid` หยิบ key ตัวเดียวของอัลกอริทึมนั้น การดึงชุด key ด้วย `std/net/https` และการเก็บไว้ช่วงหนึ่งเป็นหน้าที่ของโปรแกรม

@@code@@

@@code@@

## สิ่งที่ปฏิเสธ และเหตุผล

- **token ที่ระบุอัลกอริทึมต่างจากกฎ** รวมถึง `none` ผู้ที่ verify เป็นผู้ตัดสินอัลกอริทึม ถ้า token เลือกได้เอง มันจะเลือกตัวที่อ่อนที่สุด
- **token ที่ signature ไม่ใช่ของ key นั้น** การเปรียบเทียบใช้เวลาเท่ากันไม่ว่าสองค่าจะต่างกันตรงไหน ไม่มีการอ่านส่วนใดของ claim ก่อนการเปรียบเทียบนี้
- **token ที่มี header `crit`** ซึ่งเป็นรายการสิ่งที่ผู้อ่านต้องเข้าใจ โค้ดนี้ไม่เข้าใจสักอย่าง
- **claim ที่ไม่ใช่ JSON object และ `exp` หรือ `nbf` ที่ไม่ใช่ตัวเลข**
- **key ว่าง หรือสำหรับ ML-DSA คือ key ที่ความยาวไม่เท่าความยาวของ public key**: `verify` ให้ `Error.Key` ส่วน `sign` หยุดโปรแกรมเมื่อ key ว่าง หรือ seed ไม่ได้มีขนาด 32 byte

บอก client แค่ว่า token ของเขาถูกปฏิเสธ `describe(error)` มีไว้สำหรับ log

## สิ่งที่ไม่ได้ทำ

- อัลกอริทึมอื่นของ RFC 7518 ได้แก่ RS384, RS512, PS256 ถึง PS512, ES384, ES512
- token แบบเข้ารหัส (JWE)
- การเพิกถอน token ก่อนหมดอายุ server ที่ต้องการสิ่งนี้ต้องเก็บรายการ token ที่ไม่รับแล้ว หรือ sign token ที่มีอายุเป็นหลักนาที
- การเลือก key ของ HMAC หรือ ML-DSA ตาม header `kid` โดย `jwt.key_id` อ่านค่านั้นได้ ส่วนชุด key ของ `jwt/pk` เลือกตามค่านั้นจริง
- การดึงชุด key และเก็บไว้

ใน server `bearer` ของ `std/net/http/middleware` จะดึง token จาก header `Authorization` แล้วส่งให้ฟังก์ชันของคุณ ซึ่งเรียก `verify` ต่อ `examples/service` คือ service เต็มตัวที่เขียนด้วยวิธีนั้น

## Test

รัน `nexus test lib_test.nx` และ `nexus test pk_test.nx` ในไดเรกทอรีนี้ token แบบ RS256, ES256 และ EdDSA รวมถึงชุด key ของมัน สร้างด้วย OpenSSL token ที่มัน verify นั้นสร้างโดยโค้ดอื่น ได้แก่ตัวอย่างของ RFC 7515, token ที่ jwt.io แสดง, token ที่ sign ด้วย `hmac` ของ Python และ token ที่ sign ด้วย ML-DSA โดย OpenSSL 4.1

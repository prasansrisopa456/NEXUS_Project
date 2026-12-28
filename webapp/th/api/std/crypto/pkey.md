<!-- source: 003a6347c41d387e -->
### ชนิดข้อมูล

#### Certificate

@@code@@

certificate (X.509)

#### Error

@@code@@

สาเหตุที่สร้างหรืออ่าน key, signature หรือ certificate ไม่ได้

#### Kind

@@code@@

ชนิดของ key

#### PrivateKey

@@code@@

private key ซึ่งใช้ sign

#### PublicKey

@@code@@

public key ซึ่งใช้ verify

### ฟังก์ชัน

#### bits

@@code@@

ขนาดของ key เป็นจำนวน bit โดย key RSA ที่เหมาะจะใช้งาน
ต้องมีขนาด 2048 ขึ้นไป

#### bytes

@@code@@

32 byte ของ key Ed25519 ถ้าเป็น key ชนิดอื่นจะว่าง

#### certificate

@@code@@

certificate ตัวแรกในข้อความ PEM

#### certificate_key

@@code@@

public key ที่ certificate ออกให้

#### ed25519_private

@@code@@

private key แบบ Ed25519 จาก 32 byte ที่ประกอบเป็น key ซึ่งต้อง
เป็นค่าสุ่มและเก็บเป็นความลับ

#### ed25519_public

@@code@@

public key แบบ Ed25519 จาก 32 byte ของมัน

#### exponent

@@code@@

exponent ของ key RSA ถ้าเป็น key ชนิดอื่นจะว่าง

#### from_fixed

@@code@@

ลายเซ็น ECDSA ของ P-256 ขนาด 64 bytes ตามที่ `to_fixed` ให้และตามที่ token ใช้ ถูกแปลงกลับเป็น DER

#### generate_ed25519

@@code@@

key Ed25519 ใหม่

#### generate_p256

@@code@@

key ใหม่แบบ P-256

#### generate_rsa

@@code@@

key RSA ใหม่ขนาด `size` bit ตั้งแต่ 2048 ถึง 8192 ใช้เวลาครู่หนึ่ง

#### is_for

@@code@@

บอกว่า certificate เป็นของชื่อหรือที่อยู่นี้หรือไม่ ไม่ได้บอกอะไร
เกี่ยวกับผู้ที่ sign มัน ซึ่ง `std/crypto/tls` เป็นผู้ตรวจบน connection

#### issuer

@@code@@

ผู้ที่ sign certificate

#### kind

@@code@@

#### modulus

@@code@@

modulus ของ key RSA ถ้าเป็น key ชนิดอื่นจะว่าง

#### not_after

@@code@@

วินาทีสุดท้ายที่ยังใช้ได้

#### not_before

@@code@@

วินาทีแรกที่ใช้ได้ นับจากปี 1970

#### p256_public

@@code@@

public key แบบ P-256 จากพิกัดของจุดของมัน พิกัดละ 32 byte

#### private_bits

@@code@@

ขนาดของ private key เป็นจำนวน bit แบบเดียวกับที่ `bits` บอกของ public key

#### private_key

@@code@@

private key ในข้อความ PEM ซึ่งไม่มี password

#### private_kind

@@code@@

#### private_pem

@@code@@

private key ในรูป PEM (PKCS #8) แบบไม่มี password ใครก็ตามที่อ่านได้
จะ sign ในฐานะเจ้าของได้

#### public_key

@@code@@

public key ในข้อความ PEM ซึ่งเป็น `PUBLIC KEY` หรือ public key ของ
`CERTIFICATE`

#### public_of

@@code@@

ครึ่งที่เป็น public ของ private key

#### public_pem

@@code@@

public key ในรูป PEM

#### rsa_public

@@code@@

public key แบบ RSA จาก modulus และ exponent ของมัน byte ของแต่ละค่า
เรียงจากหลักใหญ่ที่สุดก่อน

#### sign

@@code@@

signature ของ `message` โดย RSA ใช้แบบ PKCS #1 1.5 กับ SHA-256
P-256 ใช้ ECDSA กับ SHA-256 ในรูป DER ส่วน Ed25519 ใช้แบบของมันเอง

#### subject

@@code@@

certificate เป็นของใคร เช่น `CN=localhost`

#### to_fixed

@@code@@

เปลี่ยน signature แบบ ECDSA ของ P-256 จากรูป DER ให้เป็นตัวเลขสองตัว
ตัวละ 32 byte ต่อกัน ซึ่งเป็นรูปแบบที่ token ใช้

#### verify

@@code@@

บอกว่า `signature` เป็นของ `message` ภายใต้ key นี้หรือไม่
ในรูปแบบที่ `sign` เขียนออกมา

#### x

@@code@@

พิกัดแรกของจุดของ key P-256 ถ้าเป็น key ชนิดอื่นจะว่าง

#### y

@@code@@

พิกัดที่สอง

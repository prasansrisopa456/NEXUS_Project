<!-- source: b034038bac2a49b7 -->
# ไลบรารีมาตรฐาน

`std` มาพร้อมกับ compiler โปรแกรม import module ด้วย path ของมัน และไม่ต้องมีทั้ง `require` และ `nexus.mod`:

@@code@@

@@code@@

compiler หาไลบรารีใน directory ที่ `NEXUS_STD` ระบุ ถ้าไม่ได้ระบุก็หาใน `std` หรือ `lib/nexus/std` ที่อยู่ข้างตัว compiler หรือเหนือขึ้นไป ส่วนสุดท้ายของ path คือชื่อที่ module ใช้ในโปรแกรม เช่น `hex.encode`, `sha256.sum`

มีห้าข้อที่เป็นจริงกับไลบรารีนี้:

- **ข้อมูลแบบ byte คือ `String`** `String` เก็บ byte อะไรก็ได้ เหมือน string ใน Go; ข้อความเป็น UTF-8 ตามข้อตกลง `string_byte` อ่านหนึ่ง byte และ `string_push` เพิ่มหนึ่ง byte
- **สิ่งที่ fail ได้จะคืน `Option` หรือ `Result`** และ `?` ส่งความผิดพลาดต่อขึ้นไป ไม่มีอะไรในนี้ทำให้โปรแกรมหยุดเพราะ input ที่ไม่ดีจากภายนอก function จะหยุดโปรแกรมเฉพาะเมื่อผู้เรียกทำผิดเท่านั้น และ comment ของ function นั้นบอกไว้
- **`unsafe` มีเฉพาะจุดที่ module ต่อกับ C**: `fs`, `os`, `time`, `net`, `net/http2`, `compress/gzip`, `crypto/rand`, `crypto/tls`, `crypto/pkey`, `inspect`, `trace`, `service`, `task` และ `sync` ในจำนวนนี้มีสองตัวที่มีมากกว่านั้น: `sync` เป็นจุดที่ lock ซึ่งถืออยู่คือสิ่งที่ทำให้การยืมแบบ `&mut` ถูกต้อง และ `task` ส่งงานของมัน รวมถึง element ของ list ใน `each` ไปให้ thread อื่นด้วย address ส่วน `database/sql`, `net/http` และ middleware ของมัน, `net/websocket` และ `net/pubsub` ใช้ `unsafe` เพื่อเรียก task runtime เท่านั้น: เพื่อรายงานหรือส่งต่อความผิดพลาด และเพื่อจำกัดเวลาของ handler ที่เหลือทั้งหมดเป็น NEXUS ที่ compiler ตรวจ
- **มีแค่ TLS, public key, gzip และ HTTP/2 ที่ต้องใช้ library ของระบบ** สองอย่างแรกต้องใช้ OpenSSL 3.0 ขึ้นไป พร้อม header และ `pkg-config`: โปรแกรมที่ไม่ได้ import ทั้ง `crypto/tls`, `crypto/pkey` และสิ่งที่สร้างบนสองตัวนี้ (`net/https`, `net/https2`, `rsa`, `ecdsa`, `ed25519`, `x509`, `database/mysql`, `database/redis`, `aws`) จะถูก build โดยไม่ใช้ OpenSSL ส่วน `compress/gzip` และ `net/http/compress` ต้องใช้ zlib พร้อม header ของมัน (`zlib1g-dev` บน Debian) และ `net/http2` กับ `net/https2` ต้องใช้ nghttp2 พร้อม header และ `pkg-config` (`libnghttp2-dev`)
- **สิ่งที่ถือของของระบบอยู่จะคืนให้เอง** file, connection และ listener ถูกปิดเมื่อเจ้าของจบ ในทุกทางที่ออกจาก function นี่คือ trait `Drop` ของภาษา ซึ่งโปรแกรมใช้กับชนิดข้อมูลของตัวเองได้ (ดู `docs/20-v0.1-scope.md`)

ตัวอย่างทุกตัวในหน้านี้ที่มีผลลัพธ์อยู่ข้างใต้ ถูกรันโดยชุด test `nexus doc std/<file>.nx` พิมพ์ชื่อ public ทุกชื่อของ module พร้อม comment

| Module | สำหรับ |
|---|---|
| [`std/encoding/hex`](#stdencodinghex) | byte ในรูปเลขฐาน 16 |
| [`std/encoding/base64`](#stdencodingbase64) | byte ในรูปฐาน 64 ทั้งแบบมาตรฐานและแบบสำหรับ URL |
| [`std/encoding/json`](#stdencodingjson) | ข้อความและค่าของ JSON |
| [`std/collections/map`](#stdcollectionsmap) | hash map |
| [`std/compress/gzip`](#stdcompressgzip) | gzip ด้วย zlib ของระบบ |
| [`std/crypto/sha256`](#stdcryptosha256-sha512-sha1) | SHA-256 |
| [`std/crypto/sha512`](#stdcryptosha256-sha512-sha1) | SHA-512 และ SHA-384 |
| [`std/crypto/sha1`](#stdcryptosha256-sha512-sha1) | SHA-1 สำหรับ protocol เก่าเท่านั้น |
| [`std/crypto/sha3`](#stdcryptosha3) | SHA-3 และ SHAKE |
| [`std/crypto/hmac`](#stdcryptohmac) | ค่า sum ที่ใช้ key และการเปรียบเทียบค่าเหล่านั้น |
| [`std/crypto/pbkdf2`](#stdcryptopbkdf2) | key จาก password สำหรับเก็บ password |
| [`std/crypto/mldsa`](#stdcryptomldsa) | ML-DSA ซึ่งเป็น signature แบบ post-quantum |
| [`std/crypto/rand`](#stdcryptorand) | byte สุ่มสำหรับทำ key |
| [`std/crypto/tls`](#stdcryptotls) | TLS 1.2 และ 1.3 บน connection ทั้งฝั่ง client และ server |
| [`std/crypto/pkey`](#stdcryptopkey-rsa-ecdsa-ed25519-x509), `rsa`, `ecdsa`, `ed25519`, `x509` | key, signature และ certificate |
| [`std/io`](#stdio) | `Reader` และ `Writer` |
| [`std/fs`](#stdfs) | file และ directory |
| [`std/os`](#stdos) | argument, environment, file `.env`, การออกจากโปรแกรม (exit) |
| [`std/time`](#stdtime) | นาฬิกา ช่วงเวลา และวันที่ในรูปข้อความ |
| [`std/log`](#stdlog) | บรรทัด log แบบข้อความหรือ JSON |
| [`std/sync`](#stdsync) | mutex ที่เป็นเจ้าของสิ่งที่มันป้องกัน, ตัวเลข atomic, channel |
| [`std/task`](#stdtask) | task ที่ทำงานไปพร้อมกัน ซึ่งมี group เป็นเจ้าของและคอยรอพวกมัน |
| [`std/inspect`](#stdinspect) | การมองเข้าไปในโปรแกรมที่กำลังรัน: task ของมัน และแต่ละตัวรออะไร |
| [`std/trace`](#stdtrace) | ตาม request หนึ่งตัวผ่าน task ของมัน และต่อไปยังโปรแกรมอื่น |
| [`std/trace/otlp`](#stdtraceotlp) | ส่งสิ่งนั้นไปยังตัวรวบรวม trace: Jaeger, Tempo, OpenTelemetry |
| [`std/service`](#stdservice) | โปรแกรมที่จบเมื่อระบบสั่ง และส่งต่อหน้าที่ให้ version ใหม่โดยไม่มี request หลุด |
| [`std/database/sql`](#stddatabasesql) | statement, parameter, แถว และ transaction สำหรับฐานข้อมูล SQL ทุกตัว |
| [`std/database/mysql`](#stddatabasemysql) | MySQL: มี TLS, pool และ prepared statement |
| [`std/database/redis`](#stddatabaseredis) | Redis และ Valkey: key, hash, list, set, ข้อความ, pool |
| [`std/aws`](#stdaws) และ `aws/s3`, `sqs`, `sns`, `ses`, `dynamodb`, `secretsmanager`, `ssm`, `lambda` | Amazon Web Services |
| [`std/net`](#stdnet) | TCP, UDP และ address ของชื่อ |
| [`std/net/http`](#stdnethttp) | server HTTP/1.1, router และ client |
| [`std/net/https`](#stdnethttps) | server และ client ตัวนั้นบน TLS |
| [`std/net/http2`](#stdnethttp2) | handler ชุดเดียวกันบน HTTP/2 และ HTTP/1.1 พอร์ตเดียวกัน และ client |
| [`std/net/https2`](#stdnethttps2) | server และ client ตัวนั้นบน TLS สำหรับ browser และเว็บ |
| [`std/net/websocket`](#stdnetwebsocket-stdnetwss) | WebSocket บน server ตัวนั้น และ client |
| [`std/net/wss`](#stdnetwebsocket-stdnetwss) | client ของ WebSocket บน TLS |
| [`std/net/pubsub`](#stdnetpubsub) | ห้องตามชื่อ ส่งหนึ่งข้อความถึงหลายคน |
| [`std/net/http/middleware`](#stdnethttpmiddleware) | request id, access log, CORS, security header, token และ rate limit |
| [`std/net/http/compress`](#stdnethttpcompress) | คำตอบที่ส่งด้วย gzip |

## error หลายชนิด

แต่ละ module บอกว่าอะไรผิดพลาดด้วยชนิดของตัวเอง: `io.Error`, `json.Error`, `sql.Error` และอื่น ๆ function ที่เจอหลายชนิดคืน `enum` ของตัวเองซึ่งมีหนึ่ง variant ต่อหนึ่งชนิด และ `?` ห่อ error ที่ส่งต่อไว้ใน variant ที่ถือชนิดนั้น ไม่มีชนิด error เดียวที่ครอบทุกชนิด

@@code@@

@@code@@

## `std/encoding/hex`

`encode(bytes) -> String` เขียนเลขตัวพิมพ์เล็กสองหลักต่อหนึ่ง byte `decode(text) -> Option<String>` รับเลขได้ทั้งตัวพิมพ์เล็กและพิมพ์ใหญ่ และไม่คืนค่าอะไรเมื่อความยาวเป็นเลขคี่หรือมีอักขระที่ไม่ใช่เลข

@@code@@

@@code@@

## `std/encoding/base64`

RFC 4648 `encode` และ `decode` ใช้ alphabet มาตรฐานโดยมี `=` เป็นตัวเติมเต็ม `encode_url` และ `decode_url` ใช้ `-` กับ `_` และไม่มีตัวเติมเต็ม ซึ่งเป็นแบบที่ token และ URL ใช้ การ decode เป็นแบบเข้มงวด: ข้อความที่มีช่องว่าง มีการจบบรรทัด ขาดตัวเติมเต็ม หรือมี bit เหลือ จะถูกปฏิเสธ ดังนั้นข้อความสองข้อความที่ต่างกันไม่มีวัน decode ออกมาเป็น byte ชุดเดียวกัน

@@code@@

@@code@@

## `std/encoding/json`

RFC 8259 `parse(text) -> Result<Value, Error>` อ่านเอกสารทั้งชุดหนึ่งชุด; `write(value) -> String` เขียนกลับออกมาโดยไม่มีช่องว่าง `Value` เป็น `Null`, `Bool`, `Number` (เป็น `f64`), `Text`, `Array` หรือ `Object` และโปรแกรมแยกค่าออกมาด้วย `match`

สำหรับ object มีทางที่สั้นกว่า: `at(value, name)` ให้ member ในที่ที่มันอยู่, `text_at`, `number_at` และ `int_at` ให้สำเนาของ member ชนิดนั้น ส่วน `object()`, `set(value, name, member)` และ `text(str)` ใช้สร้าง

@@code@@

@@code@@

ขีดจำกัด: array และ object ซ้อนกันได้ 200 ชั้น และไม่จำกัดความยาวของข้อความ ผู้เรียกที่อ่านจาก network ต้องกำหนดเอง จำนวนเต็มแม่นตรงได้ถึง 2^53 member เรียงตามลำดับที่อ่านเข้ามา และชื่อที่ปรากฏสองครั้งจะเก็บค่าสุดท้าย ยังไม่มีวิธีเติมค่าใน struct จาก JSON ตามชื่อ field

## `std/collections/map`

hash map จาก key ชนิดใดก็ได้ไปยังค่าชนิดใดก็ได้: `new`, `insert` (ซึ่งคืนค่าเดิมที่อยู่ตรงนั้น), `get` และ `get_mut` (การยืมค่า ซึ่งอาจไม่มี), `contains`, `remove`, `len` entry ทั้งหมดอยู่ใน `entries` ตามลำดับที่เพิ่มเข้ามา จนกว่าจะมี `remove` ซึ่งย้าย entry ตัวสุดท้ายมาแทนที่ตัวที่เอาออก

@@code@@

@@code@@

## `std/compress/gzip`

gzip (RFC 1952) ผ่าน zlib ของระบบ `compress(bytes, level)` ให้สิ่งที่ `gunzip` อ่านได้; `level` มีตั้งแต่ 1 ซึ่งเร็วที่สุด ถึง 9 ซึ่งสั้นที่สุด และ `gzip.LEVEL` คือ 6 เท่ากับคำสั่ง `gzip` ส่วน `decompress(bytes, most)` ให้ byte กลับมา หรือให้ `Refusal` ซึ่ง `reason` แปลงเป็นข้อความ: `TooLong`, `Truncated`, `Corrupt` หรือ `Trailing`

@@code@@

@@code@@

ขีดจำกัดไม่มีค่าเริ่มต้น เพราะ gzip ไม่กี่ byte อาจแทนข้อมูลได้มากกว่าเป็นพันเท่า: ผู้ที่รับข้อมูลจากภายนอกเป็นคนบอกว่าเท่าไรคือมากเกินไป และการคลายหยุดที่ขีดจำกัดนั้น ข้อมูลบีบอัดหลายชิ้นที่ต่อกัน อย่างที่ `cat a.gz b.gz` สร้าง ถูกอ่านเป็นชิ้นเดียวภายใต้ขีดจำกัดเดียว สิ่งอื่นหลังจุดจบถูกปฏิเสธ และข้อมูลที่ถูกปฏิเสธจะไม่ถูกส่งออกมาเลย input ทั้งหมดและผลลัพธ์ทั้งหมดอยู่ในหน่วยความจำ: ไม่มีการอ่านทีละส่วน

## `std/crypto/sha256`, `sha512`, `sha1`

ทั้งสามมีรูปแบบเดียวกัน `sum(bytes)` ให้ค่า sum ของ byte ที่มีครบแล้ว สำหรับ byte ที่เข้ามาเป็นส่วน ๆ `new()` เริ่มการคำนวณ sum, `write(hasher, bytes)` รับส่วนหนึ่งเข้าไป และ `finish(hasher)` ให้ค่า sum ค่า sum คือ byte: 32 สำหรับ SHA-256, 64 สำหรับ SHA-512, 48 สำหรับ SHA-384 (`sha512.sum_384`, `sha512.new_384`), 20 สำหรับ SHA-1

@@code@@

@@code@@

SHA-1 ถูกเจาะแล้วในเรื่องการใช้แยกเอกสารสองฉบับออกจากกัน ที่มีไว้ในนี้ก็เพื่อ protocol ที่ระบุให้ใช้มัน ทั้งสามตัวไม่ใช่วิธีเก็บ password: การเก็บ password ต้องใช้ function ที่ช้าและสร้างมาเพื่องานนั้น ซึ่งก็คือ [`std/crypto/pbkdf2`](#stdcryptopbkdf2) ส่วน bcrypt และ argon2 ไม่มีในนี้

## `std/crypto/sha3`

SHA-3 ตาม FIPS 202 `sum_256(bytes)`, `sum_384` และ `sum_512` ให้ค่า sum ขนาด 32, 48 และ 64 byte SHAKE ให้ byte จำนวนเท่าที่ขอ: `sum_shake128(bytes, count)` และ `sum_shake256(bytes, count)` สำหรับ input หรือ output ที่เป็นส่วน ๆ `shake128()` หรือ `shake256()` เริ่ม sponge ขึ้นมา, `absorb(sponge, bytes)` รับส่วนหนึ่งเข้าไป และ `squeeze(sponge, count)` ให้ byte ถัดไป; หลังจาก `squeeze` ครั้งแรกแล้วจะรับอะไรเข้าไปอีกไม่ได้ และถ้าพยายามทำ โปรแกรมจะหยุด

@@code@@

@@code@@

## `std/crypto/hmac`

`sum_sha256(key, message)`, `sum_sha384`, `sum_sha512` และ `sum_sha1` ให้ค่า sum ที่มีแต่คนที่มี key เท่านั้นที่สร้างได้ `equal(a, b)` เปรียบเทียบค่า sum สองค่าโดยใช้เวลาที่ไม่ขึ้นกับว่าต่างกันตรงไหน: เมื่อค่าใดค่าหนึ่งมาจาก client ให้ใช้ตัวนี้ ไม่ใช่ `string_eq`

@@code@@

@@code@@

## `std/crypto/pbkdf2`

`sha256(password, salt, rounds, length)` สร้าง key จาก password ด้วย PBKDF2 และ HMAC-SHA-256 (RFC 8018) มันช้าโดยตั้งใจ: server เก็บ salt, จำนวนรอบ และ key ไม่เคยเก็บ password และคนที่อ่าน key ที่เก็บไว้ได้ก็ต้องทำงานเท่ากันนี้ต่อการเดาทุกครั้ง 600,000 รอบ ซึ่งเป็นจำนวนที่ OWASP ระบุสำหรับ function นี้ ใช้เวลาประมาณ 0.2 วินาทีบน Apple M4 Max

@@code@@

@@code@@

salt คือ byte สุ่ม 16 byte ขึ้นไป และใช้ค่าใหม่สำหรับแต่ละ password เพื่อให้ผู้ใช้สองคนที่ใช้ password เดียวกันได้ key ต่างกัน `examples/service/store.nx` เก็บ password ด้วยวิธีนี้

## `std/crypto/mldsa`

ML-DSA ตาม FIPS 204: signature ที่ยังไม่มีใครรู้ว่า quantum computer จะทำลายได้ มีสามขนาดคือ `Level.L44`, `Level.L65` และ `Level.L87` private key คือ seed ขนาด 32 byte จาก `rand.bytes(32)` `public_key(level, seed)` ให้ key สำหรับแจกออกไป, `sign(level, seed, message, context, random)` ให้ signature และ `verify(level, public_key, message, context, signature)` บอกว่าเป็น signature ที่ถูกต้องหรือไม่ `context` เป็นค่าว่าง เว้นแต่ protocol จะกำหนดเป็นอย่างอื่น `random` คือ 32 byte จาก `rand.bytes`; ถ้าใช้ byte ศูนย์ 32 ตัวจะได้ signature ค่าเดียวที่ test นำมาเปรียบเทียบได้

| | Public key | Signature |
|---|---|---|
| `Level.L44` | 1312 byte | 2420 byte |
| `Level.L65` | 1952 byte | 3309 byte |
| `Level.L87` | 2592 byte | 4627 byte |

@@code@@

@@code@@

key และ signature ตรงกับที่ OpenSSL สร้างจาก seed เดียวกันทุก byte และแต่ละฝั่ง verify สิ่งที่อีกฝั่ง sign ได้ **การ sign ยังไม่ได้รับการทบทวนว่าเวลาที่มันใช้บอกอะไรเกี่ยวกับ seed บ้าง**: ไม่มีอะไรในภาษาที่สัญญาว่า compiler จะคงการเปรียบเทียบไว้โดยไม่มี branch ส่วน `verify` ทำงานกับค่า public เท่านั้นและไม่มีข้อจำกัดนี้ ให้ sign ในที่ที่คนซึ่งวัดเวลาได้เป็นคนที่เชื่อถือได้

## `std/crypto/rand`

`bytes(count)` ให้ byte สุ่มจากระบบปฏิบัติการ สำหรับ key, token และ salt `below(n)` ให้จำนวนเต็มตั้งแต่ 0 ขึ้นไปแต่ไม่ถึง `n` ไม่มี seed ถ้าระบบให้ byte สุ่มไม่ได้ โปรแกรมจะหยุด

@@code@@

@@code@@

## `std/crypto/tls`

TLS 1.2 และ 1.3 สำหรับ connection ของ `std/net` โดยใช้ OpenSSL `Conn` ยังคงเป็นอย่างเดิม: อ่านและเขียนเหมือนเดิม byte ข้าม network ไปแบบเข้ารหัส และปิดเมื่อเจ้าของจบ

client ตรวจ certificate ของ server และตรวจว่าเป็น certificate สำหรับชื่อที่ขอไป `client()` เชื่อ root ของระบบ; `add_root(&mut config, &pem)` ให้เชื่อ root ในข้อความ PEM เพิ่มด้วย `use_certificate(&mut config, &chain, &key)` ใช้แสดง certificate ต่อ server ที่ขอดู

    let settings = tls.client()
    let mut conn = tls.dial(&string_from("example.com"), 443, &settings, 10 * time.SECOND)?
    print(&tls.version(&conn))

`connect(&mut conn, &name, &config, wait)` เริ่ม TLS บน connection ที่เปิดอยู่แล้ว อย่างที่ทำกันใน protocol ซึ่งเริ่มคุยแบบไม่เข้ารหัสก่อนแล้วจึงขอใช้ TLS server สร้างการตั้งค่าครั้งเดียวด้วย `server(&chain, &key)` แล้วเรียก `accept(&mut conn, &config)` สำหรับแต่ละ connection; handshake จะเกิดขึ้นในการอ่านและเขียนที่ตามมา `protocols(&mut config, &names)` เสนอหรือเลือก protocol ด้วย ALPN และ `protocol(&conn)` บอกว่าตกลงใช้ตัวไหน

connection ที่จบโดยไม่มีข้อความปิดของ TLS ถือเป็น error ไม่ใช่การจบ: สิ่งที่อ่านมาอาจถูกตัดสั้น `accept_any_certificate` หยุดการตรวจ ซึ่งทำให้ได้ connection ที่ใครก็ตามที่อยู่ตรงกลางอ่านได้; มีไว้สำหรับ test

## `std/crypto/pkey`, `rsa`, `ecdsa`, `ed25519`, `x509`

signature ด้วย public key โดยใช้ OpenSSL: RSA (PKCS #1 1.5 กับ SHA-256), ECDSA บน P-256 กับ SHA-256 และ Ed25519 `pkey` จัดการเรื่อง key: `private_key(&pem)` และ `public_key(&pem)` ใช้อ่าน, `private_pem` และ `public_pem` ใช้เขียน ส่วน `generate_rsa(bits)`, `generate_p256()` และ `generate_ed25519()` ใช้สร้าง `rsa`, `ecdsa` และ `ed25519` แต่ละตัว sign และ verify ด้วย key ชนิดเดียว และปฏิเสธ key ชนิดอื่น; `ecdsa.sign_fixed` และ `verify_fixed` ใช้รูปแบบ 64 byte แบบที่ token ใช้; `rsa.sign` และ `rsa.verify` ปฏิเสธ key ที่ต่ำกว่า 2048 bit ด้วย ซึ่ง `pkey` เองไม่ปฏิเสธ `x509` อ่าน certificate: เป็นของใคร ใครเป็นคน sign ใช้ได้เมื่อไร เป็นของชื่อที่ระบุหรือไม่ และ public key ของมัน แต่ไม่บอกว่าควรเชื่อ certificate นั้นหรือไม่ เรื่องนั้น `tls` เป็นคนทำบน connection

@@code@@

@@code@@

## `std/io`

trait สองตัว เพื่อให้โค้ดที่ hash, parse หรือคัดลอก ไม่ต้องรู้ว่า byte ของมันมาจากไหน `Reader` มี `read(into, most)` ซึ่งเติมไม่เกิน `most` byte ลงใน `into` และคืนจำนวนที่เติม โดยเป็น 0 เมื่อถึงจุดจบ `Writer` มี `write(bytes)` ทั้งสองคืน `Result<i32, io.Error>` และ `Error` มีหมายเลขของระบบใน `code` กับสาเหตุใน `message`

`read_all(reader)` อ่านจนจบ `text(string)` ทำให้ `String` เป็น `Reader` และ `String` เป็น `Writer` อยู่แล้ว file เป็นได้ทั้งสองอย่าง

@@code@@

@@code@@

## `std/fs`

`read_file(path)` และ `write_file(path, bytes)` ทำกับ file ทั้งไฟล์ สำหรับ file ที่ทำทีละส่วน: `open(path)` เพื่ออ่าน, `create(path)` เพื่อเขียน file ใหม่หรือ file ที่ถูกล้างเนื้อหา, `append(path)` เพื่อเติมต่อท้าย; `File` เป็นทั้ง `Reader` และ `Writer`; `close(file)` ปิดมัน `remove(path)` ลบ file

file ถูกปิดเมื่อเจ้าของจบ รวมถึงตอนที่ออกเพราะ error ด้วย `close(file)` ปิดเร็วกว่านั้นและบอกว่าปิดสำเร็จหรือไม่ ซึ่งสำคัญหลังการเขียน: error ตรงนั้นอาจหมายความว่าสิ่งที่เขียนไปยังไม่ถึง disk

@@code@@

@@code@@

### การจัดการ directory

`make_dir(path)` และ `remove_dir(path)` สร้างและลบ directory ซึ่งต้องว่างจึงจะลบได้ `read_dir(path)` ให้ชื่อต่าง ๆ ที่อยู่ข้างใน โดยไม่มีลำดับให้พึ่งพา `exists`, `is_file` และ `is_dir` ถามว่ามีอะไรอยู่ที่ path นั้น, `size(path)` ให้จำนวน byte ของ file และ `rename(from, to)` ตั้งชื่อใหม่ให้ file โดยแทนที่สิ่งที่ใช้ชื่อนั้นอยู่

@@code@@

@@code@@

## `std/os`

`args()` ให้ argument ของโปรแกรม โดยชื่อของโปรแกรมเองมาเป็นตัวแรก `env(name)` ให้ตัวแปรของ environment ถ้าตั้งค่าไว้ (ตัวนี้และ `set_env` เรียกจาก thread ใดก็ได้) และ `env_or(name, otherwise)` ให้ค่าของมัน หรือให้ค่าอื่นเมื่อไม่ได้ตั้งไว้หรือเป็นค่าว่าง `exit(code)` จบโปรแกรม `write_out(bytes)` และ `write_err(bytes)` เขียนออก output ทั้งสองทางโดยไม่เติมการจบบรรทัดอย่างที่ `print` เติม

การตั้งค่าใน file: `load_env(path)` อ่าน file `.env` และตั้งตัวแปรตามนั้น ยกเว้นตัวที่ถูกตั้งไว้แล้ว ดังนั้นสิ่งที่คนสั่งรันโปรแกรมตั้งไว้จะชนะค่าใน file `parse_env(text)` แค่อ่านข้อความเท่านั้น หนึ่งบรรทัดคือ `NAME=value` จะมี `export` นำหน้าหรือมี `# comment` ต่อท้ายก็ได้; ค่าที่อยู่ในเครื่องหมายคำพูดคู่มี `\n` ได้และยาวหลายบรรทัดได้ ส่วนค่าในเครื่องหมายคำพูดเดี่ยวถูกใช้ตามที่เขียน ไม่มีการแทนค่าอะไรให้ `$NAME` ให้ load file ก่อนที่ server จะเริ่ม thread ของมัน

@@code@@

@@code@@

## `std/time`

จุดเวลาคือจำนวนวินาทีนับจากต้นปี 1970 เป็น `i64` ซึ่ง `unix()` ให้ค่าของเวลาปัจจุบัน ช่วงเวลาคือจำนวน nanosecond เป็น `i64` เขียนด้วย `time.SECOND`, `MILLISECOND`, `MICROSECOND`, `MINUTE` และ `HOUR` `steady()` อ่านนาฬิกาที่เดินไปข้างหน้าอย่างเดียว ใช้สำหรับวัดเวลา; `sleep(length)` รอ; ใน task ที่ถูกขอให้หยุด (`task.stop`) มันจะ return ทันที

วันที่เป็น UTC `rfc3339(unix)` และ `parse_rfc3339(text)` เป็นรูปแบบที่ JSON และ log ใช้ และข้อความอาจมี offset ติดมาได้; `http_date(unix)` และ `parse_http_date(text)` เป็นรูปแบบของ header `Date` และ `Expires` `date(unix)` ให้ส่วนประกอบของวันที่ และ `of_date(date)` ให้จุดเวลา หรือไม่ให้อะไรเลยถ้าเป็นวันที่ที่ไม่มีในปฏิทิน ไม่มี time zone แบบเรียกตามชื่อ

@@code@@

@@code@@

## `std/log`

`log.new()` ให้ logger ที่เขียนบรรทัดสำหรับให้คนอ่าน ส่วน `log.json()` ให้ logger ที่เขียนบรรทัดเป็น JSON สำหรับโปรแกรมที่รวบรวม log `info(logger, message)` เขียนหนึ่งบรรทัด และ `debug`, `warn`, `error` ก็เช่นกัน สำหรับบรรทัดที่มี field, `fields()` เริ่มชุดของ field, `text`, `int`, `number` และ `flag` เพิ่มลงในชุด แล้ว `info_with(logger, message, fields)` เขียนบรรทัดนั้น logger เขียนบรรทัดของ level `least` ของมันและที่สูงกว่า: ค่าแรกคือ `Info`

บรรทัดที่ task เขียนภายใน trace (`std/trace`) จบด้วย `trace_id` และ `span_id` เพื่อให้หาบรรทัดของ request เดียวกันพบพร้อมกันได้

บรรทัด log ออกไปที่ standard error บรรทัดละหนึ่งการเขียน ดังนั้นบรรทัดของสอง thread จะไม่ปนกัน ค่าที่มีช่องว่าง เครื่องหมายคำพูด หรือการจบบรรทัด จะถูกเขียนในเครื่องหมายคำพูดโดย escape ตัวเหล่านั้นไว้: สิ่งที่ client ส่งมาจึงขึ้นบรรทัดใหม่เองไม่ได้

@@code@@

@@code@@

## `std/sync`

ค่าที่ thread ใช้ร่วมกันและเปลี่ยนแปลง ค่าใน NEXUS มีเจ้าของคนเดียว และการยืมแบบ `&` อ่านได้อย่างเดียว ดังนั้นสอง thread จะเปลี่ยนค่าพร้อมกันโดยบังเอิญไม่ได้: สิ่งที่มันใช้ร่วมกัน ไม่ว่าใน `Shared` หรือใน state ของ function ที่สร้างด้วย `bind` มันอ่านได้อย่างเดียว ถ้าจะเปลี่ยนสิ่งที่ใช้ร่วมกัน ให้ใส่ไว้ใน `Mutex`

| Function | ทำอะไร |
|---|---|
| `mutex(value)` | `Mutex<T>` ที่เป็นเจ้าของ `value` |
| `with(&mutex, argument, work)` | เรียก `work(&mut value, argument)` ขณะที่ไม่มี thread อื่นอยู่ข้างใน และคืนสิ่งที่ `work` คืนมา |
| `when(&mutex, ready, argument, work)` | เหมือนกัน แต่ทำเมื่อ `ready(&value)` เป็นจริง; ระหว่างนั้น thread รออยู่ ได้ `Option.None` โดยไม่เรียก `work` ถ้า task ถูกขอให้หยุดก่อน |
| `when_within(&mutex, ready, wait, argument, work)` | เหมือนกัน แต่รอไม่เกิน `wait` nanosecond; ได้ `Option.None` ถ้าถึงตอนนั้นค่ายังไม่พร้อม |
| `into_value(mutex)` | ค่าข้างใน จาก mutex ที่ไม่มีเจ้าของอื่น |
| `repair(&mutex, argument, work)` | สำหรับ mutex ที่ถูกทำเครื่องหมายไว้เพราะมีการเรียกที่ fail: เรียก `work` เหมือนที่ `with` ทำ แล้วเอาเครื่องหมายออก; ได้ `Option.None` โดยไม่เรียก `work` ถ้าไม่มีเครื่องหมาย |
| `atomic(number)`, `load`, `store`, `add`, `swap_if` | `i64` ที่ thread เปลี่ยนค่าได้โดยไม่ใช้ lock |
| `channel(room)`, `send`, `receive`, `receive_within`, `close` | คิวระหว่าง thread ที่เก็บได้ไม่เกิน `room` ค่า |

ใน task ที่ถูกขอให้หยุด (`task.stop`) `when`, `when_within`, `receive` และ `receive_within` จะไม่ให้อะไรแทนการรอต่อ และ `send` ไปยัง channel ที่เต็มจะให้ false ภายใน 20 millisecond ส่วนค่าที่พร้อมอยู่แล้วก็ยังถูกนำมาทำงานตามปกติ สิ่งที่ `when` และ `when_within` ให้คือ `Option` ดังนั้น `work` ของมันจึงคืนค่า; ตัวที่ไม่มีอะไรจะบอกก็คืนตัวเลข

ค่าของ `Mutex` เป็น field แบบ private: ไม่มีโค้ดใดนอก `std/sync` อ้างชื่อมันได้ ดังนั้นทางเดียวที่จะเข้าถึงคือ `with` และพวกเดียวกัน ซึ่งถือ lock ไว้ `work` เป็น function ธรรมดา และรับสิ่งที่ต้องใช้จากภายนอกเป็น `argument` ที่ถูกย้ายเข้าไป มันส่งการยืมค่านั้นออกมาข้างนอกไม่ได้ เพราะการยืมเก็บไว้หรือคืนออกไปให้อยู่เกินการเรียกนั้นไม่ได้

`work` ที่ fail ภายใน `task.attempt` อาจทิ้งค่าไว้ในสภาพที่เปลี่ยนไปครึ่งเดียว mutex จะปล่อย lock และถูกทำเครื่องหมายไว้: `with`, `when`, `when_within` และ `into_value` ทุกครั้งหลังจากนั้น รวมถึง thread ทุกตัวที่รออยู่ใน `when` จะ fail ด้วย และบอกว่าทำไมตัวแรกจึง fail `repair` แก้ค่าให้ถูกต้องและเอาเครื่องหมายออก ความผิดพลาดใน `ready` ซึ่งอ่านอย่างเดียว ไม่ทำเครื่องหมายอะไร `Drop` ของค่าใน mutex ที่ถูกทำเครื่องหมายยังคงรันเมื่อ mutex จบ และเห็นค่าในสภาพที่การเรียกซึ่ง fail ทิ้งไว้ `send` และ `receive` ของ channel ก็ lock mutex ในแบบเดียวกัน

@@code@@

@@code@@

มีกฎสามข้อที่ compiler ไม่ได้ตรวจ `work` ที่ใช้ mutex ตัวเดิมซ้ำจะ fail พร้อมข้อความ เพราะมันจะรอตัวเอง สอง thread ที่จับ mutex สองตัวในลำดับต่างกันอาจรอกันและกันตลอดไป ดังนั้นให้จับทีละตัว หรือจับในลำดับเดียวกันเสมอ และ `Mutex` ที่อยู่ใน `Shared` จะ clone หรือเขียนทับไม่ได้; ให้สร้างครั้งเดียวแล้วใช้ร่วมกัน

channel คือวิธีที่ thread หนึ่งส่งค่าให้อีก thread `send` รอขณะที่ channel เต็ม ซึ่งกันไม่ให้ผู้ส่งที่เร็วใช้หน่วยความจำจนเต็ม; `receive` รอค่า และให้ `Option.None` เมื่อ channel ปิดแล้วและว่าง

@@code@@

@@code@@

## `std/task`

งานที่ทำไปพร้อมกับงานอื่น task คือ function ที่มี state สร้างด้วย `bind` และรันไปพร้อมกับตัวที่เริ่มมัน ทุก task สังกัด `Group` หนึ่ง และ group จะรอ task ของมันเมื่อ group จบ ซึ่งคือตอนจบ block ที่ถือมันอยู่ ดังนั้นไม่มี task ใดมีอายุยืนกว่า function ที่เริ่มมัน และสิ่งที่ task เป็นเจ้าของจะถูกปล่อยคืนแล้วเมื่อ group รอเสร็จ

| Function | ทำอะไร |
|---|---|
| `group()` | `Group` ที่ยังไม่มี task |
| `start(&group, work)` | รัน `work` ซึ่งเป็น `Bound<fn()>` เป็น task; เป็น false ถ้าระบบไม่มีที่ให้ |
| `start_with(&group, value, work)` | รัน `work(value)` เป็น task; task เป็นเจ้าของ `value` และเปลี่ยนหรือจบมันได้ |
| `spawn(&group, value, work)` | เหมือนกัน สำหรับ `work` ที่คืนผลลัพธ์ (ตัวที่ไม่คืนอะไรให้ใช้ `start_with`); ได้ `Task<R>` หรือไม่ได้อะไรถ้าระบบไม่มีที่ให้ task |
| `join(task)` | รอ task และให้ผลลัพธ์ของมัน; ถ้า task นั้น fail ก็ fail ด้วยสาเหตุเดียวกัน |
| `join_or_stopped(task)` | เหมือนกัน แต่ได้ `Option.None` ถ้าผู้เรียกถูกขอให้หยุดก่อนที่ task จะเสร็จ; task นั้นทำงานต่อ |
| `map(items, tasks, state, work)` | เรียก `work(&state, item)` กับแต่ละ item ของ list ใน task ไม่เกิน `tasks` ตัว โดยนับผู้เรียกเป็นหนึ่งตัว และให้ผลลัพธ์ตามลำดับของ item |
| `each(&mut items, tasks, state, work)` | เหมือนกัน สำหรับ list ที่ถูกยืมมา ไม่ได้ย้าย: เรียก `work(&state, &mut item)` กับแต่ละ element ซึ่งแก้ได้ตรงที่มันอยู่ |
| `wait(&group)` | รอจนกว่า task ทุกตัวของ group จะเสร็จ |
| `running(&group)` | ตอนนี้ task ของ group กำลังรันอยู่กี่ตัว |
| `failed(&group)` | สาเหตุที่ task ตัวแรกของ group ที่ fail ได้ fail ไป หรือไม่ให้อะไร; ไม่มีการรอ |
| `supervise(&group, work, most, within)` | คือ `start` สำหรับงานที่จะถูกรันใหม่เมื่อ fail โดยไม่เกิน `most` ครั้งภายใน `within` nanosecond |
| `stop(&group)` | ขอให้ task ของ group และ task ที่มันเริ่มไว้ หยุด |
| `stop_after(&group, wait)` | เหมือนกัน แต่เมื่อผ่านไป `wait` nanosecond นับจากตอนนี้ |
| `stop_asked(&group)`, `stopped()` | group นั้น หรือ task ที่เรียก ถูกขอให้หยุดแล้วหรือไม่ |
| `label(&text)` | บอกว่า task ที่เรียกมันทำอะไรตั้งแต่จุดนี้ไป สำหรับคนที่มองโปรแกรมที่กำลังรัน (`std/inspect`) |

@@code@@

@@code@@

task ถูกขอให้หยุด ไม่เคยถูกบังคับให้หยุด `stop` ตั้ง flag ซึ่งการรอทุกแบบที่ตอบได้ว่า "ไม่มีอะไร" คอยดูอยู่: การอ่านหรือเขียนของ `std/net` จะ fail ด้วย error ที่ `net.stopped` เป็นจริง, `accept` ให้ error, `sync.receive` ไม่ให้อะไร, `time.sleep` return ทันที จากนั้น task จะออกไปตามทางออกปกติของมัน ดังนั้น file และ connection ของมันถูกปิดเหมือนที่เป็นเสมอ task ที่ทำงานยาวโดยไม่มีการรอ ให้ถาม `task.stopped()` เป็นระยะ flag นี้ล้างไม่ได้: task ที่เริ่มใน group หลังจาก `stop` จะถูกขอให้หยุดตั้งแต่เริ่ม

สิ่งที่ task เข้าถึงได้คือสิ่งที่ถูกย้ายเข้าไปใน state ของมัน และ state นั้นอ่านได้อย่างเดียว การยืมใส่ลงใน state ของ bound function ไม่ได้ ดังนั้น task ไม่มีวันถือการยืมของค่าที่เป็นของ task อื่น สิ่งที่ task หลายตัวเปลี่ยนร่วมกันต้องผ่าน `std/sync` ดังในสองตัวอย่างข้างบน

### ความผิดพลาดที่ไม่ทำให้โปรแกรมจบ

`task.attempt(&state, work)` เรียก `work(&state)` แล้วคืน `Result.Ok` พร้อมสิ่งที่ `work` คืนมา หรือคืน `Result.Err` พร้อมสาเหตุที่มัน fail สิ่งที่นับเป็นความผิดพลาดคือ `assert` ที่ไม่ผ่าน, index หรือ handle ที่ไม่ได้ชี้ไปที่อะไร และการคำนวณที่ overflow ทุกอย่างที่ถืออยู่ระหว่างจุดที่ผิดพลาดกับ `attempt` จะถูกปล่อยคืนระหว่างทาง เหมือนที่ `return` ปล่อยคืน

@@code@@

@@code@@

task ทุกตัวมีขอบเขตแบบเดียวกันนี้ล้อมอยู่ task ที่ fail จะจบไปตัวเดียว: สิ่งที่มันถืออยู่ถูกปล่อยคืน บรรทัด `task failed: ...` พร้อมสาเหตุถูกเขียนไปที่ stderr และ group ของมันเก็บความผิดพลาดแรกแบบนี้ไว้ ซึ่ง `task.failed(&group)` ให้ออกมาเป็น `Option` ของ `Failure` อย่างเดียวกับที่ `attempt` ให้ หลัง `task.wait` แล้ว ค่านี้พูดแทน task ทุกตัวที่เริ่มก่อนหน้านั้น

`task.supervise` เริ่ม task ที่จะถูกรันใหม่เมื่อ fail ใน task เดิมและเริ่มจากต้น จนกว่าจะมีรอบหนึ่ง return เมื่อมัน fail เกิน `most` ครั้งภายใน `within` nanosecond (ถ้าเป็น 0 หรือน้อยกว่า คือเกิน `most` ครั้งโดยรวม) หรือเมื่อ group ถูกขอให้หยุด มันจะไม่ถูกรันอีก: ถือว่า task นั้น fail แล้ว และ `failed` ให้สาเหตุครั้งสุดท้าย ความผิดพลาดที่มีรอบใหม่ตามมาจะเขียน `supervised task failed: ...` ไปที่ stderr และ group ไม่เก็บไว้ ทุกรอบอ่าน state ชุดเดียวกัน และสิ่งที่แต่ละรอบใช้ร่วมกันจะอยู่ในสภาพที่รอบซึ่ง fail ทิ้งไว้: mutex ที่มันถืออยู่จะถูกทำเครื่องหมาย ดังนั้นงานที่ lock mutex ให้เริ่มด้วย `sync.repair` โปรแกรมที่ต้องการหยุด task ตัวอื่นเมื่อมีตัวหนึ่งถูกเลิกรันใหม่แล้ว ให้คอยถาม `failed` ขณะที่มันรันอยู่ แล้วเรียก `stop`

ผู้ที่ต้องการผลลัพธ์ของ task จะ fail ไปกับมันด้วย: `join` ของ task ที่ fail รวมถึง `map` และ `each` ที่มีการเรียกซึ่ง fail จะ fail ในผู้เรียกด้วยสาเหตุเดียวกัน หลังจากการเรียกทุกตัวที่เริ่มไปแล้วจบลง เมื่อมีการเรียกตัวหนึ่ง fail แล้ว จะไม่มีการหยิบค่าจาก list อีก ดังนั้น `map` ไม่มีวันให้ list ที่สั้นกว่าเดิม นอกจากนี้ไม่มีอะไรอื่น fail ตาม: ผู้รับของ channel หรือ `when` ที่หวังพึ่ง task ซึ่ง fail ไปแล้ว จะรอจนกว่า channel จะถูกปิดหรือตัวมันถูกขอให้หยุด

group ที่จบเพราะการเรียกซึ่งเป็นเจ้าของมัน fail จะขอให้ task ของมันหยุดก่อนที่จะรอ: สิ่งที่การเรียกนั้นยังต้องทำให้ task เหล่านี้ เช่น ปิด channel ที่พวกมันอ่านอยู่ จะไม่ถูกทำ task ของ group รู้เรื่องนี้ใน `sync.when` เช่นเดียวกับการรอแบบอื่น ส่วนการจบของ group, `wait` และ `join` คือการรอที่ยังรอต่อแม้ task ของตัวเองถูกขอให้หยุด เพราะสิ่งที่มันรออยู่ต้องเกิดขึ้น

สิ่งที่ยังทำให้โปรแกรมจบได้คือ: หน่วยความจำหมด, string หรือ list ที่จะยาวเกิน 2147483647, stack ล้น, ความผิดพลาดภายใน `Drop`, ความผิดพลาดใน function ที่ C เป็นคนเรียก และความผิดพลาดใน `main` ที่อยู่นอก `attempt` ทุกตัว `work` ได้รับ state ของมันแบบอ่านอย่างเดียว ดังนั้นสิ่งที่มันเปลี่ยนแล้วทิ้งไว้จะอยู่หลัง `sync.Mutex`, `Atomic` หรือ `Channel` mutex ที่ `work` ของมัน fail จะถูกทำเครื่องหมาย เพื่อให้คนที่ lock ถัดไปรู้ (`std/sync`, `repair`) handle ของ C ที่ถือเป็น `Ptr` เปล่า ๆ โดยไม่มี struct ที่มี `Drop` ห่อไว้ จะไม่ถูกปล่อยคืน handler ของ `std/net/http` ที่ fail จะถูกตอบด้วย 500 และ connection ของมันทำงานต่อ route ของ router ที่ fail จะถูกตอบภายใน middleware ที่ล้อม router อยู่ ดังนั้น 500 นั้นถูกเขียน log และมี header ของ middleware เหล่านั้น ค่าที่อยู่หลัง `Shared` จะถูกจบหลังจากที่ `Drop` ของค่าที่ถือมันอยู่ return แล้วเท่านั้น ดังนั้น `Drop` ที่มีการรอ อย่างของ group จึงหวังให้ค่าที่อยู่ใน `Shared` เดียวกันรันก่อนไม่ได้

**อะไรรัน task** task มี stack ของตัวเอง และ task ทั้งหมดใช้ thread ของระบบไม่กี่ตัวร่วมกัน ประมาณหนึ่งตัวต่อ processor task ที่รอ ไม่ว่าจะรอ socket, เวลา, lock, channel หรือ task อื่น จะถูกวางลง แล้ว thread ของมันไปทำ task อื่นต่อ จึงมี task รอพร้อมกันได้ 100,000 ตัว (บน Linux ก่อน 6.13 ประมาณ 30,000) และตัวที่รออยู่ใช้ประมาณ 9 KB บน Linux และ 16 KB บน macOS ขณะที่ thread ใช้ 29 ถึง 40 KB บน Linux หลังการรอ task อาจไปต่อบน thread อื่น task ที่คำนวณนาน หรือรออยู่ใน C หรือรอไฟล์ จะครอง thread ของมันไว้; หลัง 10 ถึง 15 millisecond thread อีกตัวจะรับ task ที่รอต่อจากมันไปทำ ได้ถึง 256 thread ดังนั้น library `extern` C ที่เก็บอะไรไว้ประจำแต่ละ thread ต้องไม่ถูกทิ้งไว้กลางทางด้วยการรอ หรือให้ใช้จาก `main` ซึ่งรันบน thread แรกเสมอ ที่ใดในคู่มือนี้พูดถึง server ว่า connection มีหรือถือ thread สิ่งที่มันมีคือ task

ตัวแปรของ environment สองตัวเปลี่ยนเรื่องนี้ได้เมื่อโปรแกรมเริ่ม `NEXUS_TASKS=0` ให้แต่ละ task มี thread ของตัวเอง อย่างที่เคยเป็นจนถึง 2026-12-30; น่าลองกับโปรแกรมที่ใช้ library C แบบข้างต้น หรือ server ของ HTTP/2 ที่มี processor น้อยและ connection น้อย ซึ่งตอบ request เล็กได้มากขึ้นถึง 40% ด้วยวิธีนั้น `NEXUS_TASK_WORKERS=<n>` กำหนดว่ามี thread กี่ตัวที่ task ใช้ร่วมกัน การออกแบบและผลวัดทั้งหมดอยู่ใน `docs/31-light-tasks.md`

การเริ่ม task และรอมันใช้เวลาประมาณ 1.2 microsecond เมื่อเริ่มจาก task อื่น และ 6 เมื่อเริ่มจาก `main` บน Apple M4 Max เทียบกับ 8 nanosecond สำหรับ `with` บน mutex ที่ไม่มีใครแย่ง และ 1 สำหรับ `add` บน atomic server ที่อยู่บน `net.serve_turns` อย่างของ `std/net/http` จะถือ task ให้ connection เฉพาะตอนที่มีงานให้ทำ; ส่วน `net.serve` ถือไว้ตลอดเวลาที่ connection เปิดอยู่ task จบเมื่อ function ของมัน return หรือ fail (ดูข้างบน); ไม่มีอะไรอื่นมาจบมันให้ และ `stop` คือสิ่งที่บอกให้มัน return

## `std/inspect`

การมองเข้าไปในโปรแกรมที่กำลังรัน: มี task อะไรบ้าง แต่ละตัวรออะไรและรอตั้งแต่เมื่อไร คิวยาวแค่ไหน หน่วยความจำ และ connection โปรแกรมที่เปิดไฟล์ไว้สำหรับเรื่องนี้ถูกถามได้ทุกเมื่อ โดยไม่ต้องหยุดและไม่ต้องเริ่มใหม่:

@@code@@

@@code@@

นี่คือ server ขณะที่มันตอบ `GET /slow/7` ซึ่ง handler ของมันเริ่ม task ห้าตัวแล้วรอพวกมัน:

@@code@@

`FROM` คือ task ที่สร้าง group ของ task นั้น จึงเป็นตัวที่เริ่มมัน หมายเลขไม่มีวันซ้ำ และหมายเลขที่สูงกว่าไม่ได้แปลว่าใหม่กว่าเสมอไป server ของ `std/net/http` และดังนั้นของ `http2`, `https` และ `https2` ด้วย บอกว่าแต่ละ request คืออะไร คือ method กับ path โดยไม่มีส่วนที่ตามหลัง `?` task อื่นบอกเองด้วย `task.label` ขณะที่มี tracer ของ `std/trace` เปิดอยู่ บรรทัดหนึ่งจบด้วยหมายเลขของ trace ที่ task นั้นอยู่

| Function | ทำอะไร |
|---|---|
| `open(&path)` | ตอบการมองผ่านไฟล์ที่ `path` ใน task ของตัวเอง จนกว่า `Inspector` ที่มันคืนจะจบ; เป็น error ถ้าสร้างไฟล์ไม่ได้ |
| `open_with(&path, options)` | แบบเดียวกัน พร้อม `Options`: `tasks` คือจำนวน task มากที่สุดที่คำตอบหนึ่งบอกชื่อ (1,000 ตัวที่เก่าที่สุด) และ `numbers` เป็น `Bound<fn() -> List<Number>>` ที่ให้ตัวเลขของโปรแกรมเอง ซึ่งถูกถามทุกครั้งที่มอง |
| `look(most)` | ตัวการมองเอง เป็น `Look` ที่มี task ไม่เกิน `most` ตัว สำหรับโปรแกรมที่ต้องการตัดสินจากมัน |
| `text(&look)`, `to_json(&look)` | การมองในรูปบรรทัดแบบข้างบน และในรูป JSON ที่เวลาเป็นเศษหนึ่งส่วนพันของวินาที |

@@code@@

@@code@@

**ใครมองได้** ไฟล์นี้เป็น socket ที่เฉพาะผู้ใช้ที่รันโปรแกรมและผู้ดูแลเครื่องเท่านั้นที่ต่อได้ (mode 0600) มันไม่อยู่บนเครือข่าย และต้องไม่ให้ proxy เอามันขึ้นไป: การมองบอก path และใน path มีชื่อกับหมายเลขของคนอยู่ มันไม่บอก header, body และสิ่งใดที่ตามหลัง `?` ของ path สิ่งที่ client เขียนลงใน path ของมันสั่ง terminal ไม่ได้: control character และ byte ที่ไม่ใช่ UTF-8 แสดงเป็น `?` ไฟล์ที่โปรแกรมทิ้งไว้ตอนถูก kill จะถูกตัวถัดไปแทนที่; ถ้ายังมีโปรแกรม listen อยู่บนไฟล์นั้นถือเป็น error และไฟล์อื่นใดที่ path นั้นก็เช่นกัน

**สิ่งที่มันมองไม่เห็น** task ที่รออยู่ใน C หรือรอไฟล์ แสดงว่ากำลังรัน; thread ที่รอ disk ก็เช่นกัน task ที่ยังไม่เริ่มมีอยู่แค่ในตัวเลขของคิว `that task 2049 had` คือตัวที่ถือ lock ตอนที่การรอเริ่มขึ้น; เมื่อใช้ `NEXUS_TASKS=0` จะไม่รู้ว่าเป็นตัวไหน task ถูกมองทีละตัวต่อกันไป สองบรรทัดจึงอาจมาจากคนละช่วงเวลาที่ต่างกันเล็กน้อย `Inspector` ไม่บอกอะไรเรื่องอดีต: request หนึ่งทำอะไรไปบ้าง ดูได้จาก `std/trace` และ log

**ต้นทุนของมัน** ทุกการรอจดไว้ว่ารอเพราะอะไรและตั้งแต่เมื่อไร ไม่ว่าจะมีใครมองหรือไม่ เทียบกับ version ก่อนหน้า server บน Linux ตอบ request ได้น้อยลงไม่เกิน 2% ซึ่งใกล้เคียงกับที่โปรแกรมเดียวกันรันสองครั้งแล้วต่างกัน และน้อยลง 5% ผ่าน HTTP/1.1 ที่มี 32 request พร้อมกัน ซึ่งแต่ละรอบต่างกัน 10% การมอง task 1,000 ตัวใช้เวลาราว 0.1 millisecond และ 100,000 ตัวราว 13 ซึ่งระหว่างนั้น task ใน group เดียวกันเริ่มหรือจบไม่ได้ วิธีที่มันถูกสร้างอยู่ใน `docs/34-running-it.md`

## `std/trace`

ตาม request หนึ่งตัวผ่านโปรแกรมและต่อไปยังโปรแกรมถัดไป: มันมีส่วนใดบ้าง แต่ละส่วนใช้เวลาเท่าไร และอะไรผิดพลาดที่ส่วนไหน ส่วนหนึ่งเรียกว่า *span* และ span ทั้งหมดของ request หนึ่งเรียกว่า *trace* โปรแกรมเปิด tracer และบอกว่า span ไปที่ไหน ในที่นี้คือ collector เช่น Jaeger:

@@code@@

ตั้งแต่นั้นไป จนกว่า `tracer` จะจบ สิ่งเหล่านี้เกิดขึ้นโดยไม่ต้องเขียนเพิ่มอีกบรรทัด:

- server ของ `std/net/http` และดังนั้นของ `https`, `http2` และ `https2` ด้วย เริ่ม span ให้แต่ละ request เช่น `GET /order/:id` พร้อม status;
- สิ่งที่ handler ขอจากผู้อื่นเป็น span ภายในนั้น: request ของ client ใน module เหล่านี้, statement ของ `std/database/sql`, คำสั่งของ `std/database/redis`;
- task ที่ถูกเริ่มอยู่ใน span ที่มันถูกเริ่ม ผ่าน task กี่ชั้นก็ได้;
- request ที่ไปหาโปรแกรมอื่นมี header `traceparent` (W3C Trace Context) ไปด้วย และตัวที่เข้ามาพร้อม header นี้จะต่อจาก trace นั้น;
- บรรทัดของ `std/log` จบด้วย `trace_id` และ `span_id` และ `std/inspect` แสดง trace ของแต่ละ task

โปรแกรมเพิ่ม span ของตัวเองด้วย `begin` span จบเมื่อเจ้าของของมันจบ ในทุกทางที่ออกจาก function

@@code@@

@@code@@

span หนึ่งมาก่อนตัวที่มันเป็นส่วนหนึ่งอยู่ เพราะมันจบก่อน

| Function | ทำอะไร |
|---|---|
| `open(sink)`, `open_with(sink, options)` | เก็บ trace จนกว่า `Tracer` ที่มันคืนมาจะจบ ซึ่งตอนจบจะส่งสิ่งที่เหลือออกไป; เป็น error ถ้ามีตัวหนึ่งเปิดอยู่แล้ว |
| `begin(name)` | `Span` ภายในตัวที่ task อยู่ หรือตัวที่เริ่ม trace ใหม่ |
| `text(name, &value)`, `int`, `flag` | ค่าของ span ที่ task อยู่; ไม่เกิน 64 ค่า และข้อความไม่เกิน 2,048 bytes |
| `fail(&reason)` | ทำเครื่องหมายว่า span นั้น fail; ความผิดพลาดที่ทำให้ span จบทำเครื่องหมายให้เอง |
| `id()`, `span_id()` | หมายเลขของ trace และของ span สำหรับคำตอบที่ผู้ใช้แจ้งกลับมาได้ |
| `parent()`, `follow(name, &parent)` | สำหรับทางที่ไม่มี module ใดที่นี่รู้จัก เช่นข้อความใน queue: ข้อความที่ส่งไปด้วย และ span ที่อีกฝั่งซึ่งทำต่อจากมัน |
| `outside()` | ให้ task อยู่นอกทุก trace ตราบที่เจ้าของยังถือสิ่งที่มันคืนมา สำหรับงานที่อยู่นานกว่า request ซึ่งเริ่มมัน |

`Options` มี `one_in` คือเก็บหนึ่ง trace จากกี่ตัวที่เริ่มที่นี่ (1 เก็บทั้งหมด, 0 ไม่เก็บเลย); `follow` คือ request ที่พา trace มาจะทำต่อจาก trace นั้นหรือไม่; `room` คือ span รอได้มากที่สุดกี่ตัว (10,000; ส่วนที่เกินถูกนับและหายไป); และ `wait` คือรอนานเท่าไรก่อนส่ง batch ออกไป (หนึ่งวินาที) span ของ trace หนึ่งถูกเก็บทั้งหมดหรือไม่ถูกเก็บเลย และ `traceparent` บอกโปรแกรมถัดไปว่าเป็นแบบไหน

**สิ่งที่ออกไป** span มีรูปแบบของ route และ path ของ request โดยไม่มีส่วนที่ตามหลัง `?`; ของ statement มีข้อความของมันแต่ไม่มี parameter และของความผิดพลาดมีเฉพาะชนิดกับหมายเลข; ของคำสั่งที่ไปหา Redis มีชื่อของมัน; ของ request ที่ไปหาโปรแกรมอื่นมี method, host และ port ข้อความที่โปรแกรมเขียนลงใน statement แทนการใช้ parameter จะออกไปด้วย header และ body ไม่ออกไปเลย สิ่งที่ `text` ใส่ไว้ไปถึงใครก็ตามที่อ่าน trace

**server ที่ใครก็เข้าถึงได้** ให้ตั้ง `follow` เป็น false ไม่อย่างนั้นใครก็ตามที่ส่ง `traceparent` มาจะเลือกหมายเลขของ trace ได้ และทำให้ทุก request ถูกเก็บ ไม่ว่า `one_in` จะบอกอย่างไร

**สิ่งที่มันไม่ได้ทำ** span ของ server จบเมื่อ handler return: คำตอบที่ถูกส่งทีละส่วนหลังจากนั้นไม่อยู่ในนั้น span ไม่มี event และไม่มี link ไปยัง trace อื่น และไม่มี metrics span ของ statement ไม่บอกว่าไปที่ฐานข้อมูลชนิดใด

**ต้นทุน** ถ้าไม่มี tracer request หนึ่งมีต้นทุนเท่าเดิม ถ้ามีจะเสียเท่าไร และมันถูกสร้างอย่างไร อยู่ใน `docs/34-running-it.md`

## `std/trace/otlp`

ส่ง span ในรูป OTLP ซึ่งเป็น protocol ของ OpenTelemetry เป็น JSON ผ่าน HTTP Jaeger, Tempo, collector ของ OpenTelemetry และ service ส่วนใหญ่ที่แสดง trace รับรูปแบบนี้ ลองได้ด้วย:

@@code@@

`sender(service, &url)` คือสิ่งที่ `trace.open` รับ: มันส่งแต่ละ batch ไปที่ `/v1/traces` ที่ `url` และรอไม่เกิน 5 วินาที batch ที่ส่งไม่ได้จะหายไป และมีหนึ่งบรรทัดบน standard error บอกไว้ มันไม่พูด TLS และไม่ส่ง token ซึ่ง collector ที่อยู่ข้างโปรแกรมไม่ต้องใช้ทั้งสองอย่าง สำหรับตัวอื่น `encode(service, &batch)` ให้ JSON แล้ว function ของโปรแกรมส่งมันด้วย `std/net/https`

## `std/service`

โปรแกรมที่รันยาวนานถูกสั่งจบและถูกแทนที่จากภายนอก เมื่อใช้ module นี้ มันจะทำสิ่งที่เริ่มไว้ให้เสร็จเมื่อถูกขอให้จบ และ version ใหม่จะเข้ามาแทนได้ขณะที่ client ยังถามอยู่ต่อเนื่อง:

@@code@@

| Signal | สิ่งที่เกิดขึ้น |
|---|---|
| `SIGTERM`, `SIGINT` (Ctrl-C) | `net.stop`: server ทุกตัวของโปรแกรมตอบสิ่งที่ถูกถามไว้แล้ว return และ `service.wait` ก็ return ถ้าส่งมาอีกครั้งโปรแกรมจบทันที |
| `SIGUSR2` | โปรแกรมที่ตอนนี้อยู่ในตำแหน่งที่ตัวนี้ถูกเริ่มมา จะถูกเริ่มพร้อม listener ของตัวนี้ เมื่อมันบอกว่า `ready` ตัวนี้จะหยุดเหมือนข้างต้น และผู้ที่เชื่อมต่อเข้ามาเป็นของตัวใหม่ |

ดังนั้นเมื่อจะติดตั้ง version ใหม่ ให้ build ไว้ข้างไฟล์เดิม ย้ายไปทับ แล้วส่ง signal `mv` วางไฟล์ใหม่ไว้ใต้ชื่อเดิม; ห้ามเขียนทับลงในไฟล์ของโปรแกรมที่กำลังรันอยู่

@@code@@

**ถ้า version ใหม่ใช้ไม่ได้ ตัวเก่าทำงานต่อ** ตัวที่จบก่อนถึง `ready` หรือไม่พร้อมภายใน `ready_time` (หนึ่งนาที) เสียแค่หนึ่งบรรทัดใน log ดังนั้นให้เรียก `ready` เมื่อทำทุกอย่างที่อาจ fail ไปแล้ว: อ่านค่าตั้งแล้ว ฐานข้อมูลพร้อมแล้ว สิ่งที่ fail หลังจากนั้นย้อนกลับไม่ได้

**โปรแกรมใหม่** ได้ argument, environment และ directory เดียวกับที่ตัวเก่าถูกเริ่มมา; สิ่งที่ตัวเก่าอ่านจากไฟล์ `.env` ไม่อยู่ในนั้น ตัวใหม่จึงอ่านไฟล์ตามที่เป็นอยู่ตอนนี้ `service.listen` ให้ listener ที่ตัวเก่ามีสำหรับ host และพอร์ตเดียวกัน อย่างมาก 16 ตัว และสร้างใหม่สำหรับตัวอื่น โปรแกรมใหม่มีหมายเลข process ใหม่: `replaces()` บอกว่ามีโปรแกรมก่อนหน้าหรือไม่ และ log มีหมายเลขทั้งสอง ไฟล์และ connection อื่นของโปรแกรมเก่าไม่เปิดอยู่ในตัวใหม่ จนกว่าตัวเก่าจะจบ ทั้งสองตัวรันพร้อมกัน: ทั้งคู่อาจเขียนฐานข้อมูล การเปลี่ยนตารางจึงต้องเป็นแบบที่ version เก่าอยู่ร่วมได้ และสิ่งที่ตัวหนึ่งถือไว้ในหน่วยความจำ เช่นห้องหรือ rate limit อีกตัวไม่มี

**ตัวเก่าใช้เวลานานแค่ไหน** ขึ้นกับ client และ handler ของมัน: connection ที่ไม่มี request ได้เวลา `drain_time` จากขีดจำกัดของ server (หนึ่งวินาที) สำหรับอีกหนึ่ง request, request ที่เริ่มแล้วมีเวลาตามปกติ และ WebSocket ถูกปิดด้วย 1001 ให้ client เชื่อมต่อใหม่ หลัง `end_time` (ห้านาที) สิ่งที่ยังไม่เสร็จจะถูกตัด `open_with(options)` ตั้งเวลาทั้งสองได้

**เมื่อใช้กับ `std/inspect`** ให้เปิดการมองหลัง `ready`: โปรแกรมเก่ายกไฟล์ของมันให้ตัวใหม่ แต่ไม่ใช่ก่อนที่ตัวใหม่จะพร้อม

**เมื่อใช้กับ systemd** `service.listen` รับ socket ของ socket unit ถ้ามีสำหรับพอร์ตนั้น และบอก systemd ว่าโปรแกรมพร้อมเมื่อไรและ process ไหนคือ service เรื่องนี้ทดสอบกับตัวแทนของ systemd ไม่ใช่กับ systemd จริง:

@@code@@

**ใน container** process แรกคือตัว container: เมื่อมันจบ ทุกอย่างก็จบ `SIGUSR2` จึงไม่มีประโยชน์ที่นั่น และ platform เป็นผู้เริ่ม version ใหม่ใน container ข้างตัวเก่า สิ่งที่ช่วยได้คือ `SIGTERM` โปรแกรมไม่ listen อีกตั้งแต่วินาทีนั้น ผู้ที่ส่ง request ให้มันจึงต้องรู้ก่อน: ใน Kubernetes `preStop` ที่ sleep สักสองสามวินาทีให้เวลานั้นได้ Kubernetes จะ kill สิ่งที่ยังไม่จบภายใน 30 วินาทีหลังจากที่มันเริ่มหยุด โดยนับเวลาของ `preStop` ด้วย และคำตอบที่ยังส่งไม่จบอาจถ่วงการจบไว้ได้นานเท่า `write_time` ซึ่งก็คือ 30 วินาทีเช่นกัน server ที่มีการดาวน์โหลดนานๆ จึงต้องตั้ง `terminationGracePeriodSeconds` ให้มากขึ้น หรือตั้ง `write_time` ให้น้อยลง

โปรแกรมที่ไม่ได้รัน server รอด้วย `service.wait(&running)` จบ task ของมัน แล้ว return จาก `main` ขณะที่ `running` ยังอยู่ signal ทั้งสามถูก block ในทุก thread ของโปรแกรม; process ที่โค้ด C ในโปรแกรมเริ่มจะรับสภาพนี้ไปด้วย เว้นแต่จะสั่งไว้เป็นอย่างอื่น

## `std/database/sql`

สิ่งที่โปรแกรมต้องการจากฐานข้อมูล SQL ไม่ว่าจะเป็นตัวไหน driver ให้ชนิดข้อมูลที่มี trait `Connection`; ตัวที่มีอยู่คือ [`std/database/mysql`](#stddatabasemysql), `packages/sqlite` และ `packages/postgres`

    let mut with = sql.params()
    sql.text(&mut with, &name)
    sql.int(&mut with, 18)
    let rows = db.query("SELECT id, name FROM people WHERE name = ? AND age >= ?", &with)?
    for row in 0..sql.count(&rows) {
        match sql.int_at(&rows, row, 0) { ... }
    }

| | |
|---|---|
| `params()` แล้วตามด้วย `int`, `real`, `text`, `blob`, `null` | parameter ของ statement เรียงตามลำดับของเครื่องหมาย `?` |
| `db.execute(statement, &with)` | รัน statement ที่ไม่ให้แถว; `Done` มี `changed` และ `last_id` |
| `db.query(statement, &with)` | รัน statement และอ่านทุกแถวของมันเข้า `Rows` |
| `count(&rows)`, `column(&rows, "name")` | มีกี่แถว และตำแหน่งของ column ตามชื่อ หรือ -1 |
| `int_at`, `real_at`, `text_at`, `is_null`, `value` | ค่าที่แถวและ column หนึ่ง; สามตัวแรกให้ `Option.None` เมื่อเป็น null หรือเป็นค่าชนิดอื่น (`real_at` รับจำนวนเต็มได้ด้วย, `text_at` รับ byte ได้ด้วย) |
| `statement(first)`, `add(&mut statement, part)` | statement ที่ประกอบขึ้นตอน run time จากชิ้นส่วนที่เป็นข้อความใน source เท่านั้น |
| `each(&mut db, &statement, &with, &mut state, row)` | ส่งแถวทีละแถวให้ function ซึ่งคืน false เพื่อหยุด |
| `run`, `rows` | คือ `execute` และ `query` สำหรับ `Statement` |
| `begin`, `commit`, `rollback` | ทำ transaction เอง |
| `transaction(&mut db, &work)` | รัน `work` ซึ่งเป็น `Bound<fn(&mut C) -> Result<i64, sql.Error>>` ใน transaction และยกเลิกผลถ้ามันคืน error หรือ fail |
| `Error { kind, code, message }` | `kind` คือ `Constraint`, `Busy`, `Lost` (connection ไปยัง server fail หรือ server กำลังหยุดหรือยังไม่พร้อม) หรือ `Other`; `code` เป็นของ driver |

**ข้อความของ statement เป็น `str`** คือข้อความที่เขียนไว้ใน source compiler ปฏิเสธ `String` ดังนั้นจะประกอบ statement จากสิ่งที่ผู้ใช้ส่งมาไม่ได้; สิ่งนั้นต้องใส่ใน parameter `Statement` เก็บ list ของ `str` ดังนั้น statement ที่ประกอบตอน run time ก็ยังรักษาสัญญาเดียวกัน นี่คือกฎที่แผนงานต้องการ และ type system รักษากฎนี้ได้โดยไม่ต้องตรวจตอน run time

driver สร้าง `Cursor` ด้วย `sql.cursor(address)` และอ่าน address กลับมาด้วย `sql.handle_of(&cursor)` cursor clone ไม่ได้ เพราะ `end` รับมันไป; address อะไรก็ส่งให้ `sql.cursor` ได้ ดังนั้น driver ต้องตรวจว่า cursor ที่ได้รับมาเป็นตัวที่ connection ของมันเริ่มไว้จริง อย่างที่ `packages/sqlite` ทำ

ไม่มีการเลือก driver ตอน run time: trait ใช้ static dispatch ดังนั้น function ที่ทำงานกับฐานข้อมูลตัวไหนก็ได้จะเป็น generic คือ `fn save<C: sql.Connection>(db: &mut C, ...)` และโปรแกรมระบุ driver ตรงจุดที่เปิด connection

## `std/database/mysql`

MySQL 8 ในฐานะ driver ของ `std/database/sql` โดย protocol ของมันเขียนด้วย NEXUS: มี TLS, pool และไม่มี `unsafe` ใน module

### การเชื่อมต่อ

`mysql.from_env()` รับการตั้งค่าจาก environment ซึ่ง `os.load_env` เติมให้จาก file `.env` ได้: `DB_HOST` (`127.0.0.1` ถ้าไม่ได้ตั้ง), `DB_PORT` (3306), `DB_USER`, `DB_PASSWORD`, `DB_NAME`, `DB_CA` (file PEM ของ root ที่จะเชื่อ) และ `DB_TLS` ซึ่งค่า `off` ปิด TLS

    os.load_env(&string_from(".env"))
    let pool = mysql.pool(mysql.from_env()?, 20)

`mysql.config(host, user, password, database)` ใช้สำหรับ port 3306 พร้อม TLS, ตรวจ certificate และชื่อของ server และรอ 30 วินาที field `port` และ `wait` ตั้งค่าได้ `mysql.trust(&mut config, &pem)` รับ certificate ที่ระบบไม่รู้จักเพิ่มด้วย `mysql.use_tls(&mut config, settings)` รับการตั้งค่าของ `std/crypto/tls` ที่คุณสร้างเอง สำหรับ client certificate `mysql.without_tls(&mut config)` ส่งทุกอย่างแบบไม่เข้ารหัส สำหรับ server ที่อยู่บนเครื่องเดียวกัน

ตัวอย่างระบุชื่อ server ที่ไม่มีอยู่จริง จึงรันได้ทุกที่และแสดงให้เห็นว่าโปรแกรมจะเจออะไรในกรณีนั้น

@@code@@

@@code@@

### pool

server สร้าง pool หนึ่งตัว และหยิบ connection จากมันสำหรับแต่ละ request connection กลับเข้า pool เมื่อเจ้าของจบ จำนวนที่สร้างจะไม่เกินที่บอก pool ไว้; request ที่เจอว่าถูกใช้อยู่ทั้งหมดจะรอตัวหนึ่ง นานได้ถึง `wait` connection ที่ server ปิดไปแล้ว เช่นตอนที่ฐานข้อมูลถูก restart จะถูกตรวจพบตอนหยิบ และมีการสร้างตัวใหม่ ตัวที่ค้างอยู่ใน transaction หรือเสียแล้ว จะถูกปิดและไม่แจกออกไปอีก ส่วนสิ่งอื่นที่ตั้งไว้บน connection เช่น ตัวแปรของ session หรือ temporary table จะยังอยู่ให้คนที่หยิบไปคนถัดไป

@@code@@

@@code@@

`mysql.same(&pool)` คือ pool ตัวเดียวกันสำหรับอีก thread, `mysql.drain_pool(&pool)` ปิด connection ที่ไม่มีใครใช้ และ `mysql.usable(&db)` บอกว่า connection ยังใช้ได้หรือไม่

### Statement

parameter ของ statement คือ `?` ซึ่งถูกส่งแยกจากข้อความด้วย binary protocol ไม่เคยถูกใส่ลงในข้อความ connection เก็บ 32 statement ล่าสุดไว้ในสภาพ prepared และ `mysql.kept(&db)` บอกว่ามีอยู่กี่ตัว `BEGIN` และคำสั่งอื่นที่ MySQL ไม่ prepare จะถูกส่งเป็นข้อความ และไม่รับ parameter `last_id` คือ key ที่ `AUTO_INCREMENT` ให้มา

| MySQL | ค่า |
|---|---|
| จำนวนเต็มต่าง ๆ, `YEAR` | `Int`; `BIGINT UNSIGNED` ที่เกินกว่า `i64` เก็บได้เป็น `Text` |
| `FLOAT`, `DOUBLE` | `Real` |
| `BLOB`, `VARBINARY`, `BINARY`, `BIT`, `GEOMETRY` | `Blob` |
| `DECIMAL`, ข้อความ, วันที่และเวลา | `Text` |

`changed` นับแถวที่เปลี่ยนไปหลัง `UPDATE` ไม่ใช่แถวที่มันหาเจอ `CALL` ที่ให้ผลลัพธ์หลายชุดจะให้ชุดแรก; ชุดอื่นถูกอ่านแล้วทิ้ง ไม่ได้เสนอ `LOAD DATA LOCAL` ให้ server ดังนั้น server จึงขอ file ของ client ไม่ได้

### Error

ความผิดพลาดคือ `sql.Error` `code` ของมันคือหมายเลขของ MySQL เช่น 1062 และเป็น `mysql.DRIVER` (-1) สำหรับความผิดพลาดที่ server ไม่ได้เป็นคนรายงาน

| `sql.Kind` | เมื่อไร |
|---|---|
| `Constraint` | 1062, 1048, 1364, 1451, 1452, 3819: กฎของ table ปฏิเสธการเปลี่ยนแปลง |
| `Busy` | 1205, 1213, 3572: statement แพ้ให้อีกตัว; หรือ connection ทุกตัวของ pool ถูกใช้อยู่ |
| `Lost` | connection fail หรือ 1053, 1077, 1079: server กำลังหยุด |
| `Other` | statement ที่ผิด, password ที่ผิด และที่เหลือ |

หลังจากได้ `Lost` จะไม่รู้ว่า statement มีผลไปแล้วหรือยัง โปรแกรมควรรันซ้ำเฉพาะสิ่งที่รันสองครั้งได้อย่างปลอดภัย

### การ login

`caching_sha2_password` ซึ่งเป็นค่าเริ่มต้นของ MySQL 8 และ `mysql_native_password` ครั้งแรกที่ server เจอผู้ใช้คนหนึ่ง `caching_sha2_password` จะให้ส่งตัว password จริง ซึ่งถูกส่งผ่าน TLS เท่านั้น

สิ่งที่ไม่มีในนี้: authentication ที่ขอ public key ของ server (`caching_sha2_password` แบบไม่มี TLS), client certificate จาก file ของ `my.cnf`, `LOAD DATA LOCAL`, การบีบอัด และ connection ผ่าน Unix socket server ที่เก่ากว่า MySQL 5.7 จะถูกปฏิเสธ และข้อความหนึ่งมีขนาดได้ไม่เกิน 256 MiB certificate ที่ MySQL สร้างให้ตัวเองไม่ได้ระบุ host และจะไม่ถูกยอมรับ แม้ใช้ `trust` ก็ตาม: ให้ใส่ certificate ที่มีชื่อของ server ให้มัน

## `std/database/redis`

Redis และสิ่งที่พูด protocol เดียวกับมัน (Valkey, ElastiCache) เขียนด้วย NEXUS โดยไม่มี `unsafe`: มี TLS, password หรือผู้ใช้จาก access list และ pool

`redis.from_env()` รับ `REDIS_HOST` (`127.0.0.1` ถ้าไม่ได้ตั้ง), `REDIS_PORT` (6379), `REDIS_USERNAME`, `REDIS_PASSWORD`, `REDIS_DB` (0), `REDIS_CA` และ `REDIS_TLS` **TLS เปิดอยู่จนกว่าจะถูกปิด** ด้วย `REDIS_TLS=off` หรือ `redis.without_tls(&mut config)`: Redis ที่อยู่บนเครื่องเดียวกันมักไม่มี TLS `redis.config(host, port)` สร้างการตั้งค่าใน source

ตัวอย่างระบุชื่อ server ที่ไม่มีอยู่จริง จึงรันได้ทุกที่และแสดงให้เห็นว่าโปรแกรมจะเจออะไรในกรณีนั้น

@@code@@

@@code@@

server สร้าง pool หนึ่งตัว และหยิบ connection จากมันสำหรับแต่ละ request เหมือนกับ MySQL connection ที่อยู่ใน transaction, subscribe channel อยู่ หรือเลือกฐานข้อมูลอื่นไว้ จะถูกปิดเมื่อเจ้าของจบ และไม่ส่งต่อให้คนถัดไป

@@code@@

@@code@@

| สำหรับ | ฟังก์ชัน |
|---|---|
| key และ string | `get`, `set`, `set_for`, `set_if_absent` (เป็น lock ระหว่างโปรแกรม), `delete`, `exists`, `expire`, `time_to_live`, `increment` |
| hash | `hash_set`, `hash_get`, `hash_all`, `hash_delete` |
| list และคิว | `push_front`, `push_back`, `pop_front`, `pop_back`, `pop_front_wait`, `range` |
| set | `set_add`, `set_remove`, `set_has`, `set_members` |
| ข้อความ | `publish`, `subscribe`, `receive` |
| ที่เหลือ | `ping` และ `command` ที่ใช้กับ `args`, `arg`, `arg_int` ซึ่งให้ `Reply` |

`Error` มี `kind`: `Lost` (connection fail; ไม่รู้ว่าคำสั่งมีผลไปแล้วหรือยัง), `Busy` (connection ทุกตัวของ pool ถูกใช้อยู่), `Server` (server ปฏิเสธ เช่น `WRONGTYPE`) หรือ `Other` reply มีขนาดได้ไม่เกิน 64 MiB สิ่งที่ไม่มีในนี้: RESP3, pipeline, cluster protocol และ Sentinel

## `std/aws`

บริการของ AWS ที่โปรแกรมใช้บ่อยที่สุด เขียนด้วย NEXUS บน `std/net/https`: request ทุกตัวถูก sign (Signature Version 4) และไม่ต้องใช้ SDK

| Module | ฟังก์ชัน |
|---|---|
| `std/aws/s3` | `put`, `get`, `size`, `delete`, `list`, `presign_get`, `presign_put` |
| `std/aws/sqs` | `queue_url`, `send`, `send_fifo`, `receive`, `delete` |
| `std/aws/sns` | `publish` (ไปยัง topic), `send_sms` |
| `std/aws/ses` | `email`, `to`, `cc`, `bcc`, `reply_to`, `body_text`, `body_html`, `send` |
| `std/aws/dynamodb` | `item`, `text`, `number`, `flag`, `bytes`, `put`, `put_new`, `get`, `delete`, `query` และ `call` สำหรับ operation ใดก็ได้ |
| `std/aws/secretsmanager` | `get` |
| `std/aws/ssm` | `get_parameter` |
| `std/aws/lambda` | `invoke`, `invoke_later` |

`aws.from_env()` รับชื่อตัวแปรเดียวกับที่เครื่องมือของ AWS ใช้: `AWS_REGION` หรือ `AWS_DEFAULT_REGION`, `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY`, `AWS_SESSION_TOKEN` และ `AWS_ENDPOINT_URL` สำหรับใช้กับตัวจำลองอย่าง moto ถ้าไม่มี key ในตัวแปรเหล่านั้น จะใช้ credential ของ ECS task, EKS pod identity หรือ role ของ EC2 instance โดยดึงมาเมื่อต้องใช้ครั้งแรก และดึงใหม่ก่อนจะหมดอายุ ไม่มีการอ่าน `~/.aws/credentials` และ web identity ของ EKS (IRSA)

    os.load_env(&string_from(".env"))
    let config = aws.from_env()?
    s3.put(&config, &bucket, &key, &bytes, "image/png")?
    let link = s3.presign_get(&config, &bucket, &key, 900)?

    let queue = sqs.queue_url(&config, &string_from("jobs"))?
    sqs.send(&config, &queue, &body)?

    let password = secretsmanager.get(&config, &string_from("prod/db"))?

ความผิดพลาดคือ `aws.Error` ซึ่งมี `status`, `code` ของ AWS (เช่น `NoSuchKey`) และข้อความ `aws.retryable(&error)` บอกว่า request เดิมอาจสำเร็จในภายหลังได้หรือไม่ ไม่มีอะไรถูกส่งซ้ำเอง เพราะข้อความอาจถูกส่งไปแล้วแม้จะไม่มีคำตอบกลับมา

@@code@@

@@code@@

item ของ DynamoDB คือ `json.Value` ในรูปแบบที่ DynamoDB ใช้:

@@code@@

@@code@@

บริการที่ไม่มี module ให้เรียกด้วย `aws.send` หรือ `aws.json_call`

**ขีดจำกัด** request แต่ละตัวถูกส่งผ่าน connection ของตัวเอง จึงเสียค่า TLS handshake ทุกครั้ง object ของ S3 ถูก put และ get ทั้งก้อนโดยเก็บในหน่วยความจำ ขาเข้าไม่เกิน 64 MiB เว้นแต่จะเพิ่มค่า `most` ของการตั้งค่า; ไม่มีการ upload เป็นส่วน ๆ และไม่มี streaming endpoint ที่กำหนดเองจะถูกใช้กับทุกบริการ การ sign ถูกเปรียบเทียบกับตัวอย่างที่ AWS เผยแพร่และกับ `botocore` แล้ว ส่วนบริการต่าง ๆ เปรียบเทียบกับ moto; **ยังไม่เคยรันอะไรกับ AWS จริง**

## `std/net`

`listen(host, port)` ให้ `Listener` และ `accept(listener, wait)` ให้ connection ถัดไปของมัน; `connect(host, port, wait)` ให้ connection ไปยังชื่อหรือ address `Conn` เป็นทั้ง `Reader` และ `Writer` เวลารอมีหน่วยเป็น nanosecond และค่าต่ำกว่าศูนย์หมายถึงไม่มีสิ้นสุด สำหรับ `connect` เวลารอนับแยกต่อแต่ละ address ของชื่อ ค่าต่ำกว่าศูนย์ปล่อยให้ระบบกำหนด และเวลาที่ใช้หา address ไม่ถูกนับ ทั้ง `Listener` และ `Conn` ถูกปิดเมื่อเจ้าของจบ

การอ่านและเขียนรอได้ไม่มีสิ้นสุด เว้นแต่จะตั้งเวลาไว้: `read_within(conn, length)` ให้เวลารวมเท่านั้นกับการอ่านทั้งหมดนับจากนี้ หลังจากนั้นการอ่านจะ fail ด้วย error ที่ `timed_out(error)` เป็นจริง; `write_within(conn, length)` ทำแบบเดียวกันกับการเขียน ค่าที่น้อยกว่าหนึ่ง microsecond ถือว่าไม่มีเวลาเลย: `read_within(conn, 1)` ทำให้การอ่านรับสิ่งที่มีอยู่แล้วโดยไม่รอ server ต้องตั้งค่าเหล่านี้ ไม่อย่างนั้น client ที่ไม่ส่งอะไรมาจะถือ thread ไว้ตลอดไป

`inherited_listener()` คือ `Listener` บน socket ที่โปรแกรมแม่เปิดไว้และส่งต่อมาให้ อย่างที่ systemd ทำกับ socket unit: การเรียกแต่ละครั้งได้หนึ่งตัว ตามลำดับที่ `LISTEN_FDS` นับไว้ ถ้า `LISTEN_PID` ระบุ process นี้; descriptor ที่ไม่ใช่ TCP socket ที่กำลัง listen ถูกข้ามไป และดูอย่างมาก 16 ตัว ได้ `Option.None` ถ้าไม่มี และเมื่อให้ครบทุกตัวแล้ว โปรแกรมแม่ถือ socket เหล่านั้นไว้ระหว่างที่โปรแกรมถูก restart ดังนั้นคนที่เชื่อมต่อเข้ามาในช่วงนั้นจะรอ ไม่ถูกปฏิเสธ; `serve_turns` และ `net/http` ที่ทำงานบน socket นี้จะไม่รับ connection ใหม่เมื่อมีการเรียก `stop` แล้ว และปล่อยไว้ให้โปรแกรมตัวถัดไป `inherited_on(port)` ให้ตัวถัดไปบนพอร์ตนั้น โปรแกรมที่ต้องถูกแทนที่โดยไม่มีโปรแกรมแม่แบบนี้ใช้ [`std/service`](#stdservice)

@@code@@

`listen_local(path)` listen บนไฟล์ของเครื่องนี้ ไม่ใช่บนเครือข่าย (socket ชนิด `AF_UNIX`) และ `connect_local(path)` ต่อไปยังไฟล์แบบนั้น เฉพาะผู้ใช้ที่รันโปรแกรมและผู้ดูแลเครื่องเท่านั้นที่ต่อได้ ไฟล์ถูกลบเมื่อ listener จบ; ไฟล์ที่โปรแกรมซึ่งถูก kill ทิ้งไว้จะถูกแทนที่; path ยาวได้ไม่เกิน 103 byte

`lookup(name)` ให้ address ของชื่อ `udp(host, port)`, `send_to` และ `receive` ใช้กับ packet `serve(listener, handler, most)` คือสิ่งที่ใช้สร้าง server: หนึ่ง thread ต่อทุก connection โดยมีขีดจำกัดว่าเปิดพร้อมกันได้กี่ตัว connection ถูกนับจนกว่าจะถูกปิด; ขณะที่มีการเรียก handler รันอยู่ `most` ตัว แม้จะมี connection เปิดอยู่น้อยกว่านั้น connection ถัดไปจะรอให้ตัวหนึ่งจบก่อน `handler` เป็น `Bound<fn(Conn)>` และทุก thread เป็นเจ้าของร่วมของมัน: state ของมันอ่านได้อย่างเดียว และสิ่งที่ connection ต่าง ๆ เปลี่ยนร่วมกันต้องเป็น `sync.Mutex` หรือ `sync.Atomic` ใน state นั้น loop ที่ accept และ thread ทั้งหมดเขียนด้วย NEXUS บน `std/task`; `stop()` ทำให้ `serve` return เมื่อ connection ที่เปิดอยู่จบหมดแล้ว flag ที่มันตั้งเป็น flag เดียวของทั้งโปรแกรม และถูกล้างเมื่อ server return ดังนั้นโปรแกรมที่รัน server มากกว่าหนึ่งตัวให้จบ server เหล่านั้นด้วย `task.stop` บน group ของ task ของพวกมันแทน

`quiet(conn)` บอกว่า connection ที่เก็บไว้ใช้ภายหลังยังใช้ได้หรือไม่: มันยังเปิดอยู่ และไม่มีอะไรเข้ามาที่ยังไม่ได้อ่าน สำหรับ module ที่วาง layer ทับบน connection อย่างที่ `std/crypto/tls` ทำ มี `number`, `settling` และ `error_of`; `encrypted(conn)` บอกว่ามี layer แบบนั้นอยู่หรือไม่

`write_part(conn, bytes, from, wait)` เขียน `bytes` ตั้งแต่ตำแหน่ง `from` เป็นต้นไปเท่าที่ connection รับได้ หลังจากรอให้มันรับได้ไม่เกิน `wait` nanosecond และบอกว่าเขียนไปเท่าไร ถ้า `wait` เป็น 0 จะไม่รอเลย

`serve_turns(listener, turn, fresh, most, idle)` เหมือน `serve` แต่ใช้สำหรับ connection ที่มักเงียบหรือช้า: connection ถือ thread เฉพาะตอนที่มีงานให้ทำ `turn` เป็น `Bound<fn(&mut Conn, &mut S, On) -> Turn>` ซึ่งถูกเรียกพร้อมสิ่งที่ server เก็บไว้ให้ connection นั้น คือ `S` ที่ function `fresh` สร้างขึ้นตอน connection เข้ามา และพร้อมข้อมูลว่า turn กำลังรันที่ไหน:

- `On.Loop`: บน thread ที่เฝ้า socket ทั้งหมด (สำหรับ mail ที่ connection จำนวนมากมีพร้อมกัน จะรันบนหนึ่งใน thread จำนวนไม่กี่ตัวที่อยู่ข้าง ๆ) เมื่อมี byte เข้ามา มีที่ว่างให้เขียน ถึงเวลาที่ connection นั้นตั้งไว้ หรือมีข้อความถูก post ถึงมัน turn แบบนี้ต้องไม่รอ และต้องไม่รันอะไรที่อาจทำให้ต้องรอ เพราะ connection อื่นรอมันอยู่ระหว่างนั้น ให้อ่านเท่าที่มีอยู่ หรือเขียนเท่าที่ใส่ได้
- `On.Thread`: บน thread ของตัวเอง ซึ่ง connection ใหม่ได้ทันที และ connection อื่นได้เมื่อ turn บน loop คืน `Turn.Thread`

สิ่งที่ turn คืนบอกว่า connection จะเป็นอย่างไรต่อ: `Turn.Wait` ให้มันรอโดยไม่ใช้ thread จนกว่าจะมีอะไรให้อ่าน นานไม่เกิน `idle` nanosecond (0 หรือน้อยกว่า: ไม่มีสิ้นสุด); `Turn.WaitUntil(time)` สำหรับสิ่งที่ต้องมาภายในเวลาหนึ่งของ `time.steady` ซึ่งเมื่อถึงเวลานั้นมันจะได้ turn แม้ไม่มีอะไรเข้ามา; `Turn.WaitOrStop(time)` คือ `WaitUntil` สำหรับ connection ที่มีงานต้องทำให้จบเมื่อ server หยุด; `Turn.WaitToWrite(time)` รอจนกว่ามันจะรับ byte เพิ่มได้ หรือจนถึงเวลานั้น; `Turn.Thread` ซึ่งคืนจาก loop ให้ thread กับมัน; `Turn.Beside(work)` ซึ่งคืนจาก thread ทำ `work` ซึ่งเป็น `Bound<fn()>` บน thread นั้นขณะที่ connection ว่างอยู่ แล้วให้ turn ถัดไปกับมันที่นั่น หรือถ้างานใช้เวลาเกินหนึ่งหรือสอง millisecond ก็ให้ loop เป็นตัวให้ turn กับมันไประหว่างนั้น; `Turn.Close` ปิดมัน turn ที่ fail หรือ `fresh` ที่ fail จะปิด connection ของตัวเอง พร้อมบรรทัด `turn failed: ...` บน stderr แล้ว server ทำงานต่อ `open_connections()` นับ connection ที่เปิดอยู่ และ `busy_connections()` นับตัวที่มี thread อยู่ตอนนี้; `queued_requests()` นับ request ที่รอ handler อยู่ในคิวของ `net/http2` `stop()` มีผลกับ server ทุกตัวของโปรแกรม และตัวถัดไปที่เริ่มหลังจากทุกตัว return แล้วจะรันตามปกติ เมื่อ `serve_turns` ถูกหยุด ผู้ที่เชื่อมต่อเข้ามาแล้วยังได้ turn และผู้ที่มาทีหลังถูกปฏิเสธ; connection ที่รออ่านอยู่จะถูกปิด; turn ที่กำลังรันจะทำจนจบ และตัวที่รอเขียนจะได้รับบริการจนถึงเวลาของมัน ส่วนตัวที่รอด้วย `Turn.WaitOrStop` จะไม่ถูกปิด: มันจะได้ turn ซึ่งใน turn นั้น `stopping()` เป็นจริง ไปจนกว่า turn หนึ่งจะคืน `Turn.Close` และ server จะ return หลังจากนั้นเท่านั้น

@@code@@

@@code@@

**การส่งไปยัง connection ที่รออยู่** connection ของ `serve_turns` ให้ mailbox ได้ ซึ่ง task ใดก็ post เข้าไปได้; การ post ปลุก connection ขึ้นมาทำ turn บน loop และระหว่างนั้นไม่มี thread ใดรอมันอยู่ เมื่อมี connection ตั้งแต่ 256 ตัวขึ้นไปมี mail พร้อมกัน turn ของพวกมันจะถูกแบ่งให้ thread ไม่เกิน 8 ตัว และ loop กลับไปดู socket ของมัน `mailbox(most)` สร้าง mailbox ที่มี byte รออยู่ได้ไม่เกิน `most`, `sender(&box)` ให้ปลายด้านที่ task ใช้ post, `same(&sender)` ให้ปลายแบบนั้นเพิ่มอีกตัว และ `attach(conn, box)` ซึ่งเรียกใน turn จะมอบ mailbox ให้ connection ใน turn ของมัน connection หยิบสิ่งที่ถูก post ด้วย `take_mail(conn)` ได้เป็น `List<Shared<String>>` ตามลำดับที่ post แล้วเขียนออกไปตามที่ protocol ของมันต้องการ; server ไม่เขียนให้

`post(&sender, message)` ไม่มีวันรอ; `post_within(&sender, message, time)` รอให้มีที่ว่างนานไม่เกินเท่านั้น หรือไม่จำกัดเมื่อเป็น 0 สำหรับ task ที่สร้างข้อความเร็วกว่าที่ client อ่าน ได้ false ถ้าข้อความไม่ได้เข้าคิว: mailbox จะเก็บเกินกว่าที่เก็บได้ หรือมันถูกปิดแล้ว `post_shared` ส่งข้อความสำเนาเดียวให้หลาย mailbox `finish(&sender)` บอกว่าจะไม่มีอะไรมาอีก หลังจากนั้น `mail_ended(conn)` จะเป็นจริงเมื่อหยิบไปหมดแล้ว mailbox ถูกปิดพร้อมกับ connection ของมัน ไม่ว่า connection จะจบแบบไหน และ mailbox ที่ไม่มี connection รับไปจะถูกปิดเมื่อเจ้าของจบ; `attach` เป็น false และ mailbox ถูกปิด สำหรับ connection ที่ไม่มี loop ของ `serve_turns` ให้บริการ

protocol ที่ส่งข้อความของหลาย mailbox บน connection เดียว อย่าง HTTP/2 ต้องเก็บ mailbox ตัวอื่นไว้เอง: `also_wake(conn, &box)` ทำให้การ post เข้า `box` ปลุก connection ด้วย, `take_from(&box)` หยิบสิ่งที่ถูก post เข้าไป และ `box_ended(&box)` คือ `mail_ended` ของมัน `also_wake` ให้ false ถ้า connection ไม่มี mailbox จาก `attach`

**connection ที่โปรแกรมเปิดเอง** มี turn ได้เหมือนกัน: `drive(conn, kept, turn)` รัน turn บน task ที่เรียกมัน จนกว่าตัวใดตัวหนึ่งจะบอก `Turn.Close` หรือ task ถูกขอให้หยุด `turn` ได้ connection กับ `kept` แล้วบอกว่าต่อไปเป็นอะไร เหมือน turn ของ `serve_turns` ถ้ามี mailbox task อื่นก็ปลุกมันได้ ตัวนี้จึงมีไว้สำหรับ client ของ protocol ที่ส่ง request ของ task หลายตัวบน connection เดียว

มีกฎสองข้อสำหรับ turn ของ connection ที่มี mailbox turn บน loop ที่เกิดจากข้อความจะไม่มีอะไรให้อ่าน จึงต้องอ่านแบบมีเวลากำกับ (`read_within`) และมันต้องหยิบ mail ของมันก่อนคืน `Turn.Wait`; ขณะที่มันยังมีของของตัวเองที่ต้องเขียนอยู่ จะปล่อย mail ไว้หยิบทีหลังก็ได้

@@code@@

@@code@@

## `std/net/http`

handler คือ function จาก request ไปเป็น response ในรูป `fn(&mut http.Request) -> http.Response` ส่งให้ server ในรูป `bound(function)` หรือ `bind(state, function)` เมื่อมันมี state ของตัวเอง ซึ่งทุก thread อ่านได้และไม่มีตัวไหนเปลี่ยนได้ `text`, `respond`, `json_response` และ `status_only` สร้าง response; `header`, `query_value` และ `param` อ่าน request

router เก็บ handler ตาม method และ path ใน pattern นั้น `:name` รับหนึ่งส่วนของ path และ `*name` ที่อยู่ท้ายสุดรับส่วนที่เหลือทั้งหมด; route แรกที่เข้ากันจะถูกเลือก; path ที่ไม่เข้ากับ route ใดเลยได้ 404 และ path ที่เข้ากันได้เฉพาะกับ method อื่นได้ 405

@@code@@

@@code@@

การเปิดให้บริการ ให้ส่ง handler ให้ `run` พร้อม listener และขีดจำกัดของ server:

    match net.listen(&string_from("127.0.0.1"), 8080) {
        Result.Ok(listener) => http.run(listener, handler, http.limits()),
        Result.Err(error) => print(&error.message),
    }

`run` return เมื่อมีการเรียก `net.stop()` ไม่ว่าจาก handler หรือจาก `std/service` และ connection ที่เปิดอยู่จบหมดแล้ว สิ่งที่ถูกถามไว้ก่อนหน้านั้นได้รับคำตอบ connection ที่ไม่มี request ถูกเก็บไว้เป็นเวลา `drain_time` ของขีดจำกัด คือหนึ่งวินาที เพราะ client อาจส่ง request ถัดไปมาในวินาทีนั้นพอดี; คำตอบของ request สุดท้ายบอก `Connection: close` และ client ที่ได้ยินจะไปถามบน connection อื่น client ที่ส่งมาพอดีตอนที่เวลานั้นหมดจะเสีย request ไป เหมือนกับ server ของ HTTP/1.1 ทุกตัวที่ปิด connection ที่เงียบ `drain_time` เป็น 0 จะปิด connection แบบนี้ทันที connection ที่ไม่ส่งอะไรมาเป็นเวลา 5 millisecond หลังได้คำตอบ จะถูกพักไว้โดยไม่ใช้ thread จนกว่าจะส่งมาอีก (`park_after`) ดังนั้น connection เงียบจำนวนมากเสียแค่หน่วยความจำ ไม่เสีย thread request ที่มาถึงแค่บางส่วนก็รอแบบเดียวกัน รวมถึงคำตอบที่ client ไม่รับไปในทันที ดังนั้น client ที่ส่งหรืออ่านช้าก็ไม่ถือ thread เช่นกัน thread ที่เฝ้า socket เป็นคนอ่าน request แบบนี้และเขียนคำตอบแบบนี้เอง และจะใช้ thread ก็ต่อเมื่อ request มาครบแล้ว สำหรับ handler ของมัน เวลาของ header และของ body ของ request และเวลาของการเขียนคำตอบ นับจากตอนที่แต่ละอย่างเริ่ม และค่า 0 หรือน้อยกว่าคือไม่จำกัด body แบบ chunk มีบรรทัดต่อจาก chunk สุดท้ายได้ 8 KiB และมี framing ได้ 16 KiB บวก 8 byte ต่อทุก byte ของ body `limits()` ให้ 8 KiB สำหรับ header ของ request, 1 MiB สำหรับ body, 10 วินาทีสำหรับให้ header มาครบ, 30 สำหรับ body, 60 สำหรับ connection ที่ไม่มี request, 30 สำหรับเขียนคำตอบ และ 1024 connection พร้อมกัน; แต่ละค่าเป็น field ที่ตั้งได้ `batch` ซึ่งเป็น 0 ถ้าไม่ตั้ง มีไว้สำหรับ client ที่ส่ง request ถัดไปก่อนได้คำตอบของอันก่อน: server เก็บคำตอบไว้ได้ไม่เกินจำนวน byte นี้แล้วส่งพร้อมกัน ตราบที่ request ถัดไปมาครบอยู่แล้ว ซึ่งใช้งานระบบน้อยลงหลายเท่า คำตอบจึงต้องรอ handler ของ request ที่ตามหลัง เป็นเวลาหนึ่ง millisecond บวก handler ที่กำลังรันอยู่ตอนนั้น ดังนั้นปล่อยไว้ที่ 0 ถ้า client ส่ง request ที่เร็วไว้หน้า request ที่ช้าและต้องการคำตอบแรกก่อน request ที่เกินขีดจำกัดข้อใดข้อหนึ่งได้ 431, 413 หรือ 408 และ connection ถูกปิด; connection ที่เกินจำนวน connection จะถูกปิดโดยไม่มีคำตอบ target ที่ยาวเกิน 4096 byte ได้ 414 ไม่ว่าขีดจำกัดจะตั้งไว้เท่าไร `examples/http/server.nx` เป็น server ทั้งตัว และ `examples/service` เป็น server ที่มี token

server อ่าน body ได้ทั้งแบบระบุความยาวและแบบ chunk, ตอบ `Expect: 100-continue`, เปิด connection ค้างไว้ และรับ request ที่ถูกส่งมาก่อนได้คำตอบของ request ก่อนหน้า request ที่มีทั้งความยาวและ chunk, ที่มีความยาวสองค่าไม่ตรงกัน หรือที่มีการจบบรรทัดที่ไม่ใช่ `\r\n` จะถูกปฏิเสธ: สิ่งเหล่านี้คือวิธีทำให้ผู้อ่านตัวหนึ่งเห็น request ถัดไปต่างจากอีกตัว สิ่งที่ handler ใส่ลงใน header จะเริ่ม header ตัวที่สองไม่ได้

ฝั่ง client: `get(client, url)`, `post_json(client, url, value)` และ `fetch(client, method, url, headers, body)` ส่งหนึ่ง request ผ่าน connection ของตัวเอง และให้ response ไม่ว่า status จะเป็นอะไรตั้งแต่ 200 ขึ้นไป ไม่มีการตาม redirect คำตอบที่มี status ต่ำกว่า 100 ไม่ใช่ HTTP และถือเป็น error `client()` รอ 30 วินาทีในแต่ละขั้น และรับคำตอบขนาดได้ถึง 16 MiB client ตัวนี้รับเฉพาะ `http://`; ส่วนของ `std/net/https` รับทั้งสองแบบ

**สิ่งที่มันไม่ทำ** TLS อยู่ใน `std/net/https` ส่วน HTTP/2 อยู่ใน `std/net/http2` และเมื่อใช้ TLS อยู่ใน `std/net/https2` ทั้งหมดอยู่ด้านล่าง `deploy/Caddyfile` มีตัวอย่างการวาง proxy ไว้ข้างหน้า ซึ่งขอและต่ออายุ certificate ให้ได้ด้วย

**handler ที่ fail** (`assert` ที่ไม่ผ่าน, index เกินช่วง และกรณีอื่น ๆ ของ `task.attempt`) จะถูกตอบด้วย 500 และสาเหตุถูกเขียนไปที่ stderr เป็น `handler failed: ...` ไม่ได้ส่งให้ client สิ่งที่ handler ถืออยู่ถูกปล่อยคืน ส่วน connection และ server ทำงานต่อ mutex ที่มันถืออยู่จะถูกทำเครื่องหมาย เหมือนใน `std/sync`

**คำตอบที่ส่งไปขณะที่กำลังสร้าง** `http.streamed(status, content_type, box)` ตอบด้วยส่วนหัวทันที ส่วน body ตามมาภายหลัง: สิ่งที่ task post ไปยัง sender ของ `box` ซึ่งเป็น mailbox ของ `std/net` จะออกไปหา client ตามลำดับที่ post ข้อความละหนึ่ง chunk จนกว่าจะเรียก `net.finish` หลังจากนั้น connection ไปต่อที่ request ถัดไปของมัน `http.events(box)` เป็นแบบเดียวกันสำหรับ server-sent events ตามที่ `EventSource` ของ browser อ่าน และ `http.event(name, data)` คือข้อความของ event หนึ่งตัว ไม่มี thread ใดรอ stream ขณะที่ไม่มีอะไรถูก post เข้าไป ดังนั้น client หนึ่งหมื่นตัวที่ฟังอยู่จึงเสียแค่ socket และหน่วยความจำ `net.post` เป็น false เมื่อ client ไปแล้ว หรือเมื่อ mailbox จะเก็บเกินกว่าที่เก็บได้ แล้วโปรแกรมเป็นคนตัดสินใจว่าจะทำอย่างไรกับ client นั้น `http.trailers(&mut response)` ให้ที่สำหรับ header ที่ไปหลัง body ซึ่ง `http.add_trailer(&trailers, name, &value)` เติมได้ทุกเมื่อก่อน `net.finish` บน HTTP/1.1 client จำนวนมากทิ้งมันไป

@@code@@

@@code@@

client ที่ไม่อ่านจะถูกคุมด้วย `write_time` เหมือนคำตอบทั่วไป stream ที่เงียบไม่ถูกปิดเพราะว่าง; stream ของ `events` จะได้บรรทัด comment หลังจากเงียบไป `beat_time` (30 วินาที) เพื่อให้ตรวจพบ client ที่ไปแล้ว และให้ proxy รักษา connection ไว้ `net.stop` จบ stream ของ `events` ด้วย chunk สุดท้าย และ `EventSource` เชื่อมต่อใหม่ได้เอง; คำตอบอื่นที่ถูกส่งตามที่ถูก post มีเวลา `write_time` ให้ไปถึงจุดจบ แล้วจึงถูกตัดโดยไม่มี chunk สุดท้าย client จึงเห็นว่ามันยังไม่จบ client แบบ HTTP/1.0 ได้ body แบบไม่มี chunk ซึ่งจบด้วยการจบของ connection และ `HEAD` ได้เฉพาะส่วนหัว ขีดจำกัดเวลาของ middleware ครอบคลุม handler ไม่ครอบคลุม stream และ access log มีบรรทัดของมันเมื่อ handler return มีแค่ `run` และ `run_over` ที่ส่งคำตอบแบบนี้ได้; `serve` ซึ่งไม่มี loop จะตอบ 500 stream นับเป็น connection เหมือนตัวอื่นต่อค่า `connections` ของขีดจำกัด ซึ่งคือ 1024

protocol อื่นที่ไม่ใช่ HTTP รับ connection ไปดูแลต่อได้ด้วย `switch_protocols(response, turn)`: server ส่งส่วนหัวของ `response` พร้อม status 101 และนับจากนั้นทุก turn ของ connection คือการเรียก `turn` ซึ่งเป็น `Bound<fn(&mut net.Conn, &mut String, net.On) -> net.Turn>` พร้อม byte ที่มาถึงแล้วและยังไม่ถูกใช้ ซึ่ง `turn` เอาออกเมื่อใช้ไป และพร้อมข้อมูลว่ามันรันที่ไหน เหมือนใน `net.serve_turns` การเรียกครั้งแรกอยู่บน thread `std/net/websocket` สร้างอยู่บนสิ่งนี้ `secure(request)` บอกว่า request มาทาง TLS หรือไม่

## `std/net/https`

server และ client ตัวเดิมบน TLS แยกเป็น module ของตัวเองเพื่อให้โปรแกรมที่ไม่ใช้มันไม่ต้องมี OpenSSL ฝั่ง server รับ listener, handler และขีดจำกัดแบบเดียวกับ `http.run` พร้อมการตั้งค่าที่ `tls.server` สร้าง:

    let config = tls.server(&chain, &key)?
    https.run(listener, http.handler(router), http.limits(), config)

connection รอโดยไม่ใช้ thread เหมือนภายใต้ `http.run` และ handshake ของมันต้องเสร็จภายใน `head_time` ฝั่ง client คือ `get(client, url)` และ `fetch(client, method, url, headers, body)` สำหรับ URL แบบ `https://` หรือ `http://`; `fetch_with(&config, ...)` รับการตั้งค่าของตัวเอง สำหรับ root ที่ระบบไม่รู้จัก

    let answer = https.get(&http.client(), &string_from("https://example.com/"))?
    print(answer.status)

## `std/net/http2`

server ของ `std/net/http` สำหรับ client ที่พูด HTTP/2 และบนพอร์ตเดียวกันสำหรับตัวที่พูด HTTP/1.1: handler, router และ middleware ชุดเดียวกัน ส่งให้ `run` อีกตัว ตัว protocol เป็นงานของไลบรารี C ชื่อ nghttp2 โปรแกรมที่ import module นี้จึงต้องมีมัน พร้อม header และ `pkg-config` (`libnghttp2-dev` บน Debian); โปรแกรมอื่นไม่ต้องมี

    let mut router = http.router()
    http.route(&mut router, "GET", "/hello", bound(hello))
    http2.run(listener, http.handler(router), http2.limits())

ตัวนี้ไม่มี TLS ซึ่งไม่มี browser ตัวไหนพูด HTTP/2 แบบนั้น มันมีไว้สำหรับ client ที่รู้อยู่แล้วว่า server พูด HTTP/2 และอยู่ในเครือข่ายที่ไว้ใจได้ หรืออยู่บนเครื่องเดียวกัน: proxy, service อื่น, `curl --http2-prior-knowledge` byte แรก ๆ ของ connection บอกว่ามันพูด version ไหน; ตัวที่พูด HTTP/1.1 ได้คำตอบเหมือนที่ `http.run` ตอบ รวมถึง WebSocket `examples/http2/server.nx` เป็น server ที่ครบทั้งตัว

request ของ connection เดียวกันได้รับคำตอบเคียงกันไป และคำตอบออกไปเมื่อพร้อม ไม่ว่าอะไรจะมาก่อน thread ที่อ่าน request มาเป็นตัวเรียก handler; ถ้าตัวหนึ่งใช้เวลาเกินหนึ่งหรือสอง millisecond connection จะทำงานต่อโดยไม่มี thread นั้น และ request ที่อยู่ข้างหลังได้ task ตัวละหนึ่ง handler ที่ fail จะถูกตอบด้วย 500 และ request อื่นของ connection ทำงานต่อ connection ที่เงียบไปนาน `park_after` ไม่ถือ thread `http.streamed` และ `http.events` ใช้ได้ หลายตัวบน connection เดียวก็ได้ ส่วน `http.switch_protocols` ซึ่งรวมถึง WebSocket จะถูกตอบด้วย 500: HTTP/2 ไม่มีสิ่งนี้ สิ่งที่ client ส่งมาเป็น `:authority` คือ header `host`

`limits()` ให้ขีดจำกัดของ `http.limits()` สำหรับแต่ละ request ใน field `each` และขีดจำกัดที่มีเฉพาะ HTTP/2 ต้องใช้ server เปลี่ยน field ที่ต้องการได้:

| Field | ค่าเริ่มต้น | จำกัดอะไร |
|---|---:|---|
| `each` | `http.limits()` | header, body, เวลารอ และจำนวน connection เหมือนบน HTTP/1.1 |
| `streams` | 100 | request ของหนึ่ง connection ในเวลาเดียวกัน; handler ที่ยังทำงานให้ request ซึ่ง client เลิกรอแล้วก็ถูกนับด้วย |
| `handlers` | 1024 | handler ที่ทำงานพร้อมกัน ของทุก connection รวมกัน; request ถัดไปรอ |
| `bodies` | 8 MiB | body ของหนึ่ง connection ที่อยู่ใน server พร้อมกัน; request ที่เกินจะถูกปฏิเสธ และ client ส่งใหม่ได้ |
| `resets`, `resets_second` | 1000, 33 | จำนวน request ของ connection ที่ถูก reset ได้ก่อนที่ connection จะถูกจบ และจำนวนที่เพิ่มให้ในแต่ละวินาที |
| `early` | ไม่มี | request ไหนไปถึง handler ก่อนที่ body จะมาถึง ซึ่ง `http.body` อ่านต่อ (ด้านล่าง) |
| `overhead` | 1 MiB | byte ที่ไม่ได้ขออะไร เช่น `PING`: connection ถูกจบเมื่อ client ส่งมามากกว่า 8 เท่าของค่านี้รวมกับ header และ body |

คำตอบถูกเก็บไว้จนกว่า client จะรับไป นานไม่เกิน `write_time` หรือนานกว่านั้นตราบที่ connection รับไปอย่างน้อย 1 MiB ในแต่ละ `write_time` ดังนั้น client ตัวเดียวที่ขอมากและอ่านน้อย ทำให้มีคำตอบค้างในหน่วยความจำได้ถึง `streams` ชุด server ที่มีคำตอบขนาดใหญ่ให้ส่งด้วย `http.streamed` หรือลด `streams` ลง

`net.stop` บอก client ทุกตัวไม่ให้ถามเพิ่มบน connection นี้ และตอบสิ่งที่ยังเข้ามาจนกว่า client จะแสดงว่ารู้แล้ว หรือเป็นเวลา `each.drain_time` (หนึ่งวินาที) จากนั้นบอก client ว่า request ไหนเป็นตัวสุดท้าย ปล่อยให้ handler ที่กำลังทำงานทำจนจบ และส่งคำตอบของมันออกไป; request ที่เริ่มมาแล้วมาต่อจนจบได้ stream ของ `events` จบลง สิ่งที่ดำเนินไปโดยไม่มีจุดจบของตัวเอง คือคำตอบอื่นที่ถูกส่งตามที่ถูก post และ body ที่ handler อ่านตามที่มันมา ถูกตัดหลัง `each.write_time`

**body ที่อ่านไปพร้อมกับที่มันเข้ามา** `early` คือ function ที่ถูกถามเมื่อ header ของ request มาถึงแล้วแต่ body ยังไม่มา ตัวที่มันตอบว่าใช่ handler ถูกเรียกทันทีใน task ของตัวเอง และอ่าน body ด้วย `http.body(request)` ซึ่งเป็น `io.Reader` ระหว่างที่ client ส่ง โดย client ส่งได้เร็วเท่าที่มันถูกอ่านเท่านั้น:

    fn is_upload(request: &http.Request) -> bool {
        string_eq(&request.path, &string_from("/upload"))
    }

    let mut limits = http2.limits()
    limits.early = Option.Some(bound(is_upload))

    // in the handler
    let mut body = http.body(request)
    let mut piece = string_new()
    while body.read(&mut piece, 65536)? > 0 {
        // use the piece
        piece = string_new()
    }

การอ่านแต่ละครั้งรอไม่เกิน `each.body_time` หรือตามที่ `http.body_within(&mut body, time)` บอก โดย 0 คือไม่จำกัด error คือการรอที่นานเกินไป (`net.timed_out`) หรือส่วนที่เหลือที่จะไม่มาแล้ว `each.body` ไม่จำกัด body แบบนี้ handler จึงนับเองและหยุดเมื่อพอแล้ว `http.body` ใช้กับ request ที่มาครบแล้วได้ด้วย และบน HTTP/1.1 ซึ่งทุกตัวมาแบบนั้น

**gRPC** ต้องใช้สิ่งนี้กับ `http.trailers` เพราะ status ของการเรียกไปหลังคำตอบ `examples/http2/grpc.nx` ตอบการเรียกทั้งสี่แบบด้วยโค้ดที่เขียนเอง ที่นี่ไม่มี protobuf

**client** มี connection เดียวต่อหนึ่ง server และ request ของทุก task วิ่งเคียงกันบน connection นี้ ใส่มันใน `Shared` เพื่อส่งให้หลาย task:

    let client = http2.client(http2.client_options())
    let answer = http2.get(&client, &string_from("http://10.0.0.7:8080/hello"))?

`get(client, url)` และ `fetch(client, method, url, headers, body)` ให้คำตอบทั้งก้อน เหมือนของ `std/net/http` client ตัวนี้ใช้กับ server ที่ไม่มี TLS ซึ่งรู้อยู่แล้วว่าพูด HTTP/2; สำหรับ `https://` มี `https2.client` อยู่ด้านล่าง server เป็นคนบอกเองว่ารับ request พร้อมกันได้กี่ตัว ตัวที่เกินรอคิว เมื่อ client จบ connection ของมันถูกปิด และสิ่งที่ยังรออยู่ได้ error

error ที่ `untouched(&error)` เป็น true บอกว่า server ยังไม่ได้ทำอะไรกับ request จึงส่งซ้ำได้ไม่ว่ามันจะขออะไร `fetch` ทำให้แล้ว ได้ถึงเก้าครั้งในหนึ่งถึงสามวินาที; request อื่นถูกส่งครั้งเดียว

`client_options()` ให้ค่าเหล่านี้:

| Field | ค่า | คืออะไร |
|---|---|---|
| `wait` | 30 วินาที | สำหรับการเชื่อมต่อ และอีกเท่ากันสำหรับ request พร้อมคำตอบ; 0 คือไม่จำกัด |
| `most` | 16 MiB | body ของคำตอบที่ `get` และ `fetch` ให้ |
| `head` | 64 KiB | header ของคำตอบ นับเพิ่ม 32 byte ต่อตัว |
| `idle_time` | 45 วินาที | connection ที่ไม่มี request อยู่ถูกเก็บไว้นานเท่าไร |
| `ping_after` | 0 คือไม่ใช้ | เมื่อ server ที่ยังมี request ต้องตอบเงียบไปนานเท่านี้ มันถูกถามว่ายังอยู่หรือไม่ และเมื่อเงียบอีกเท่ากัน connection ถูกเลิกใช้ |

**body ที่ส่งไปพร้อมกับที่สร้าง และคำตอบที่อ่านไปพร้อมกับที่มันเข้ามา**: `open` เริ่ม call แบบนี้ และทั้งสองฝั่งเดินพร้อมกันได้

    let box = net.mailbox(65536)
    let to = net.sender(&box)
    let call = http2.open(&client, "POST", &url, &headers, box)?
    net.post_within(&to, message, 10 * time.SECOND)
    net.finish(&to)
    let mut response = http2.answer(call)?
    let after = http.trailers(&mut response)
    let mut body = http.answer_body(&mut response)
    // read `body` to its end, and then
    let fields = http.trailer_fields(&after)

request จบด้วย `net.finish` แม้ตัวที่ไม่มี body ก็ตาม server ส่งได้เร็วเท่าที่มีการอ่าน body เท่านั้น โดยล่วงหน้าได้ 4 MiB ใครที่ปล่อย call, คำตอบ หรือ body ก่อนถึงจุดจบ ถือว่าจบ call นั้น และ server ได้รับแจ้ง นี่คือสิ่งที่การเรียกแบบ gRPC ต้องใช้; `tests/grpc/client.nx` ทำทั้งสี่แบบด้วยโค้ดที่เขียนเอง

**สิ่งที่มันไม่ทำ** ลำดับความสำคัญ (priority) และ push; client ไม่ตาม redirect และเปิด connection เดียวต่อหนึ่ง server `docs/33-http2.md` บอกว่าขีดจำกัดแต่ละตัวมาจากไหน ตรวจอะไรไปแล้ว และผลวัดเทียบกับ Go

## `std/net/https2`

server ตัวเดียวกันบน TLS ซึ่งเป็นทางที่ browser พูด HTTP/2 มันรับค่าที่ `tls.server` สร้าง เหมือนที่ `https.run` ทำ และเป็น module ของตัวเอง เพื่อให้เฉพาะโปรแกรมที่ใช้ทั้งสองอย่างต้องมี OpenSSL และ nghttp2:

    let config = tls.server(&chain, &key)?
    https2.run(listener, http.handler(router), http2.limits(), config)

handshake เป็นตัวตัดสิน version (ALPN): client ที่เสนอ `h2` ได้คำตอบเป็น HTTP/2 ส่วนตัวที่เสนอ HTTP/1.1 หรือไม่เสนออะไรได้ HTTP/1.1 บนพอร์ตเดียวกัน ถ้า cipher เป็นของ TLS 1.2 ที่ RFC 9113 ห้ามใช้กับ HTTP/2 client จะได้ HTTP/1.1 handshake ต้องเสร็จภายใน `each.head_time` WebSocket ใช้ได้ เพราะ browser เปิด connection แบบ HTTP/1.1 ให้มัน `examples/http2/tls.nx` เป็น server ที่ครบทั้งตัว พร้อมคำสั่งสร้าง certificate สำหรับเครื่องนี้

client คือตัวของ `std/net/http2` สำหรับ URL แบบ `https://` และใช้กับ function ของ module นั้น มันเสนอทั้งสอง version ใน handshake server ที่มีแค่ HTTP/1.1 ถูกถามด้วยแบบนั้นโดย `get` และ `fetch` โดยใช้ connection ใหม่ทุก request:

    let client = https2.client(http2.client_options())
    let answer = http2.get(&client, &string_from("https://example.com/"))?

`client()` เชื่อ root ของระบบ; `client_with(options, config)` รับค่าที่ `tls.client` สร้าง พร้อม root ของตัวเองหรือ certificate ที่จะแสดง `examples/http2/client.nx` ขอหลายหน้าพร้อมกัน

## `std/net/websocket`, `std/net/wss`

WebSocket (RFC 6455) บน server ของ `std/net/http` handler ตอบ request ด้วย socket และนับจากนั้น function ของโปรแกรมจะได้รับข้อความแต่ละข้อความของ client สิ่งที่โปรแกรมเก็บไว้ให้ socket หนึ่งตัวคือค่าชนิดข้อมูลของโปรแกรมเอง ซึ่ง function นั้นแก้ได้; ไม่ต้องใช้ lock เพราะ event ของ socket ตัวเดียวกันมาทีละตัว บน thread

@@code@@

@@code@@

สองบรรทัดสุดท้ายออกไปที่ stderr บรรทัดละหนึ่ง handshake ที่ถูกปฏิเสธเพราะคนที่ขอเข้ามา

มันให้บริการด้วย `http.run` หรือด้วย `https.run` สำหรับ `wss://` `examples/chat` เป็น chat server ทั้งตัวที่มีห้อง

**สิ่งที่โปรแกรมทำ** `sockets(options, authenticate)` สร้างครั้งเดียว `accept(sockets, request, state, on)` ตอบหนึ่ง request `on` ถูกเรียกด้วย `Event.Open` แล้วตามด้วย `Event.Text` (ซึ่งเป็น UTF-8) และ `Event.Binary` แต่ละตัว ภายใน `on` นั้น `send` นำข้อความเข้าคิวให้ client ตัวนี้, `close(socket, code, reason)` จบ socket, `user` บอกว่าเป็นใคร และ `sender` ให้ค่าที่ task ใดก็ใช้ส่งถึงมันได้ (`post`, `shut`) เมื่อ server หยุด client แต่ละตัวได้รับแจ้งด้วย close code 1001 และมีเวลาสองวินาทีให้จบฝั่งของตัวเอง; มันอาจเชื่อมต่อใหม่ ไปยัง server อื่นหรือ version ถัดไปของตัวนี้ ไม่มี event สำหรับการจบ: connection จบได้โดยไม่มี turn สิ่งที่รันไม่ว่าจะจบแบบไหนคือ `Drop` ของ `state`

`text` และ `binary` สร้าง `Message` และ socket ไม่รับอย่างอื่น ดังนั้นจะไม่มี string ของผู้ใช้คนหนึ่งหลุดไปถึง client อื่นในรูป byte ของ protocol เพราะความผิดพลาด message หนึ่งตัวใช้กับ socket กี่ตัวก็ได้ ข้อความของ `text` ต้องเป็น UTF-8

**สิ่งที่ปลอดภัยเว้นแต่โปรแกรมจะกำหนดเป็นอย่างอื่น** แต่ละบรรทัดคือ field ของ `Options`

| เรื่อง | ค่าเริ่มต้น |
|---|---|
| หน้าเว็บไหน (`Origin`) | เฉพาะที่อยู่ในรายการที่ให้กับ `options` โดยเปรียบเทียบทั้งค่า; `null` ไม่เคยได้ client ที่ไม่ใช่ browser ไม่ส่ง `Origin` มา และจะได้เข้าเฉพาะเมื่อใช้ `without_origin` |
| ใคร | `authenticate` ถูกเรียกตอน handshake; ถ้าไม่ได้อะไรหมายถึง 401 มันถูกเรียกอีกทุก 30 นาที (`recheck`) ด้วย request เดิม ซึ่งไม่ได้เก็บ body ไว้ และ socket ที่มันไม่ระบุชื่อผู้ใช้ของมันอีกแล้วจะถูกปิดด้วย 1008 ชื่อว่างคือ socket ที่ไม่มีผู้ใช้ |
| การ logout | โปรแกรมจบ session แล้วเรียก `shut_user`: socket ทุกตัวของผู้ใช้ถูกปิดด้วย 1008, handshake ของผู้ใช้คนนั้นที่กำลังดำเนินอยู่ถูกปฏิเสธ และสิ่งที่ client ของเขาส่งมาแล้วแต่โปรแกรมยังไม่ได้รับแจ้ง จะไม่ถูกแจ้ง |
| TLS | connection จากเครื่องอื่นต้องใช้ TLS (403) เว้นแต่ใช้ `without_tls` ถ้าอยู่หลัง proxy ให้ระบุ address ของมันใน `proxies` แม้ proxy จะอยู่บนเครื่องเดียวกัน: จากนั้นมันจึงถูกเชื่อเมื่อบอกว่า `X-Forwarded-Proto: https` และ request ที่ส่งต่อมาโดย proxy ที่ไม่ได้ระบุชื่อไว้จะถูกปฏิเสธ |
| จำนวน socket | 10 ต่อผู้ใช้หนึ่งคน (`per_user`) และ 100 ต่อ address หนึ่ง (`per_address`) เกินกว่านั้นได้ 429 address ของ client ที่อยู่หลัง proxy ที่ระบุชื่อไว้อ่านจาก `X-Forwarded-For` |
| ขนาดของข้อความ | 64 KiB (`message`) รู้ได้จากส่วนหัวของ frame ก่อนจะเก็บ byte ของมัน (1009) |
| อัตรา | 100 ข้อความในคราวเดียว และอีก 100 ในแต่ละนาที (`rate`, `burst`; `rate` เป็น 0 คือไม่จำกัด) เกินกว่านั้นได้ 1008 อัตรานี้นับต่อผู้ใช้ รวมทุก socket ของเขาและหลังการเชื่อมต่อใหม่ ข้อความหนึ่งนับเพิ่มอีกหนึ่งต่อทุก 4 KiB หลังจากส่วนแรก; ping ถูกนับ ส่วน close ไม่ถูกนับ |
| client ที่เงียบ | ส่ง ping หลังผ่านไป 30 วินาที (`ping`) และปิดถ้าอีก 30 วินาทีไม่มีอะไรมา |
| client ที่ช้า | ข้อความที่เริ่มแล้วต้องมาครบภายใน 30 วินาที (`message_time`); สิ่งที่กำลังส่งต้องถูกรับไปภายใน 30 (`write_time`); มีของรอได้ 1 MiB (`waiting`) และระหว่างนั้นไม่มีการอ่านอะไร |
| ชิ้นส่วน | ข้อความหนึ่งมาได้ไม่เกิน 128 ชิ้น และเพิ่มได้อีกหนึ่งชิ้นต่อทุก 16 byte ของมัน เกินกว่านั้นได้ 1008 |

เวลาของ client ไม่เดินขณะที่ function ของโปรแกรมกำลังทำงานให้มัน frame ที่ผิด protocol ปิด socket ด้วย 1002, ข้อความที่ไม่ใช่ UTF-8 ปิดด้วย 1007 ทันทีที่ byte ผิดเข้ามา และ function ที่ fail ปิดด้วย 1011 พร้อมหนึ่งบรรทัดบน stderr handshake แต่ละครั้งที่ถูกปฏิเสธเพราะคนที่ขอเข้ามา (401, 403, 429) และ socket แต่ละตัวที่ถูกปิดเพราะสิ่งที่ client ของมันทำ จะได้หนึ่งบรรทัดบน stderr ซึ่งมี code, address และผู้ใช้ และไม่เคยมีเนื้อหาของข้อความ

**สิ่งที่ยังเป็นหน้าที่ของโปรแกรม**: password, cookie หรือ token ถูกต้องหรือไม่; ผู้ใช้ทำอะไรกับข้อความแต่ละอันได้บ้าง; รูปร่างของสิ่งที่มัน parse; การไม่ใส่ token ใน query ซึ่งจะไปโผล่ใน log

**สิ่งที่ server ไม่ทำ** ไม่มีการบีบอัด และไม่มี extension อื่น ไม่มี WebSocket บน HTTP/2

`tests/autobahn/run.sh` รันชุด test Autobahn กับ server ของ module นี้ และ `tests/autobahn/run-client.sh` รันกับ client ของมัน

### ฝั่ง client

`connect(url, options)` เปิด socket ไปยัง server บน connection ของตัวเอง ให้ task ที่เรียกมัน การเรียกเหล่านี้รอ เหมือนของ `std/net`

@@code@@

@@code@@

`receive(client, wait)` ให้สิ่งถัดไป: `Text` (ซึ่งเป็น UTF-8), `Binary`, `Closed` พร้อม code และเหตุผลของ server (1005 ถ้ามันไม่ได้ให้ code) หรือ `Nothing` เมื่อหมดเวลารอ; ส่วนของข้อความที่มาถึงแล้วถูกเก็บไว้สำหรับการเรียกครั้งถัดไป ค่าต่ำกว่าศูนย์คือรอไม่จำกัด และ 0 คือรับเท่าที่มีอยู่ โปรแกรมที่มีเรื่องของตัวเองจะส่งระหว่างนั้นให้เวลารอสั้น ๆ การเรียกนี้ยังเป็นตัวตอบ ping ของ server ด้วย โปรแกรมที่ส่งอย่างเดียวจึงต้องเรียกมันเป็นระยะ

`client_send` รอจนกว่า connection รับข้อความไปแล้ว และ `client_close(client, code, reason)` บอกว่า client จบ socket ทั้งสองไม่รอคำตอบ: เรียก `receive` จนได้ `Closed` เพื่อรับสิ่งที่ server ยังจะพูด `Client` ที่ถูก drop ปิด connection ของมันโดยไม่มี frame ของ close

**`wss://`** เปิดด้วย `std/net/wss` ซึ่งเป็น module ของตัวเอง โปรแกรมที่ไม่ใช้จึงไม่ต้องมี OpenSSL: `wss.connect(url, options)` และ `wss.connect_with(&config, url, options)` สำหรับ root ที่ระบบไม่รู้จัก certificate ของ server และชื่อของมันถูกตรวจ `websocket.connect` ปฏิเสธ URL แบบนี้ และ `open_over(conn, url, options)` ซึ่งทำ handshake บน connection ที่มีอยู่แล้ว ก็ปฏิเสธบน connection ที่ไม่มี TLS

| field ของ `ClientOptions` | สิ่งที่ `client_options` ให้ |
|---|---|
| `headers`: ส่งไปกับ handshake เช่น `Authorization` หรือ `Origin` ตัวที่เป็น header ของ handshake เอง หรือมี control byte อยู่ข้างใน ถือเป็น error | ไม่มี |
| `message`: ข้อความใหญ่ที่สุดของ server เห็นได้จากหัวของ frame ก่อนจะเก็บ byte ของมัน (1009) | 1 MiB |
| `wait`: สำหรับการเชื่อมต่อ และอีกครั้งสำหรับ handshake | 30 วินาที |
| `write_time`: เวลาที่ server ใช้รับสิ่งที่เขียนได้นานที่สุด | 30 วินาที |

ไม่ไว้ใจ server คำตอบที่ไม่ใช่ 101, ไม่ใช่คำตอบของ handshake นี้ (`Sec-WebSocket-Accept`) หรือตกลงใช้ extension หรือ protocol ที่ไม่มีใครขอ เป็น error ของ `connect` frame ที่มี mask, bit ที่สงวนไว้, opcode ที่ไม่มีความหมาย, control frame ที่ถูกแบ่งหรือยาวเกิน, ส่วนของข้อความที่ผิดลำดับ และ close ที่ผิดรูป จบ socket ด้วย 1002 และข้อความที่ไม่ใช่ UTF-8 ด้วย 1007: `receive` ให้ error ที่บอกว่าเป็นข้อไหน connection ที่จบโดยไม่มี close ก็เป็น error เช่นกัน task ที่ถูกขอให้หยุดได้ error ซึ่ง `net.stopped` เป็นจริง

**สิ่งที่ client ไม่ทำ** ไม่เชื่อมต่อใหม่เอง ไม่ตาม redirect และไม่เสนอ subprotocol หรือการบีบอัด

## `std/net/pubsub`

ห้องตามชื่อ เพื่อส่งหนึ่งข้อความถึงหลายคน ห้องไม่รู้จัก protocol ใดเลย: สมาชิกคือชื่อ กับ function ที่ส่งข้อความไปถึงเขา `websocket.delivery(socket)` คือ function นั้นสำหรับ socket; โปรแกรมเขียนของตัวเองสำหรับ server-sent events หรือสำหรับ task

ห้องต่าง ๆ ถูกสร้างพร้อม function ที่บอกว่าใครทำอะไรได้ และไม่มีห้องแบบที่ไม่มี function นี้ มันถูกถามทุกครั้งที่มีการ join และทุกครั้งที่มีการ publish

@@code@@

@@code@@

`join(rooms, topic, name, deliver)` ให้ `Subscription` หรือไม่ให้อะไรถ้าโปรแกรมปฏิเสธ สมาชิกออกจากห้องเมื่อ `Subscription` ถูกทำลายค่า (drop) ดังนั้นจึงเก็บมันไว้นานเท่าที่ต้องการให้สมาชิกอยู่: ใน state ของ socket ของเขา การเขียนทับมัน (`seat.room = Option.None`) ทำให้ออกจากห้องทันที; `Subscription` ที่การเรียกคืนมาแล้วไม่มีอะไรเก็บไว้ จะถูกทำลายค่าตอนจบ block เท่านั้น ห้องที่ไม่มีสมาชิกจะหายไป

`publish(rooms, topic, name, message)` ถามก่อน แล้วจึงส่งข้อความให้สมาชิกทุกคน และบอกว่ามีกี่คนที่รับ `announce` คือการส่งของ server เอง และไม่ต้องถามใคร สมาชิกทุกคนได้รับข้อความของห้องในลำดับเดียวกัน `members` บอกว่ามีใครอยู่ และ `expel(rooms, topic, name)` เอาผู้ใช้ที่อาจไม่มีสิทธิ์อยู่ตรงนั้นแล้วออกไป

`deliver` ถูกเรียกขณะที่ห้องถูกถืออยู่ ซึ่งเป็นสิ่งที่รักษาลำดับไว้: มันนำเข้าคิวแล้ว return และไม่เรียกอะไรของ module นี้ สมาชิกที่ function ของเขาตอบ `false` จะถูกเอาออก; สำหรับ socket ซึ่งรับได้ไม่เกิน `waiting` byte นั้น `delivery` จะให้มันได้รับสิ่งที่รออยู่ แล้วปิดด้วย 1008 เพื่อให้ client ของมันเชื่อมต่อใหม่ แทนที่จะทำงานต่อโดยมีข้อความขาดหายไปบางช่วง function ที่ fail ก็ถูกเอาออกเช่นกัน พร้อมหนึ่งบรรทัดบน stderr และห้องทำงานต่อ: คนอื่นได้รับข้อความ และคนที่ publish ไม่ fail ทั้งหมดนี้อยู่บนเครื่องเดียว

## `std/net/http/middleware`

middleware รับ handler แล้วให้ handler ที่ทำบางอย่างก่อนหรือหลังมัน จึงซ้อนกันได้: ตัวที่ระบุชื่อเป็นตัวแรกคือตัวแรกที่เห็น request และตัวสุดท้ายที่เห็นคำตอบของมัน

| Middleware | ทำอะไร |
|---|---|
| `request_id(next)` | ให้ id กับ request โดยใช้ `X-Request-Id` ของ request เองถ้าค่านั้นเป็นค่าธรรมดา และใส่ลงในคำตอบ |
| `access_log(next, logger)` | บรรทัด log สำหรับทุก request: method, path, status, จำนวน byte, เวลาที่ใช้, client, id |
| `secure_headers(next)` | header ที่บอก browser ว่าอย่าเดาชนิด อย่านำหน้าไปใส่ใน frame และอย่า cache คำตอบ |
| `cors(next, rules)` | บอก browser ว่าหน้าเว็บของเว็บไซต์อื่นหน้าไหนอ่านคำตอบได้; `cors_for(origin)` สร้างกฎสำหรับเว็บไซต์เดียว |
| `body_limit(next, most)` | 413 สำหรับ body ที่ยาวเกินกว่าที่ route รับ |
| `time_limit(next, most)` | การรอของ handler ที่อยู่ถัดเข้าไปจะยอมแพ้เมื่อผ่านไป `most` nanosecond นับจากตอนเริ่มการเรียก |
| `bearer(next, check)` | 401 เว้นแต่ `Authorization: Bearer <token>` มี token ที่ `check` ยอมรับ |
| `rate_limit(next, most, window)` | 429 สำหรับ address ของ client ที่ขอเกิน `most` ครั้งใน `window` |

@@code@@

@@code@@

`bearer` ไม่รู้อะไรเลยว่า token สร้างอย่างไร: `check` คือ function จาก token ไปเป็นคนที่ token นั้นเป็นตัวแทน สำหรับ JWT มันเรียก `jwt.verify` (ดู `packages/jwt` และ `examples/service`)

ไม่มีอะไรหยุด handler จากภายนอกได้ ดังนั้น `time_limit` จึงจำกัดสิ่งที่มันรอ เมื่อถึงขีดจำกัด `task.stopped()` จะเป็นจริง, การอ่านหรือเขียน connection จะ fail ด้วย error ที่ `net.stopped` เป็นจริง, `time.sleep` return, `sync.receive`, `sync.when` และ `task.join_or_stopped` ไม่ให้อะไร และ task ที่ handler เริ่มไว้ก็เห็นแบบเดียวกัน จากนั้น handler ก็ตอบตามที่มันตอบ จะเป็น 503 หรือสิ่งที่มีอยู่; คำตอบของมันไม่ถูกแทนที่ เพราะมันอาจเปลี่ยนแปลงอะไรบางอย่างไปแล้ว ซึ่ง client ได้รับแจ้งถึงสิ่งนั้น handler ที่คำนวณอย่างเดียวจะทำต่อไปจนกว่าจะถาม `task.stopped()` และ `task.join`, `task.wait` กับการรอภายใน C (SQLite ที่รอ lock) ไม่ดู flag นี้ ถ้ามีขีดจำกัดสองตัว ตัวที่ถึงก่อนมีผล

`rate_limit` แต่ละตัวมีตารางของ address 8192 ตัวของตัวเอง อยู่ใน `sync.Mutex` ที่ thread ของ server ใช้ร่วมกัน; ถ้ามี address มากกว่านั้นในเวลาเดียวกัน บาง address จะใช้ตัวนับร่วมกัน ซึ่งอาจปฏิเสธ client เร็วกว่าที่ควร และไม่มีวันปล่อยให้ผ่านเกิน address ที่ใช้คือ address ของ connection: ถ้าอยู่หลัง proxy จะเป็น address ของ proxy สำหรับ client ทุกราย และขีดจำกัดควรอยู่ใน proxy

## `std/net/http/compress`

`compress.gzip(next, compress.rules())` คือ middleware ที่บีบอัดคำตอบให้ client ซึ่ง `Accept-Encoding` ของมันรับ gzip แยกจาก `std/net/http/middleware` เพื่อให้โปรแกรมที่ไม่ใช้ไม่ต้องมี zlib ส่วน `rules()` คือ level 6 สำหรับ body ตั้งแต่ 1024 byte ขึ้นไป

@@code@@

@@code@@

ข้อความ, JSON, XML, JavaScript, YAML และ WebAssembly ถูกบีบอัด คำตอบจะถูกปล่อยไว้ตามเดิมถ้าส่งเป็นส่วน ๆ (`streamed`, `events`), เปลี่ยน protocol, มี status 204, 206 หรือ 304, มี `Content-Encoding`, `Content-Range` หรือ checksum ของ byte ของมัน หรือบีบแล้วไม่สั้นลง `ETag` แบบ strong จะกลายเป็นแบบ weak เมื่อ body ถูกบีบอัด handler ที่เปรียบเทียบ `If-None-Match` จึงต้องข้าม `W/` ส่วน `HEAD` มี header เหมือน `GET` พร้อมความยาวหลังบีบอัด

**อย่าบีบอัดคำตอบที่มีความลับและมีส่วนที่ทวนสิ่งที่มาจาก request** การเดาที่คล้ายความลับทำให้คำตอบแบบนั้นสั้นลง และความยาวมองเห็นได้จากภายนอก แม้ผ่าน TLS (การโจมตีนี้ชื่อ BREACH) เรียก `compress.leave(request)` ใน handler หรือครอบ middleware ไว้เฉพาะ route อื่น

## สิ่งที่ไม่มีในนี้

แผนใน `docs/24-production-plan.md` บอกว่าอะไรจะมาต่อไป: HTTP/3 (M7) และหลายเครื่อง (M12) ทั้งสองอย่างเมื่อมีคนต้องการ ในบรรดาสิ่งที่ผู้อ่านอาจมองหาในวันนี้: ไม่มีการพิมพ์แบบจัดรูปแบบนอกเหนือจาก `print` และ function กลุ่ม `string_push_...`, ไม่มี time zone แบบเรียกตามชื่อ, ไม่มีการ sort, ไม่มีวิธีจบ task ที่ไม่ดูว่าตัวเองถูกขอให้หยุดหรือไม่ ไม่มีวิธีเริ่มโปรแกรมอื่นนอกจาก version ถัดไปของตัวเอง ไม่มี gzip แบบทีละส่วน และไม่มี zstd หรือ brotli

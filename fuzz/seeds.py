#!/usr/bin/env python3
"""The inputs that each target of this directory starts from, and the
words of its format that changes are made with.

    python3 fuzz/seeds.py DIRECTORY

They are written under `DIRECTORY/<target>/`. They are made here and not
kept as files, since those of the databases are bytes of a protocol.
`scripts/fuzz.sh` runs this.
"""

import base64
import json
import os
import struct
import sys

EMPTY_LINE = "\r\n\r\n"


def b64(data):
    return base64.urlsafe_b64encode(data).rstrip(b"=").decode()


# ---- PostgreSQL ----

def message(kind, body):
    return kind + struct.pack(">i", len(body) + 4) + body


def text(value):
    return value.encode() + b"\0"


def row_description(columns):
    body = struct.pack(">h", len(columns))
    for name, type_number in columns:
        body += text(name) + struct.pack(">ihihih", 0, 0, type_number, -1, -1, 0)
    return message(b"T", body)


def data_row(values):
    body = struct.pack(">h", len(values))
    for value in values:
        body += struct.pack(">i", -1) if value is None else struct.pack(">i", len(value)) + value
    return message(b"D", body)


def postgres():
    ready = message(b"Z", b"I")
    described = message(b"1", b"") + message(b"2", b"")
    rows = described + row_description([("id", 20), ("name", 25)]) + data_row([b"1", b"Ann"]) + data_row([b"2", None])
    rows += message(b"C", text("SELECT 2")) + ready
    kinds = described + row_description([("yes", 16), ("half", 701)]) + data_row([b"t", b"0.5"])
    kinds += message(b"C", text("SELECT 1")) + ready
    bytea = described + row_description([("key", 17), ("small", 23)]) + data_row([b"\\x00ff", b"-5"])
    bytea += message(b"C", text("SELECT 1")) + ready
    error = message(b"E", b"S" + text("ERROR") + b"C" + text("23505") + b"M" + text("there already") + b"\0") + ready
    notice = message(b"N", b"M" + text("note") + b"\0") + message(b"S", text("TimeZone") + text("UTC"))
    copy = message(b"G", struct.pack(">bh", 0, 0))
    asks_scram = message(b"R", struct.pack(">i", 10) + text("SCRAM-SHA-256") + b"\0")
    goes_on = message(b"R", struct.pack(">i", 11) + b"r=abc,s=c2FsdA==,i=4096")
    proof = message(b"R", struct.pack(">i", 12) + b"v=c2lnbmF0dXJl")
    key_data = message(b"K", struct.pack(">ii", 7, 8))
    return {
        # An odd first byte: the client is let in first.
        "rows": b"\1" + rows + kinds,
        "kinds": b"\1" + notice + kinds + bytea,
        "bytea": b"\1" + bytea + error,
        "error": b"\1" + error + rows,
        "copy": b"\1" + copy + ready,
        # An even one: the rest is said from the start.
        "scram": b"\0" + asks_scram + goes_on + proof,
        "in": b"\0" + message(b"R", struct.pack(">i", 0)) + key_data + ready + rows,
        "refused": b"\0" + message(b"E", b"C" + text("28P01") + b"M" + text("no") + b"\0"),
    }


# ---- MySQL ----

def packet(number, body):
    return struct.pack("<I", len(body))[:3] + bytes([number]) + body


def lenenc(value):
    assert len(value) < 251
    return bytes([len(value)]) + value


def column(name, type_number, charset=45, flags=0):
    body = lenenc(b"def") + lenenc(b"d") + lenenc(b"t") + lenenc(b"t") + lenenc(name) + lenenc(name)
    return body + b"\x0c" + struct.pack("<HIBHBH", charset, 255, type_number, flags, 0, 0)


def ok(header=0):
    return bytes([header, 0, 0, 2, 0, 0, 0])


def exchange(columns, rows, parameters):
    """What a server says to a statement that is prepared and then run."""
    packets = [b"\0" + struct.pack("<IHHBH", 1, len(columns), parameters, 0, 0)]
    packets += [column(b"?", 253)] * parameters + columns
    out = b"".join(packet(1 + i, body) for i, body in enumerate(packets))
    packets = [bytes([len(columns)])] + columns + rows + [ok(0xfe)]
    return out + b"".join(packet(1 + i, body) for i, body in enumerate(packets))


def mysql():
    long, string, double, date, time_, newdecimal, blob, tiny, short, int24, float_ = 8, 253, 5, 12, 11, 246, 252, 1, 2, 9, 4
    plain = exchange(
        [column(b"id", long), column(b"name", string)],
        [b"\0\0" + struct.pack("<q", 1) + lenenc(b"Ann"), b"\0\x08" + struct.pack("<q", 2)], 1)
    # The first statement of the target has one parameter and the second
    # none, so each of these is given both ways.
    def dates(parameters):
        return exchange(
            [column(b"at", date), column(b"took", time_), column(b"ratio", double)],
            [b"\0\0" + b"\x0b" + struct.pack("<HBBBBBI", 2026, 12, 27, 1, 2, 3, 4)
             + b"\x0c" + struct.pack("<BIBBBI", 1, 2, 3, 4, 5, 6) + struct.pack("<d", 0.5)], parameters)

    def numbers(parameters):
        return exchange(
            [column(b"a", tiny), column(b"b", short), column(b"c", int24), column(b"d", float_),
             column(b"e", newdecimal), column(b"f", blob, 63), column(b"g", long, 45, 32)],
            [b"\0\0\0" + b"\xff" + struct.pack("<h", -2) + struct.pack("<i", 3) + struct.pack("<f", 1.5)
             + lenenc(b"1.25") + lenenc(b"\0\xff") + struct.pack("<Q", 2**64 - 1)], parameters)
    error = b"\xff" + struct.pack("<H", 1062) + b"#23000there already"
    as_text = b"\xff" + struct.pack("<H", 1295) + b"#HY000no"
    greeting = b"\x0a8.4.0\0" + struct.pack("<I", 1) + b"abcdefgh\0" + struct.pack("<HBHHB", 0x8200, 45, 2, 0x0108, 21)
    greeting += bytes(10) + b"ijklmnopqrst\0caching_sha2_password\0"
    switch = b"\xfemysql_native_password\0abcdefghijklmnopqrst\0"
    return {
        "rows": b"\1" + plain + dates(0),
        "dates": b"\1" + dates(1) + numbers(0),
        "numbers": b"\1" + numbers(1) + dates(0),
        "error": b"\1" + packet(1, error) + numbers(0),
        "as-text": b"\1" + packet(1, as_text) * 2 + packet(1, ok()),
        "in": b"\0" + packet(0, greeting) + packet(2, b"\x01\x03") + packet(3, ok()) + plain,
        "switch": b"\0" + packet(0, greeting) + packet(2, switch) + packet(4, ok()),
        "refused": b"\0" + packet(0, b"\xff" + struct.pack("<H", 1040) + b"#08004full"),
    }


# ---- the others ----

def json_text():
    return {
        "object": b'{"a":[1,-2.5e3,true,false,null],"b":{"c":"d\\n\\u0041\\ud83d\\ude00"}}',
        "deep": b"[[[[[[[[[[[[[[[[1]]]]]]]]]]]]]]]]",
        "numbers": b"[0,-0,9223372036854775807,-9223372036854775808,18446744073709551616,1e308,1e-308,0.1]",
        "text": '"a \\" \\\\ \\/ é"'.encode(),
    }


def http_request():
    host = "Host: x\r\n"
    return {
        "get": ("GET /a/b%20c?a=1+2&b=%41 HTTP/1.1\r\n" + host + "Connection: close" + EMPTY_LINE).encode(),
        "post": ("POST / HTTP/1.1\r\n" + host + "Content-Length: 5" + EMPTY_LINE + "hello").encode(),
        "chunked": ("POST / HTTP/1.1\r\n" + host + "Transfer-Encoding: chunked" + EMPTY_LINE
                    + "5;x=y\r\nhello\r\n1\r\n!\r\n0\r\nTrailer: t" + EMPTY_LINE).encode(),
        "url": b"https://user@[::1]:8443/path?q=1#part",
    }


def http_response():
    head = "HTTP/1.1 200 OK\r\n"
    return {
        "length": (head + "Content-Length: 5\r\nX-A: b" + EMPTY_LINE + "hello").encode(),
        "chunked": (head + "Transfer-Encoding: chunked" + EMPTY_LINE + "5\r\nhello\r\n0" + EMPTY_LINE).encode(),
        "close": (head + "Connection: close" + EMPTY_LINE + "to the end").encode(),
        "continue": ("HTTP/1.1 100 Continue" + EMPTY_LINE + head + "Content-Length: 0" + EMPTY_LINE).encode(),
        "none": ("HTTP/1.1 204 No Content" + EMPTY_LINE).encode(),
    }


def jwt_token():
    claims = json.dumps({"sub": "ann", "exp": 4102444800, "nbf": 1, "aud": ["a", "b"], "iss": "x"})
    keys = {"keys": [
        {"kty": "OKP", "crv": "Ed25519", "kid": "1", "use": "sig", "x": b64(bytes(range(32)))},
        {"kty": "EC", "crv": "P-256", "kid": "2", "x": b64(bytes(range(32))), "y": b64(bytes(range(32)))},
        {"kty": "RSA", "kid": "3", "alg": "RS256", "n": b64(b"\xc1" * 256), "e": "AQAB"},
    ]}
    return {
        "lines": ('{"alg":"HS256","typ":"JWT","kid":"k"}\n' + claims).encode(),
        "token": (b64(b'{"alg":"none"}') + "." + b64(claims.encode()) + ".c2ln").encode(),
        "set": json.dumps(keys).encode(),
        "rs256": ('{"alg":"RS256","kid":"3"}\n' + claims).encode(),
    }


def redis():
    return {
        "get": b"$5\r\nhello\r\n:2\r\n*2\r\n$1\r\na\r\n$1\r\nb\r\n*2\r\n$1\r\nf\r\n$1\r\nv\r\n",
        "nil": b"$-1\r\n-ERR no\r\n*-1\r\n*0\r\n",
        "nested": b"*2\r\n*1\r\n:1\r\n+OK\r\n",
        "message": b"$-1\r\n:1\r\n*0\r\n*0\r\n*0\r\n*3\r\n$7\r\nmessage\r\n$1\r\nc\r\n$1\r\nm\r\n",
    }


def aws_xml():
    return {
        "list": b"<R><Contents><Key>a&amp;b</Key></Contents><Key>&#x1F600;&#65;&lt;</Key></R>",
        "error": b"<Error><Code>NoSuchKey</Code><Key>k</Key></Error>",
    }


def words(*list_of):
    return ["".join(chr(b) if 32 <= b < 127 and b != 92 else "\\x%02x" % b for b in word.encode("latin-1")) for word in list_of]


TARGETS = {
    "json_text": (json_text, words('"', "\\u", "\\ud800", "\\udc00", "true", "false", "null", "[", "{", "}", "]", ":", ",", "1e999", "-", "0.")),
    "http_request": (http_request, words("GET ", "POST ", " HTTP/1.1\r\n", " HTTP/1.0\r\n", "\r\n", EMPTY_LINE, "Host: x\r\n",
                                         "Content-Length: ", "Transfer-Encoding: chunked\r\n", "Connection: ", "%", "%00",
                                         "0\r\n", "ffffffff\r\n", "http://", "https://", "[", "]", ":65536")),
    "http_response": (http_response, words("HTTP/1.1 ", "200 OK\r\n", "100 Continue\r\n\r\n", "\r\n", "Content-Length: ",
                                           "Transfer-Encoding: chunked\r\n", "0\r\n\r\n", "ffffffff\r\n", "999999999999999999999")),
    "jwt_token": (jwt_token, words(".", '"alg"', '"HS256"', '"kid"', '"exp"', '"nbf"', '"aud"', '"keys"', '"kty"', '"RSA"',
                                   '"EC"', '"OKP"', '"crv"', '"x"', '"y"', '"n"', '"e"', "1e999", "\n")),
    "postgres_server": (postgres, words("Z\x00\x00\x00\x05I", "T\x00\x00\x00", "D\x00\x00\x00", "C\x00\x00\x00", "E\x00\x00\x00",
                                        "R\x00\x00\x00", "SCRAM-SHA-256\x00", "\xff\xff\xff\xff", "\x7f\xff\xff\xff", "\x00\x00")),
    "mysql_server": (mysql, words("\xfe\x00\x00\x02\x00\x00\x00", "\x07\x00\x00\x01", "\xff\x15\x04#", "\xfb", "\xfc", "\xfd",
                                  "\xfe\xff\xff\xff\xff\xff\xff\xff\xff", "\xff\xff\xff", "caching_sha2_password\x00", "\x01\x04")),
    "redis_server": (redis, words("$", "*", ":", "+", "-", "\r\n", "-1", "999999999999", "*1\r\n", "message")),
    "aws_answer": (aws_xml, words("<Key>", "</Key>", "&amp;", "&#", "&#x", ";", "1114112", "10FFFF")),
}


def main():
    for target, (seeds, tokens) in TARGETS.items():
        directory = os.path.join(sys.argv[1], target)
        os.makedirs(os.path.join(directory, "seeds"), exist_ok=True)
        os.makedirs(os.path.join(directory, "kept"), exist_ok=True)
        for name, data in seeds().items():
            with open(os.path.join(directory, "seeds", name), "wb") as out:
                out.write(data)
        with open(os.path.join(directory, "tokens"), "w") as out:
            out.write("".join(token + "\n" for token in tokens))


if __name__ == "__main__":
    main()

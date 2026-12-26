// The service of the benchmark in Go, with its standard library only:
// what `examples/service` does for `GET /me`. A token signed with
// HS256 is checked (signature, `alg`, `exp`), the answer is JSON, each
// request gets an id, the headers of `secure_headers`, and a JSON line
// on standard error.
//
// It listens on this machine only, on the port in `PORT`, with the key
// in `JWT_KEY`.
package main

import (
	"crypto/hmac"
	"crypto/rand"
	"crypto/sha256"
	"encoding/base64"
	"encoding/hex"
	"encoding/json"
	"fmt"
	"net/http"
	"os"
	"strings"
	"time"
)

var key = []byte(os.Getenv("JWT_KEY"))

// Who the token stands for, if it is signed with the key and still good.
func subject(token string) (string, bool) {
	parts := strings.Split(token, ".")
	if len(parts) != 3 {
		return "", false
	}
	header, err := base64.RawURLEncoding.DecodeString(parts[0])
	if err != nil {
		return "", false
	}
	var head struct {
		Alg  string        `json:"alg"`
		Crit []interface{} `json:"crit"`
	}
	if json.Unmarshal(header, &head) != nil || head.Alg != "HS256" || head.Crit != nil {
		return "", false
	}
	given, err := base64.RawURLEncoding.DecodeString(parts[2])
	if err != nil {
		return "", false
	}
	mac := hmac.New(sha256.New, key)
	mac.Write([]byte(parts[0] + "." + parts[1]))
	if !hmac.Equal(given, mac.Sum(nil)) {
		return "", false
	}
	payload, err := base64.RawURLEncoding.DecodeString(parts[1])
	if err != nil {
		return "", false
	}
	var claims struct {
		Sub string   `json:"sub"`
		Exp *float64 `json:"exp"`
		Nbf *float64 `json:"nbf"`
	}
	if json.Unmarshal(payload, &claims) != nil {
		return "", false
	}
	now := float64(time.Now().Unix())
	if claims.Exp != nil && now >= *claims.Exp || claims.Nbf != nil && now < *claims.Nbf {
		return "", false
	}
	return claims.Sub, claims.Sub != ""
}

type line struct {
	Time   string `json:"time"`
	Level  string `json:"level"`
	Msg    string `json:"msg"`
	Method string `json:"method"`
	Path   string `json:"path"`
	Status int    `json:"status"`
	Bytes  int    `json:"bytes"`
	Micros int64  `json:"micros"`
	Remote string `json:"remote"`
	ID     string `json:"id"`
}

func main() {
	log := json.NewEncoder(os.Stderr)
	http.HandleFunc("/me", func(w http.ResponseWriter, r *http.Request) {
		start := time.Now()
		var random [8]byte
		rand.Read(random[:])
		id := hex.EncodeToString(random[:])
		status := http.StatusOK
		body := []byte("Unauthorized\n")
		h := w.Header()
		user, ok := subject(strings.TrimPrefix(r.Header.Get("Authorization"), "Bearer "))
		if r.Method != http.MethodGet || !ok {
			status = http.StatusUnauthorized
			h.Set("WWW-Authenticate", "Bearer")
			h.Set("Content-Type", "text/plain; charset=utf-8")
		} else {
			body, _ = json.Marshal(map[string]string{"user": user})
			h.Set("Content-Type", "application/json")
		}
		h.Set("X-Content-Type-Options", "nosniff")
		h.Set("X-Frame-Options", "DENY")
		h.Set("Referrer-Policy", "no-referrer")
		h.Set("Content-Security-Policy", "default-src 'none'; frame-ancestors 'none'")
		h.Set("Cache-Control", "no-store")
		h.Set("X-Request-Id", id)
		h.Set("Server", "go")
		h.Set("Content-Length", fmt.Sprint(len(body)))
		w.WriteHeader(status)
		w.Write(body)
		remote, _, _ := strings.Cut(r.RemoteAddr, ":")
		log.Encode(line{time.Now().UTC().Format(time.RFC3339), "info", "request", r.Method, r.URL.Path, status, len(body),
			time.Since(start).Microseconds(), remote, id})
	})
	if err := http.ListenAndServe("127.0.0.1:"+os.Getenv("PORT"), nil); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}

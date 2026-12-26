// The service of the benchmark in Go: what `examples/service` does for
// `GET /me`, `GET /notes/<id>`, and `POST /notes`. A token signed with
// HS256 is checked (signature, `alg`, `exp`), the answer is JSON, each
// request gets an id, the headers of `secure_headers`, and a JSON line
// on standard error. Everything is the standard library but the driver
// of SQLite, which Go does not have: `github.com/mattn/go-sqlite3`,
// under `database/sql` with its pool of connections and statements
// that are prepared once.
//
// It listens on this machine only, on the port in `PORT`, with the key
// in `JWT_KEY` and the database in the file `DATABASE`.
package main

import (
	"database/sql"
	"io"
	"strconv"

	_ "github.com/mattn/go-sqlite3"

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

type note struct {
	ID      int64  `json:"id"`
	Text    string `json:"text"`
	Created string `json:"created"`
}

// The same tables and settings as `examples/service/store.nx`.
func open(path string) (*sql.DB, error) {
	db, err := sql.Open("sqlite3", "file:"+path+"?_journal_mode=WAL&_foreign_keys=on&_synchronous=NORMAL&_busy_timeout=5000")
	if err != nil {
		return nil, err
	}
	db.SetMaxIdleConns(32)
	for _, statement := range []string{
		"CREATE TABLE IF NOT EXISTS users (name TEXT PRIMARY KEY, salt BLOB NOT NULL, key BLOB NOT NULL, rounds INTEGER NOT NULL) WITHOUT ROWID",
		"CREATE TABLE IF NOT EXISTS notes (id INTEGER PRIMARY KEY AUTOINCREMENT, owner TEXT NOT NULL REFERENCES users (name), text TEXT NOT NULL, created INTEGER NOT NULL)",
		"CREATE INDEX IF NOT EXISTS notes_of_owner ON notes (owner, id)",
		"INSERT OR IGNORE INTO users (name, salt, key, rounds) VALUES ('ann', x'00', x'00', 1)",
	} {
		if _, err := db.Exec(statement); err != nil {
			return nil, err
		}
	}
	return db, nil
}

func problem(message string) []byte {
	body, _ := json.Marshal(map[string]string{"error": message})
	return body
}

func main() {
	log := json.NewEncoder(os.Stderr)
	db, err := open(os.Getenv("DATABASE"))
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	find, err := db.Prepare("SELECT id, text, created FROM notes WHERE id = ? AND owner = ?")
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	add, err := db.Prepare("INSERT INTO notes (owner, text, created) VALUES (?, ?, ?)")
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	// What a route answers for a user whose token was taken.
	routes := map[string]func(r *http.Request, user string) (int, []byte){
		"GET /me": func(r *http.Request, user string) (int, []byte) {
			body, _ := json.Marshal(map[string]string{"user": user})
			return http.StatusOK, body
		},
		"GET /notes/": func(r *http.Request, user string) (int, []byte) {
			id, err := strconv.ParseInt(strings.TrimPrefix(r.URL.Path, "/notes/"), 10, 64)
			if err != nil {
				return http.StatusNotFound, problem("no such note")
			}
			var found note
			var created int64
			switch err := find.QueryRow(id, user).Scan(&found.ID, &found.Text, &created); err {
			case nil:
			case sql.ErrNoRows:
				return http.StatusNotFound, problem("no such note")
			default:
				return http.StatusInternalServerError, problem("the service failed")
			}
			found.Created = time.Unix(created, 0).UTC().Format(time.RFC3339)
			body, _ := json.Marshal(found)
			return http.StatusOK, body
		},
		"POST /notes": func(r *http.Request, user string) (int, []byte) {
			sent, err := io.ReadAll(io.LimitReader(r.Body, 64*1024))
			var given struct {
				Text *string `json:"text"`
			}
			if err != nil || json.Unmarshal(sent, &given) != nil {
				return http.StatusBadRequest, problem("the body is not JSON")
			}
			if given.Text == nil || len(*given.Text) == 0 || len(*given.Text) > 4000 {
				return http.StatusUnprocessableEntity, problem("`text` must be 1 to 4000 bytes")
			}
			now := time.Now().Unix()
			done, err := add.Exec(user, *given.Text, now)
			if err != nil {
				return http.StatusInternalServerError, problem("the service failed")
			}
			id, _ := done.LastInsertId()
			body, _ := json.Marshal(note{id, *given.Text, time.Unix(now, 0).UTC().Format(time.RFC3339)})
			return http.StatusCreated, body
		},
	}
	http.HandleFunc("/", func(w http.ResponseWriter, r *http.Request) {
		start := time.Now()
		var random [8]byte
		rand.Read(random[:])
		id := hex.EncodeToString(random[:])
		path := r.URL.Path
		if strings.HasPrefix(path, "/notes/") {
			path = "/notes/"
		}
		route := routes[r.Method+" "+path]
		status := http.StatusOK
		body := []byte("Unauthorized\n")
		h := w.Header()
		user, ok := subject(strings.TrimPrefix(r.Header.Get("Authorization"), "Bearer "))
		if route == nil {
			status = http.StatusNotFound
			body = []byte("Not Found\n")
			h.Set("Content-Type", "text/plain; charset=utf-8")
		} else if !ok {
			status = http.StatusUnauthorized
			h.Set("WWW-Authenticate", "Bearer")
			h.Set("Content-Type", "text/plain; charset=utf-8")
		} else {
			status, body = route(r, user)
			h.Set("Content-Type", "application/json")
			if status == http.StatusCreated {
				h.Set("Location", r.URL.Path+"/"+strings.TrimSuffix(strings.SplitN(string(body), ",", 2)[0][6:], "}"))
			}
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

// The server of the HTTP benchmark in Go, with the HTTP of its library:
// a goroutine for every connection. It listens on this machine only, on
// the port in the environment variable `PORT`, and answers
// `GET /hello?name=...` as `examples/http/server.nx` does.
package main

import (
	"fmt"
	"net/http"
	"os"
)

func main() {
	http.HandleFunc("/hello", func(w http.ResponseWriter, r *http.Request) {
		name := r.URL.Query().Get("name")
		if name == "" {
			name = "world"
		}
		body := "Hello, " + name + "!\n"
		w.Header().Set("Content-Type", "text/plain; charset=utf-8")
		w.Header().Set("Server", "go")
		w.Header().Set("Content-Length", fmt.Sprint(len(body)))
		w.Write([]byte(body))
	})
	if err := http.ListenAndServe("127.0.0.1:"+os.Getenv("PORT"), nil); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}

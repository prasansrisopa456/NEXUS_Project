// The side of Go in the measurement of HTTP/2 (`benchmarks/http2.py`):
// `net/http` and the gRPC library, as they are without any setting.
//
//	bench serve               GET /hello and POST /, as examples/http2/server.nx
//	bench serve-tls           the same over TLS (CERT, KEY)
//	bench serve-grpc          Say and Talk, as examples/http2/grpc.nx
//	bench ask <get|say|talk> <url> <connections> <tasks> <seconds>
//
// The servers listen on this machine only, on the port in `PORT`. `ask`
// prints how many a second, and the median, the 99th of 100, and the
// longest, in microseconds, as `client.nx` does.
package main

import (
	"context"
	"fmt"
	"io"
	"net"
	"net/http"
	"os"
	"strconv"
	"strings"
	"sync"
	"time"

	"google.golang.org/grpc"
	"google.golang.org/grpc/credentials/insecure"
	w "google.golang.org/protobuf/types/known/wrapperspb"
)

func must[T any](v T, err error) T {
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	return v
}

func pages() http.Handler {
	m := http.NewServeMux()
	m.HandleFunc("GET /hello", func(out http.ResponseWriter, in *http.Request) {
		name := in.URL.Query().Get("name")
		if name == "" {
			name = "world"
		}
		body := "Hello, " + name + "!\n"
		out.Header().Set("Content-Type", "text/plain; charset=utf-8")
		out.Header().Set("Content-Length", strconv.Itoa(len(body)))
		io.WriteString(out, body)
	})
	// The whole body first, as the server in NEXUS has it.
	m.HandleFunc("POST /", func(out http.ResponseWriter, in *http.Request) {
		body, err := io.ReadAll(in.Body)
		if err != nil {
			return
		}
		out.Header().Set("Content-Type", "application/octet-stream")
		out.Header().Set("Content-Length", strconv.Itoa(len(body)))
		out.Write(body)
	})
	return m
}

func say(_ any, ctx context.Context, read func(any) error, _ grpc.UnaryServerInterceptor) (any, error) {
	in := new(w.StringValue)
	return in, read(in)
}

func talk(_ any, s grpc.ServerStream) error {
	for {
		var in w.StringValue
		if err := s.RecvMsg(&in); err == io.EOF {
			return nil
		} else if err != nil {
			return err
		}
		if err := s.SendMsg(&in); err != nil {
			return err
		}
	}
}

var both = grpc.StreamDesc{StreamName: "Talk", Handler: talk, ServerStreams: true, ClientStreams: true}
var echo = grpc.ServiceDesc{
	ServiceName: "echo.Echo",
	HandlerType: (*any)(nil),
	Methods:     []grpc.MethodDesc{{MethodName: "Say", Handler: say}},
	Streams:     []grpc.StreamDesc{both},
}

func serve(kind string) error {
	listener := must(net.Listen("tcp", "127.0.0.1:"+os.Getenv("PORT")))
	switch kind {
	case "serve-grpc":
		s := grpc.NewServer()
		s.RegisterService(&echo, nil)
		return s.Serve(listener)
	case "serve-tls":
		return (&http.Server{Handler: pages()}).ServeTLS(listener, os.Getenv("CERT"), os.Getenv("KEY"))
	}
	s := http.Server{Handler: pages(), Protocols: new(http.Protocols)}
	s.Protocols.SetHTTP1(true)
	s.Protocols.SetUnencryptedHTTP2(true)
	return s.Serve(listener)
}

// One connection, and what asks once on it.
func asker(kind, url string) func() func() error {
	if kind == "get" {
		t := &http.Transport{Protocols: new(http.Protocols)}
		t.Protocols.SetUnencryptedHTTP2(true)
		c := &http.Client{Transport: t}
		return func() func() error {
			return func() error {
				r, err := c.Get(url)
				if err != nil {
					return err
				}
				defer r.Body.Close()
				if body, err := io.ReadAll(r.Body); err != nil || string(body) != "Hello, NEXUS!\n" {
					return fmt.Errorf("another answer: %q %v", body, err)
				}
				return nil
			}
		}
	}
	c := must(grpc.NewClient(strings.TrimPrefix(url, "http://"), grpc.WithTransportCredentials(insecure.NewCredentials())))
	return func() func() error {
		var s grpc.ClientStream
		if kind == "talk" {
			s = must(c.NewStream(context.Background(), &both, "/echo.Echo/Talk"))
		}
		return func() error {
			var out w.StringValue
			var err error
			if s == nil {
				err = c.Invoke(context.Background(), "/echo.Echo/Say", w.String("hello"), &out)
			} else if err = s.SendMsg(w.String("hello")); err == nil {
				err = s.RecvMsg(&out)
			}
			if err == nil && out.Value != "hello" {
				err = fmt.Errorf("another message: %q", out.Value)
			}
			return err
		}
	}
}

// Times in microseconds up to this; longer ones count as this.
const longest = 200000

func ask(kind, url string, connections, tasks int, wait time.Duration) {
	var group sync.WaitGroup
	var mutex sync.Mutex
	times := make([]int, longest+1)
	begun := time.Now()
	until := begun.Add(wait)
	for range connections {
		one := asker(kind, url)
		for range tasks / connections {
			group.Go(func() {
				once := one()
				own := make([]int, longest+1)
				for at := time.Now(); at.Before(until); {
					if err := once(); err != nil {
						must(0, err)
					}
					now := time.Now()
					own[min(now.Sub(at).Microseconds(), longest)]++
					at = now
				}
				mutex.Lock()
				defer mutex.Unlock()
				for i, n := range own {
					times[i] += n
				}
			})
		}
	}
	group.Wait()
	took := time.Since(begun)
	all := 0
	for _, n := range times {
		all += n
	}
	fmt.Printf("%.0f %d %d %d\n", float64(all)/took.Seconds(), place(times, all/2), place(times, all*99/100), place(times, all-1))
}

func place(times []int, rank int) int {
	for i, n := range times {
		if rank < n {
			return i
		}
		rank -= n
	}
	return longest
}

func main() {
	if len(os.Args) == 7 && os.Args[1] == "ask" {
		ask(os.Args[2], os.Args[3], must(strconv.Atoi(os.Args[4])), must(strconv.Atoi(os.Args[5])), must(time.ParseDuration(os.Args[6]+"s")))
		return
	}
	must(0, serve(os.Args[1]))
}

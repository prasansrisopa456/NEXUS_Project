// Servers of Go for tests/grpc/client.nx, which is a client of
// `std/net/http2`: `echo.Echo` with the gRPC library, and `net/http` with
// HTTP/2 over TLS and without it. scripts/test-grpc.sh runs it.
//
//	server <port> <file for the certificate>
//
// gRPC is on the port, TLS on the one after it, and HTTP/2 without TLS on
// the one after that.
package main

import (
	"context"
	"crypto/ecdsa"
	"crypto/elliptic"
	"crypto/rand"
	"crypto/tls"
	"crypto/x509"
	"encoding/pem"
	"fmt"
	"google.golang.org/grpc"
	w "google.golang.org/protobuf/types/known/wrapperspb"
	"io"
	"math/big"
	"net"
	"net/http"
	"os"
	"strconv"
	"strings"
	"sync/atomic"
	"time"
)

func must[T any](v T, err error) T {
	if err != nil {
		panic(err)
	}
	return v
}

// ---- gRPC ----

// How many calls of `Talk` a client has given up.
var cancelled atomic.Int64

func say(_ any, ctx context.Context, read func(any) error, _ grpc.UnaryServerInterceptor) (any, error) {
	var in w.StringValue
	if err := read(&in); err != nil {
		return nil, err
	}
	if in.Value == "how many were given up?" {
		return w.String(fmt.Sprint(cancelled.Load())), nil
	}
	return &in, nil
}

func repeat(_ any, s grpc.ServerStream) error {
	var in w.StringValue
	if err := s.RecvMsg(&in); err != nil {
		return err
	}
	for i := 0; i < 3; i++ {
		if i > 0 {
			time.Sleep(100 * time.Millisecond)
		}
		if err := s.SendMsg(&in); err != nil {
			return err
		}
	}
	return nil
}

func last(_ any, s grpc.ServerStream) error {
	var kept w.StringValue
	for {
		var in w.StringValue
		if err := s.RecvMsg(&in); err == io.EOF {
			return s.SendMsg(&kept)
		} else if err != nil {
			return err
		}
		kept.Value = in.Value
	}
}

func talk(_ any, s grpc.ServerStream) error {
	for {
		var in w.StringValue
		if err := s.RecvMsg(&in); err == io.EOF {
			return nil
		} else if err != nil {
			cancelled.Add(1)
			return err
		}
		if err := s.SendMsg(&in); err != nil {
			cancelled.Add(1)
			return err
		}
	}
}

var echo = grpc.ServiceDesc{
	ServiceName: "echo.Echo",
	HandlerType: (*any)(nil),
	Methods:     []grpc.MethodDesc{{MethodName: "Say", Handler: say}},
	Streams: []grpc.StreamDesc{
		{StreamName: "Repeat", Handler: repeat, ServerStreams: true},
		{StreamName: "Last", Handler: last, ClientStreams: true},
		{StreamName: "Talk", Handler: talk, ServerStreams: true, ClientStreams: true},
	},
}

// ---- net/http ----

func pages() http.Handler {
	m := http.NewServeMux()
	m.HandleFunc("/proto", func(out http.ResponseWriter, in *http.Request) { io.WriteString(out, in.Proto) })
	m.HandleFunc("/echo", func(out http.ResponseWriter, in *http.Request) {
		out.Header().Set("Trailer", "X-Count")
		n := must(io.Copy(out, in.Body))
		out.Header().Set("X-Count", fmt.Sprint(n))
	})
	m.HandleFunc("/big", func(out http.ResponseWriter, in *http.Request) {
		n := must(strconv.Atoi(in.URL.Query().Get("n")))
		io.WriteString(out, strings.Repeat("0123456789", n/10))
	})
	// An answer before the body has been read.
	m.HandleFunc("/refuse", func(out http.ResponseWriter, in *http.Request) { out.WriteHeader(413) })
	// The server ends the connection after this answer (`GOAWAY`).
	m.HandleFunc("/bye", func(out http.ResponseWriter, in *http.Request) {
		out.Header().Set("Connection", "close")
		io.WriteString(out, "bye")
	})
	m.HandleFunc("/cut", func(out http.ResponseWriter, in *http.Request) {
		io.WriteString(out, "some")
		out.(http.Flusher).Flush()
		panic(http.ErrAbortHandler)
	})
	m.HandleFunc("/hints", func(out http.ResponseWriter, in *http.Request) {
		out.Header().Set("Link", "</a.css>; rel=preload")
		out.WriteHeader(103)
		io.WriteString(out, "after the hints")
	})
	return m
}

func certificate(file string) tls.Certificate {
	key := must(ecdsa.GenerateKey(elliptic.P256(), rand.Reader))
	about := x509.Certificate{
		SerialNumber: big.NewInt(1), NotBefore: time.Now().Add(-time.Hour), NotAfter: time.Now().Add(24 * time.Hour),
		IPAddresses: []net.IP{net.IPv4(127, 0, 0, 1)}, IsCA: true, BasicConstraintsValid: true,
		KeyUsage: x509.KeyUsageDigitalSignature | x509.KeyUsageCertSign,
	}
	der := must(x509.CreateCertificate(rand.Reader, &about, &about, &key.PublicKey, key))
	if err := os.WriteFile(file, pem.EncodeToMemory(&pem.Block{Type: "CERTIFICATE", Bytes: der}), 0o644); err != nil {
		panic(err)
	}
	return tls.Certificate{Certificate: [][]byte{der}, PrivateKey: key}
}

func main() {
	port := must(strconv.Atoi(os.Args[1]))
	listen := func(more int) net.Listener { return must(net.Listen("tcp", fmt.Sprint("127.0.0.1:", port+more))) }
	calls := grpc.NewServer()
	calls.RegisterService(&echo, nil)
	first, second, third := listen(0), listen(1), listen(2)
	go calls.Serve(first)
	secure := http.Server{Handler: pages(), TLSConfig: &tls.Config{Certificates: []tls.Certificate{certificate(os.Args[2])}}}
	go secure.ServeTLS(second, "", "")
	plain := http.Server{Handler: pages(), Protocols: new(http.Protocols)}
	plain.Protocols.SetUnencryptedHTTP2(true)
	fmt.Println("listening")
	plain.Serve(third)
}

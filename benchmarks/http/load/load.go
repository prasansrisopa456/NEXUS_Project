// Sends requests to an HTTP server and counts how many it answers in a
// second.
//
//	load <port> <connections> <requests> <keep|new>
//
// Each connection is a goroutine that asks for `/hello?name=NEXUS` and
// reads the whole answer before it asks again. The environment can
// name another request: `LOAD_TARGET` is its path, `LOAD_TOKEN` a token
// sent as `Authorization: Bearer`, and `LOAD_EXPECT` the answer. With `keep` a connection
// stays open for all its requests; with `new` every request has a
// connection of its own. An answer that is not the expected text stops
// the program. It prints the number of requests in a second.
package main

import (
	"bufio"
	"fmt"
	"io"
	"net"
	"os"
	"strconv"
	"strings"
	"sync"
	"time"
)

var expected = "Hello, NEXUS!\n"

func fail(message string) {
	fmt.Fprintln(os.Stderr, "load:", message)
	os.Exit(1)
}

// One request on a connection that is open, and the whole answer to it.
func ask(conn net.Conn, reader *bufio.Reader, request []byte) {
	if _, err := conn.Write(request); err != nil {
		fail(err.Error())
	}
	status, err := reader.ReadString('\n')
	if err != nil {
		fail("no answer: " + err.Error())
	}
	if !strings.HasPrefix(status, "HTTP/1.1 200") {
		fail("the answer was " + strings.TrimSpace(status))
	}
	length := -1
	for {
		line, err := reader.ReadString('\n')
		if err != nil {
			fail(err.Error())
		}
		line = strings.TrimSpace(line)
		if line == "" {
			break
		}
		name, value, _ := strings.Cut(line, ":")
		if strings.EqualFold(name, "Content-Length") {
			length, _ = strconv.Atoi(strings.TrimSpace(value))
		}
	}
	if length != len(expected) {
		fail("the answer had the length " + strconv.Itoa(length))
	}
	body := make([]byte, length)
	if _, err := io.ReadFull(reader, body); err != nil {
		fail(err.Error())
	}
	if string(body) != expected {
		fail("the answer had the text " + string(body))
	}
}

func main() {
	if len(os.Args) != 5 {
		fail("usage: load <port> <connections> <requests> <keep|new>")
	}
	address := "127.0.0.1:" + os.Args[1]
	connections, _ := strconv.Atoi(os.Args[2])
	requests, _ := strconv.Atoi(os.Args[3])
	keep := os.Args[4] == "keep"
	how := "keep-alive"
	if !keep {
		how = "close"
	}
	target := "/hello?name=NEXUS"
	if value := os.Getenv("LOAD_TARGET"); value != "" {
		target = value
	}
	if value := os.Getenv("LOAD_EXPECT"); value != "" {
		expected = value
	}
	token := ""
	if value := os.Getenv("LOAD_TOKEN"); value != "" {
		token = "Authorization: Bearer " + value + "\r\n"
	}
	request := []byte("GET " + target + " HTTP/1.1\r\nHost: " + address + "\r\n" + token + "Connection: " + how + "\r\n\r\n")
	each := requests / connections
	var wait sync.WaitGroup
	start := time.Now()
	for c := 0; c < connections; c++ {
		wait.Add(1)
		go func() {
			defer wait.Done()
			var conn net.Conn
			var reader *bufio.Reader
			for i := 0; i < each; i++ {
				if conn == nil {
					var err error
					if conn, err = net.Dial("tcp", address); err != nil {
						fail(err.Error())
					}
					reader = bufio.NewReader(conn)
				}
				ask(conn, reader, request)
				if !keep {
					// The server closes first, so that the port of this
					// side is free at once for the next connection.
					if _, err := reader.ReadByte(); err != io.EOF {
						fail("the server did not close the connection")
					}
					conn.Close()
					conn = nil
				}
			}
			if conn != nil {
				conn.Close()
			}
		}()
	}
	wait.Wait()
	fmt.Printf("%.0f\n", float64(each*connections)/time.Since(start).Seconds())
}

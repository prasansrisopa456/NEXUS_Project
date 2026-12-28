// The client of `benchmarks/broadcast.py`.
//
//	load <port> <clients> <rounds> <warmup> [<rooms>]
//
// It opens `clients` streams of `GET /events` and prints `ready`. After
// a line on stdin it asks `GET /publish?n=<round>` once a round and
// takes the time until the first and until the last stream has the
// event of that round. A bystander asks `GET /hello` 2 ms after each
// publish, on a connection of its own. One line a round after the
// warm up: `round <first> <last> <bystander>`, in microseconds. Then
// `done`, and it keeps the streams open until another line on stdin.
//
// A stream that ends, a round that does not reach every stream within
// 30 seconds, and a server that says it posted to another number of
// streams than there are, each end it with an error.
//
// With `rooms`, the streams are WebSockets instead: client i opens
// `GET /ws?room=<i mod rooms>`, round r is published to room r mod rooms,
// and only the clients of that room are waited for. A message holds the
// same words as the data of an event, so both are found the same way.
package main

import (
	"bufio"
	"bytes"
	"fmt"
	"io"
	"net"
	"net/http"
	"os"
	"strconv"
	"sync"
	"syscall"
	"time"
)

func fail(format string, args ...any) {
	fmt.Fprintf(os.Stderr, "load: "+format+"\n", args...)
	os.Exit(1)
}

func dial(address string) net.Conn {
	conn, err := net.DialTimeout("tcp", address, 30*time.Second)
	if err != nil {
		fail("%v", err)
	}
	return conn
}

func request(conn net.Conn, target string) {
	if _, err := fmt.Fprintf(conn, "GET %s HTTP/1.1\r\nHost: localhost\r\n\r\n", target); err != nil {
		fail("%v", err)
	}
}

func answer(from *bufio.Reader) string {
	response, err := http.ReadResponse(from, nil)
	if err != nil {
		fail("%v", err)
	}
	body, err := io.ReadAll(response.Body)
	response.Body.Close()
	if err != nil || response.StatusCode != 200 {
		fail("status %d, %v", response.StatusCode, err)
	}
	return string(body)
}

// Reads one stream and notes when the event of each of its rounds has
// come.
func listen(conn net.Conn, held []byte, at []time.Time, came []sync.WaitGroup, room, rooms int) {
	part := make([]byte, 1024)
	for round := room; round < len(at); round += rooms {
		marker := []byte("data: " + strconv.Itoa(round) + " ")
		for {
			if found := bytes.Index(held, marker); found >= 0 {
				held = held[found+len(marker):]
				break
			}
			count, err := conn.Read(part)
			if err != nil {
				fail("a stream ended: %v", err)
			}
			held = append(held, part[:count]...)
		}
		at[round] = time.Now()
		came[round].Done()
	}
}

func cpu() time.Duration {
	var used syscall.Rusage
	if err := syscall.Getrusage(syscall.RUSAGE_SELF, &used); err != nil {
		fail("%v", err)
	}
	return time.Duration(used.Utime.Nano() + used.Stime.Nano())
}

func main() {
	if len(os.Args) != 5 && len(os.Args) != 6 {
		fail("usage: load <port> <clients> <rounds> <warmup> [<rooms>]")
	}
	rooms, sockets := 1, len(os.Args) == 6
	if sockets {
		number, err := strconv.Atoi(os.Args[5])
		if err != nil {
			fail("%v", err)
		}
		rooms = number
	}
	address := "127.0.0.1:" + os.Args[1]
	var numbers [3]int
	for i := range numbers {
		number, err := strconv.Atoi(os.Args[2+i])
		if err != nil {
			fail("%v", err)
		}
		numbers[i] = number
	}
	clients, rounds, warmup := numbers[0], numbers[1]+numbers[2], numbers[2]

	came := make([]sync.WaitGroup, rounds)
	for round := range came {
		came[round].Add(clients / rooms)
	}
	at := make([][]time.Time, clients)
	// 64 at a time: more would only fill the queue of the listener.
	var opened sync.WaitGroup
	gate := make(chan struct{}, 64)
	for i := range at {
		opened.Add(1)
		gate <- struct{}{}
		go func(i int) {
			defer opened.Done()
			conn := dial(address)
			if sockets {
				_, err := fmt.Fprintf(conn, "GET /ws?room=%d HTTP/1.1\r\nHost: localhost\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n"+
					"Sec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n", i%rooms)
				if err != nil {
					fail("%v", err)
				}
			} else {
				request(conn, "/events")
			}
			var held []byte
			part := make([]byte, 1024)
			for {
				count, err := conn.Read(part)
				if err != nil {
					fail("no head: %v", err)
				}
				held = append(held, part[:count]...)
				if end := bytes.Index(held, []byte("\r\n\r\n")); end >= 0 {
					want := "HTTP/1.1 200"
					if sockets {
						want = "HTTP/1.1 101"
					}
					if !bytes.HasPrefix(held, []byte(want)) {
						fail("not a stream: %q", held)
					}
					held = held[end+4:]
					break
				}
			}
			at[i] = make([]time.Time, rounds)
			go listen(conn, held, at[i], came, i%rooms, rooms)
			<-gate
		}(i)
	}
	opened.Wait()
	// A socket is in its room a moment after its handshake is answered.
	if sockets {
		time.Sleep(2 * time.Second)
	}

	publisher := dial(address)
	published := bufio.NewReader(publisher)
	bystander := dial(address)
	aside := bufio.NewReader(bystander)
	// Each has had a request before what is timed.
	request(bystander, "/hello")
	answer(aside)

	orders := bufio.NewReader(os.Stdin)
	fmt.Println("ready")
	if _, err := orders.ReadString('\n'); err != nil {
		fail("%v", err)
	}
	var spent time.Duration
	for round := 0; round < rounds; round++ {
		if round == warmup {
			spent = cpu()
		}
		start := time.Now()
		target := "/publish?n=" + strconv.Itoa(round)
		if sockets {
			target = "/publish?room=" + strconv.Itoa(round%rooms) + "&n=" + strconv.Itoa(round)
		}
		request(publisher, target)
		side := make(chan time.Duration, 1)
		go func() {
			time.Sleep(2 * time.Millisecond)
			asked := time.Now()
			request(bystander, "/hello")
			answer(aside)
			side <- time.Since(asked)
		}()
		all := make(chan struct{})
		go func() {
			came[round].Wait()
			close(all)
		}()
		select {
		case <-all:
		case <-time.After(30 * time.Second):
			fail("round %d did not reach every stream", round)
		}
		if posted := answer(published); posted != strconv.Itoa(clients/rooms) {
			fail("round %d: posted to %s of %d streams", round, posted, clients/rooms)
		}
		first, last := at[round%rooms][round], at[round%rooms][round]
		for i := round % rooms; i < clients; i += rooms {
			times := at[i]
			if times[round].Before(first) {
				first = times[round]
			}
			if times[round].After(last) {
				last = times[round]
			}
		}
		waited := <-side
		if round >= warmup {
			fmt.Println("round", first.Sub(start).Microseconds(), last.Sub(start).Microseconds(), waited.Microseconds())
		}
		time.Sleep(50 * time.Millisecond)
	}
	fmt.Println("cpu", (cpu()-spent).Microseconds()/int64(rounds-warmup))
	fmt.Println("done")
	orders.ReadString('\n')
}

// Asks examples/http2/grpc.nx with the gRPC library of Go, which nobody of
// this project wrote: the four kinds of calls, much data, calls that are
// given up, and a server that stops. scripts/test-grpc.sh runs it. The
// messages are those of examples/http2/echo.proto: a StringValue has the
// same bytes.
//
//	check 127.0.0.1:8080
package main

import (
	"context"
	"fmt"
	"google.golang.org/grpc"
	"google.golang.org/grpc/codes"
	"google.golang.org/grpc/credentials/insecure"
	"google.golang.org/grpc/status"
	w "google.golang.org/protobuf/types/known/wrapperspb"
	"io"
	"net/http"
	"os"
	"sort"
	"strings"
	"sync"
	"sync/atomic"
	"time"
)

// How long each kind of call is measured, at the end.
const speedTime = 2 * time.Second

var bad atomic.Int32

func check(ok bool, what string, more ...any) {
	if ok {
		fmt.Println("ok   ", what)
	} else {
		bad.Add(1)
		fmt.Println("WRONG", what, more)
	}
}
func dial(at string) *grpc.ClientConn {
	c, err := grpc.NewClient(at, grpc.WithTransportCredentials(insecure.NewCredentials()))
	if err != nil {
		panic(err)
	}
	return c
}

var bidi = &grpc.StreamDesc{ClientStreams: true, ServerStreams: true}

func say(ctx context.Context, c *grpc.ClientConn, t string) (string, error) {
	var o w.StringValue
	err := c.Invoke(ctx, "/echo.Echo/Say", w.String(t), &o)
	return o.Value, err
}
func talk(c *grpc.ClientConn, rounds int, size int) error {
	s, err := c.NewStream(context.Background(), bidi, "/echo.Echo/Talk")
	if err != nil {
		return err
	}
	text := strings.Repeat("x", size)
	for i := 0; i < rounds; i++ {
		m := fmt.Sprint(i, text)
		if err := s.SendMsg(w.String(m)); err != nil {
			return err
		}
		var o w.StringValue
		if err := s.RecvMsg(&o); err != nil {
			return err
		}
		if o.Value != m {
			return fmt.Errorf("another message")
		}
	}
	s.CloseSend()
	var o w.StringValue
	if err := s.RecvMsg(&o); err != io.EOF {
		return fmt.Errorf("end: %v", err)
	}
	return nil
}
func main() {
	at := os.Args[1]
	ctx, stop := context.WithTimeout(context.Background(), 60*time.Second)
	defer stop()
	c := dial(at)
	o, err := say(ctx, c, "hello")
	check(err == nil && o == "hello", "Say", o, err)
	o, err = say(ctx, c, "")
	check(err == nil && o == "", "Say nothing", o, err)
	big := strings.Repeat("0123456789", 300000)
	o, err = say(ctx, c, big)
	check(err == nil && o == big, "Say 3 MB", len(o), err)
	_, err = say(ctx, c, strings.Repeat("a", 5<<20))
	check(status.Code(err) == codes.ResourceExhausted, "Say 5 MB is refused", err)
	err = c.Invoke(ctx, "/echo.Echo/Nothing", w.String("x"), &w.StringValue{})
	check(status.Code(err) == codes.Unimplemented, "a method that is not there", err)
	{
		s, _ := c.NewStream(ctx, &grpc.StreamDesc{ServerStreams: true}, "/echo.Echo/Repeat")
		s.SendMsg(w.String("again"))
		s.CloseSend()
		n := 0
		b := time.Now()
		var first time.Duration
		var err error
		for {
			var o w.StringValue
			if err = s.RecvMsg(&o); err != nil {
				break
			}
			if n == 0 {
				first = time.Since(b)
			}
			if o.Value == "again" {
				n++
			}
		}
		check(err == io.EOF && n == 3 && time.Since(b)-first > 150*time.Millisecond, "Repeat, each as it is made", n, err, first, time.Since(b))
	}
	{
		s, _ := c.NewStream(ctx, &grpc.StreamDesc{ClientStreams: true}, "/echo.Echo/Last")
		for i := 0; i < 10000; i++ {
			if s.SendMsg(w.String(fmt.Sprint("message ", i))) != nil {
				break
			}
		}
		s.CloseSend()
		var o w.StringValue
		err := s.RecvMsg(&o)
		check(err == nil && o.Value == "message 9999", "Last of 10000", o.Value, err)
	}
	check(talk(c, 2000, 10) == nil, "Talk, 2000 there and back")
	{ // 100 MB each way, read slower than it is sent: windows on both sides.
		s, _ := c.NewStream(ctx, bidi, "/echo.Echo/Talk")
		piece := strings.Repeat("y", 100000)
		go func() {
			for i := 0; i < 1000; i++ {
				if s.SendMsg(w.String(piece)) != nil {
					return
				}
			}
			s.CloseSend()
		}()
		n := 0
		var err error
		b := time.Now()
		for {
			var o w.StringValue
			if err = s.RecvMsg(&o); err != nil {
				break
			}
			n += len(o.Value)
			if n%10000000 == 0 {
				time.Sleep(20 * time.Millisecond)
			}
		}
		check(err == io.EOF && n == 100000000, "Talk, 100 MB", n, err)
		fmt.Printf("      %.0f MB/s each way\n", float64(n)/1e6/time.Since(b).Seconds())
	}
	{
		var g sync.WaitGroup
		var wrong atomic.Int32
		for k := 0; k < 4; k++ {
			d := dial(at)
			for i := 0; i < 90; i++ {
				g.Add(1)
				go func() {
					defer g.Done()
					if err := talk(d, 100, i*20); err != nil {
						wrong.Add(1)
						fmt.Println(err)
					}
				}()
			}
		}
		g.Wait()
		check(wrong.Load() == 0, "360 talks at once on 4 connections")
	}
	{ // Those that give up.
		for i := 0; i < 200; i++ {
			x, cancel := context.WithCancel(ctx)
			s, _ := c.NewStream(x, bidi, "/echo.Echo/Talk")
			s.SendMsg(w.String("a"))
			if i%2 == 0 {
				var o w.StringValue
				s.RecvMsg(&o)
			}
			cancel()
		}
		x, cancel := context.WithTimeout(ctx, 100*time.Millisecond)
		s, _ := c.NewStream(x, bidi, "/echo.Echo/Talk")
		var o w.StringValue
		err := s.RecvMsg(&o)
		cancel()
		check(status.Code(err) == codes.DeadlineExceeded, "a deadline", err)
		_, err = say(ctx, c, "after")
		check(err == nil, "200 that were given up, and one after them", err)
	}
	{ // One that nobody reads does not hold the others of its connection.
		s, _ := c.NewStream(ctx, bidi, "/echo.Echo/Talk")
		go func() {
			for i := 0; i < 1000; i++ {
				if s.SendMsg(w.String(big[:100000])) != nil {
					return
				}
			}
		}()
		time.Sleep(300 * time.Millisecond)
		d := dial(at)
		_, err := say(ctx, d, "x")
		check(err == nil, "beside one that is not read", err)
		b := time.Now()
		_, err = say(ctx, c, "y")
		check(err == nil && time.Since(b) < 5*time.Second, "beside it on its connection", err, time.Since(b))
	}
	for _, kind := range []string{"Say", "Talk"} {
		var g sync.WaitGroup
		var n atomic.Int64
		var mu sync.Mutex
		var all []time.Duration
		end := time.Now().Add(speedTime)
		for k := 0; k < 8; k++ {
			d := dial(at)
			for i := 0; i < 8; i++ {
				g.Add(1)
				go func() {
					defer g.Done()
					var own []time.Duration
					var s grpc.ClientStream
					if kind == "Talk" {
						s, _ = d.NewStream(ctx, bidi, "/echo.Echo/Talk")
					}
					for time.Now().Before(end) {
						b := time.Now()
						var err error
						if s != nil {
							if err = s.SendMsg(w.String("hello")); err == nil {
								err = s.RecvMsg(&w.StringValue{})
							}
						} else {
							_, err = say(ctx, d, "hello")
						}
						if err != nil {
							bad.Add(1)
							fmt.Println("WRONG", kind, err)
							return
						}
						n.Add(1)
						own = append(own, time.Since(b))
					}
					mu.Lock()
					all = append(all, own...)
					mu.Unlock()
				}()
			}
		}
		g.Wait()
		sort.Slice(all, func(i, j int) bool { return all[i] < all[j] })
		fmt.Printf("%s, 64 at once on 8 connections: %.0f a second, median %v, 99%% %v, longest %v\n", kind, float64(n.Load())/speedTime.Seconds(), all[len(all)/2], all[len(all)*99/100], all[len(all)-1])
	}
	{ // The server stops while calls go on.
		s, _ := c.NewStream(ctx, bidi, "/echo.Echo/Talk")
		s.SendMsg(w.String("a"))
		var o w.StringValue
		s.RecvMsg(&o)
		r, err := http.Post("http://"+at+"/stop", "text/plain", nil)
		check(err == nil && r.StatusCode == 200, "stop", err)
		err = s.RecvMsg(&o)
		check(err != nil && err != io.EOF, "a call that was cut says so", err)
	}
	fmt.Println("wrong:", bad.Load())
	if bad.Load() > 0 {
		os.Exit(1)
	}
}

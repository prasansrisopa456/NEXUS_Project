// Asks the service of scripts/test-replace.py from many connections without
// a pause, while it is replaced, and counts what went wrong.
//
//	client URL SECONDS CLIENTS
//
// Half of the clients speak HTTP/1.1 and half HTTP/2, in the clear or over
// TLS as the URL says, with any certificate. Every request is a POST whose
// body cannot be read twice: net/http sends such a request once, and does
// not hide one that was lost by sending it again.
//
// net/http also fails a request that it never sent: one that had chosen an
// HTTP/2 connection just before that connection was told to end. No server
// can help that, so such a request is asked again, and counted on its own.
package main

import (
	"crypto/tls"
	"fmt"
	"io"
	"net/http"
	"net/http/httptrace"
	"os"
	"strconv"
	"strings"
	"sync"
	"sync/atomic"
	"time"
)

type once struct{ io.Reader }

func main() {
	address := os.Args[1]
	secure := strings.HasPrefix(address, "https:")
	seconds, _ := strconv.ParseFloat(os.Args[2], 64)
	clients, _ := strconv.Atoi(os.Args[3])
	end := time.Now().Add(time.Duration(seconds * float64(time.Second)))
	var lock sync.Mutex
	done := map[string]int{}
	wrong := map[string]int{}
	unsent := 0
	var slowest time.Duration
	var all sync.WaitGroup
	for version := 1; version <= 2; version++ {
		var protocols http.Protocols
		protocols.SetHTTP1(version == 1)
		protocols.SetHTTP2(version == 2 && secure)
		protocols.SetUnencryptedHTTP2(version == 2 && !secure)
		client := &http.Client{
			Transport: &http.Transport{
				Protocols:           &protocols,
				MaxIdleConnsPerHost: clients,
				TLSClientConfig:     &tls.Config{InsecureSkipVerify: true},
			},
			Timeout: 10 * time.Second,
		}
		name := fmt.Sprintf("HTTP/%d", version)
		for i := 0; i < clients/2; i++ {
			all.Add(1)
			go func() {
				defer all.Done()
				for n := 0; time.Now().Before(end); n++ {
					body := fmt.Sprintf("%s %d %d", name, i, n)
					begun := time.Now()
					var response *http.Response
					var err error
					for {
						request, _ := http.NewRequest("POST", address+"/echo", once{strings.NewReader(body)})
						var sent atomic.Bool
						trace := &httptrace.ClientTrace{
							WroteHeaderField: func(string, []string) { sent.Store(true) },
							WroteHeaders:     func() { sent.Store(true) },
						}
						response, err = client.Do(request.WithContext(httptrace.WithClientTrace(request.Context(), trace)))
						if err == nil || version == 1 || sent.Load() || !strings.Contains(err.Error(), "cannot rewind body") {
							break
						}
						lock.Lock()
						unsent++
						lock.Unlock()
					}
					what := ""
					if err != nil {
						what = err.Error()
					} else {
						got, err := io.ReadAll(response.Body)
						response.Body.Close()
						if err != nil {
							what = err.Error()
						} else if response.StatusCode != 200 || string(got) != body || response.ProtoMajor != version {
							what = fmt.Sprintf("status %d", response.StatusCode)
						}
					}
					took := time.Since(begun)
					lock.Lock()
					if what == "" {
						done[name]++
					} else {
						wrong[name+": "+what]++
					}
					if took > slowest {
						slowest = took
					}
					lock.Unlock()
				}
			}()
		}
	}
	all.Wait()
	fmt.Printf("answered: %d over HTTP/1.1, %d over HTTP/2; the slowest took %d ms\n", done["HTTP/1"], done["HTTP/2"], slowest.Milliseconds())
	lost := 0
	for what, count := range wrong {
		lost += count
		fmt.Printf("%d times %s\n", count, what)
	}
	fmt.Printf("never sent by net/http, and asked again: %d\n", unsent)
	fmt.Printf("lost: %d\n", lost)
	if lost > 0 || done["HTTP/1"] == 0 || done["HTTP/2"] == 0 {
		os.Exit(1)
	}
}

// Parsing: builds a text of 2,000,000 numbers, then reads it five times
// byte by byte.
package main

import (
	"fmt"
	"strconv"
)

func main() {
	text := []byte{}
	var x int64 = 42
	for i := 0; i < 2000000; i++ {
		x = (x*1103515245 + 12345) % 2147483648
		text = strconv.AppendInt(text, x%1000000, 10)
		text = append(text, ' ')
	}
	n := len(text)
	var sum int64
	count := 0
	for pass := 0; pass < 5; pass++ {
		var value int64
		for at := 0; at < n; at++ {
			c := text[at]
			if c == ' ' {
				sum += value
				value = 0
				count++
			} else {
				value = value*10 + int64(c-'0')
			}
		}
	}
	fmt.Println(sum)
	fmt.Println(count)
}

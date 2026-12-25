// Allocation: 200 rounds, each makes 20,000 short strings in a list and
// releases them all. 4,000,000 strings in total.
package main

import (
	"fmt"
	"strconv"
)

func main() {
	var total int64
	for round := 0; round < 200; round++ {
		words := []string{}
		for i := 0; i < 20000; i++ {
			word := strconv.FormatInt(int64(i*7+round), 10) + "-item"
			words = append(words, word)
		}
		for i := 0; i < 20000; i++ {
			total += int64(len(words[i]))
		}
	}
	fmt.Println(total)
}

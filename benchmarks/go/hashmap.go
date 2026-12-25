// Collections: a hash map from number to number. 500,000 keys are put
// in, 1,000,000 are looked up, and half are taken out. The map is the
// built-in `map`.
package main

import "fmt"

func main() {
	n := 500000
	m := map[int64]int64{}
	var x int64 = 42
	for i := 0; i < n; i++ {
		x = (x*1103515245 + 12345) % 2147483648
		m[x%1000000] = int64(i)
	}
	fmt.Println(len(m))
	found := 0
	var sum int64
	for i := 0; i < 1000000; i++ {
		x = (x*1103515245 + 12345) % 2147483648
		if value, ok := m[x%1000000]; ok {
			found++
			sum += value
		}
	}
	fmt.Println(found)
	fmt.Println(sum)
	removed := 0
	for key := int64(0); key < 1000000; key += 2 {
		if _, ok := m[key]; ok {
			delete(m, key)
			removed++
		}
	}
	fmt.Println(removed)
	fmt.Println(len(m))
}

// Values that come and go: 200,000 values stay on the heap while
// 5,000,000 times one of them is let go, another is read through its
// pointer, and a new one is made in its place. The garbage collector
// frees what was let go.
package main

import "fmt"

type Item struct {
	id     int64
	weight int64
}

func main() {
	live := 200000
	items := []*Item{}
	for i := 0; i < live; i++ {
		items = append(items, &Item{id: int64(i), weight: int64(i % 7)})
	}
	var x int64 = 42
	var sum int64
	for step := 0; step < 5000000; step++ {
		x = (x*1103515245 + 12345) % 2147483648
		at := int(x % int64(live))
		old := items[at]
		items[at] = nil
		sum += old.id
		x = (x*1103515245 + 12345) % 2147483648
		other := int(x % int64(live))
		if other != at {
			sum += items[other].weight
		}
		items[at] = &Item{id: old.id + 1, weight: old.weight}
	}
	fmt.Println(sum)
	fmt.Println(len(items))
}

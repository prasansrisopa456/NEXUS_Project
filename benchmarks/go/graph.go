// Handles: 1,000,000 nodes on the heap, each with a pointer to another
// node. The links are followed 20,000,000 times, and every node visited
// is changed.
package main

import "fmt"

type Node struct {
	value int64
	next  *Node
}

func main() {
	n := 1000000
	nodes := []*Node{}
	for i := 0; i < n; i++ {
		nodes = append(nodes, &Node{value: int64(i)})
	}
	var x int64 = 42
	for i := 0; i < n; i++ {
		x = (x*1103515245 + 12345) % 2147483648
		nodes[i].next = nodes[x%int64(n)]
	}
	at := nodes[0]
	var sum int64
	for step := 0; step < 20000000; step++ {
		sum += at.value
		at.value++
		if at.next != nil {
			at = at.next
		}
	}
	fmt.Println(sum)
	fmt.Println(at.value)
}

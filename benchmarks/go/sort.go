// Collections: sorts a list of 2,000,000 numbers with a quicksort
// written in the program.
package main

import "fmt"

func sort(xs []int64, low, high int32) {
	if low >= high {
		return
	}
	pivot := xs[low+(high-low)/2]
	i, j := low, high
	for i <= j {
		for xs[i] < pivot {
			i++
		}
		for xs[j] > pivot {
			j--
		}
		if i <= j {
			xs[i], xs[j] = xs[j], xs[i]
			i++
			j--
		}
	}
	sort(xs, low, j)
	sort(xs, i, high)
}

func main() {
	var n int32 = 2000000
	xs := []int64{}
	var x int64 = 42
	for i := int32(0); i < n; i++ {
		x = (x*1103515245 + 12345) % 2147483648
		xs = append(xs, x)
	}
	sort(xs, 0, n-1)
	var sum int64
	for i := int32(0); i < n; i++ {
		sum += xs[i] % 1000 * int64(i%7)
	}
	fmt.Println(xs[0])
	fmt.Println(xs[n-1])
	fmt.Println(sum)
}

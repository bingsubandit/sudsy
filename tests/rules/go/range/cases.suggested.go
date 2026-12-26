package a

func f(xs []int) {
	for i, _ := range xs { /* intentionally empty */ }
	for i, v := range xs { /* intentionally empty */ }
	for i := range xs { /* intentionally empty */ }
	for _, _ = range xs { /* intentionally empty */ }
	for _, v := range xs { /* intentionally empty */ }
}

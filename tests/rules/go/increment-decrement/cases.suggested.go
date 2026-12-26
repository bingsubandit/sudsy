package a

func f(x int, xs []int, m *map[string]int) {
	x += 1
	x -= 1
	xs[0] += 1
	(*m)["k"] += 1
	x += 2
	x += 01
	x *= 1
	for i := 0; i < 3; i += 1 { /* intentionally empty */ }
}

type U map[string]int

func (s *U) M() error {
	(*s)["called"] += 1
	return nil
}

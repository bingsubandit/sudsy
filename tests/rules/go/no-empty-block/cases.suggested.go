package a

func f(ok bool, ch chan int, g func() bool) {
	if ok { /* intentionally empty */ }
	if ok {
		// nothing
	} else { /* intentionally empty */ }
	for ok { /* intentionally empty */ }
	for i := 0; i < 3; i++ { /* intentionally empty */ }
	for i := range ch { /* intentionally empty */ }
	for g() {
	}
	for range ch {
	}
	{
	}
	go func() {}()
	select {
	}
}

func empty() {}

func forever() {
	for { /* intentionally empty */ }
}

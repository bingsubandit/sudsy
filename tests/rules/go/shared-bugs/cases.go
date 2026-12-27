package p

func f() {
	if false {
//  ^^^^^ no-constant-condition
		g()
	} else {
		h()
	}
	for true {
		g()
	}
}

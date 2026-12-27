class A {
    int a(int x) {
        return 1;
        
        
    }
    void d(int[] xs, boolean y) {
        for (int i : xs) { continue;  }
        for (;;) { if (y) { break; } }
        f();
        outer: while (true) { while (y) { break outer; } }
        g();
        while (true) { /* intentionally empty */ }
        
    }
    void i(int x) {
        try { return; } finally { j(); }
        
    }
    void l(int x) {
        switch (x) {
            case 1:
                m();
            // falls through
            case 2:
                n();
                break;
            case 3:
            case 4:
                o();
                // falls through
            default:
                p();
        }
    }
}

class A
{
    int T;
    void F(int a, bool b)
    {
        if (a == a) { /* intentionally empty */ }
        if (true) { b = !b; }
        while (b = a > 1) { b = false; }
        switch (a) { case 1: break; case 1: break; }
        try { b = true; } catch { /* intentionally ignored */ }
        var c = 1 == 2;
        var d = new A { T = T };
        var e = a switch { 1 => 1, _ when b => 2, _ when !b => 3, _ => 0 };
        var f = a switch { 1 => 1, _ when b => 2, _ when b => 3, _ => 0 };
    }
}

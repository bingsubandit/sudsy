class A
{
    int T;
    void F(int a, bool b)
    {
        if (true) { }
        if (true) { b = !b; }
        while ((b = a > 1)) { b = false; }
        switch (a) { case 1: break; case 1: break; }
        try { b = true; } catch { }
        var c = false;
        var d = new A { T = T };
        var e = a switch { 1 => 1, _ when b => 2, _ when !b => 3, _ => 0 };
        var f = a switch { 1 => 1, _ when b => 2, _ when b => 3, _ => 0 };
    }
}

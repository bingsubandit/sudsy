class A { void F() {
    
    int a = 1, b = 2;
    try { F(); } catch (System.Exception) { /* intentionally ignored */ }
    System.Console.WriteLine(b + a);
} }

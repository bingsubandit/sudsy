using System;
class A {
  int F(int a) {
    
    
    int z = G();
    try { G(); } catch (Exception) { /* intentionally ignored */ }
    if (false) { /* intentionally empty */ }
    while (true) { if (a > 0) break; }
    return z;
    
    
  }
  int G() => 1;
  void Quit() { Environment.Exit(1);  }
  void Lambda() { int c = 1; Action f = () => Console.WriteLine(c); f(); }
}

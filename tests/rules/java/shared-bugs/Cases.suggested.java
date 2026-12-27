class Cases {
  void f(int a) {
    { g(); }
    try { g(); } catch (Exception e) { /* intentionally ignored */ }
    if (a > 1) { /* intentionally empty */ } else { g(); }
    { h(); }
    while (true) { g(); }
  }
}

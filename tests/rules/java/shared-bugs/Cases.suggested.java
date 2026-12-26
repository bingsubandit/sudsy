class Cases {
  void f(int a) {
    if (a == a) { g(); }
    try { g(); } catch (Exception e) { /* intentionally ignored */ }
    if (a > 1) { /* intentionally empty */ } else { g(); }
  }
}

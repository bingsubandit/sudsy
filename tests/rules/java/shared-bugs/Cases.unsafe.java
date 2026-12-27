class Cases {
  void f(int a) {
    if (true) { g(); }
    try { g(); } catch (Exception e) { }
    if (a > 1) { } else { g(); }
    if (false) { g(); } else { h(); }
    g(true ? 1 : 2);
    while (true) { g(); }
  }
}

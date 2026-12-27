class Cases {
  void f(int a) {
    if (true) { g(); }
    try { g(); } catch (Exception e) { }
    if (a > 1) { } else { g(); }
    if (false) { g(); } else { h(); }
    while (true) { g(); }
  }
}

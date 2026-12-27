class Cases {
  void f(int a) {
    if (a == a) { g(); }
//      ^^^^^^ no-self-compare
    try { g(); } catch (Exception e) { }
//               ^^^^^^^^^^^^^^^^^^^^^^^ no-empty-catch
    if (a > 1) { } else { g(); }
//             ^^^ no-empty-block
    if (false) { g(); } else { h(); }
//     ^^^^^^^ no-constant-condition
    g(true ? 1 : 2);
//    ^^^^ no-constant-condition
    while (true) { g(); }
  }
}

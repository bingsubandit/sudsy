void f(int a) {
  if (0) { g(); } else { h(); }
//   ^^^ no-constant-condition
  if (false) { g(); }
//   ^^^^^^^ no-constant-condition
  g(0 ? 1 : 2);
//  ^ no-constant-condition
  while (1) { if (a) { break; } }
  do { g(); } while (0);
  if (a) { g(); }
}

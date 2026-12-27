void f(int a) {
  { h(); }
  g(2);
  while (1) { if (a) { break; } }
  do { g(); } while (0);
  if (a) { g(); }
}

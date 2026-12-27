void f(int a) {
  { h(); }
  while (1) { if (a) { break; } }
  do { g(); } while (0);
  if (a) { g(); }
}

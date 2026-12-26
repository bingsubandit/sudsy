class A { void F(bool a) {
 if (a) {
#if DEBUG
  Check();
#endif
 }
 if (a) { /* intentionally empty */ }
} }

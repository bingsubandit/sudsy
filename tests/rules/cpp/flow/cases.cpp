int a() {
  try {
    int* p = new int(1);
    return *p;
  } catch (const E&) {
    return -1;
  }
}
int b() {
  return 1;
  g();
//^^^^ unreachable-code
}
int c() {
  do {
    g();
#ifdef W
    s = 1;
  } while (s == 1);
#else
    s = 2;
  } while (s == 2);
#endif
  return 3;
}

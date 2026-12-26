int sparse_annotation(void *x) {
  unsigned long v = 0, __user *p;
  p = (unsigned long __user *)x;
  return *p + v;
}
int halted_branch() {
  int e;
#if LITTLE
  e = 1;
#else
#error unknown
#endif
  return e;
}
int local_prototype() {
  int n;
  extern int h(int i, int *n);
  return h(0, &n);
}
int statement_expression() {
  unsigned long q;
  int r = ({ unsigned long q; q = 1; q; });
  q = 2;
  return q + r;
}
void local_macro() {
  unsigned long *p;
#define p ((unsigned long *)&boot.model)
  use(p[0]);
#undef p
}
int array_member_decay() {
  struct S s;
  unsigned long *a = s.arr;
  return a != 0;
}

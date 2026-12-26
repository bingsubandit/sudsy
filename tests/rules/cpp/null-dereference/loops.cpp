void macro_loop_reset(struct S *sg, int n) {
  struct S *s, *ps = NULL;
  int i;
  for_each_sg(sg, s, n, i) {
    if (i > 0) use(ps->offset);
    ps = s;
  }
}
void macro_loop_null(struct S *sg, int n) {
  struct S *s, *ps = NULL;
  int i;
  for_each_sg(sg, s, n, i) {
    use(ps->offset);
//      ^^ null-dereference
  }
}
void local_prototype() {
  void *d = 0;
  extern int h(int i, void *d);
}

function f(a, o) {
  debugger;
//^^^^^^^^^ no-debugger
  a = a;
//    ^ no-self-assign
  o.x = o.x;
//      ^^^ no-self-assign
  g(a);
}
function h(a) {
  debugger;
//^^^^^^^^^ no-debugger
}
if (a) debugger;
//     ^^^^^^^^^ no-debugger
for (a = a; ; ) {}
//       ^ no-self-assign
//              ^^ no-empty-block

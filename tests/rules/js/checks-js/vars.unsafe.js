const a = 1;
const b = 2;
let c = 3;
c = 4;
function f() {
  return arguments;
}
f.apply(undefined, b);
f.apply(null, [1]);
o[m].apply(o, b);
function g() {
  let d;
  d = 1;
  return d;
}

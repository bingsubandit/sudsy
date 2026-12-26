with (a) { b; }
var x; delete x; delete x.y; delete (x);
switch (a) { case 1: let b = 1; const c = 2; function d() {} class E {} var f = 1; break; default: { let g; } }
new Promise((resolve) => resolve()); new Promise(function () {}); new Promise((resolve) => resolve()); new Promise();
a.hasOwnProperty("b"); a?.isPrototypeOf(b); a["propertyIsEnumerable"]("c"); Object.prototype.hasOwnProperty.call(a, "b"); a.hasOwnProperty;
var NaN, undefined, eval; function arguments() {} try { /* intentionally empty */ } catch (Infinity) { /* intentionally ignored */ }

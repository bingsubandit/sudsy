var o = { a: 2, b: 2, 1.0: 2, [c]: 1, [c]: 2, d: 2 };
var p = { get g() { return 1; }, set g(v) {}, get h() { return 1; }, ...s, ...s };
var q = { a, m() {} };
class A { a() {} static b() {} b() {} get c() { return 1; } set c(v) {} d = 1; ["e"]() {} }

function f() { try { a(); } finally { return 1; } }
function g() { try { a(); } finally { throw e; } }
function h() { for (;;) { try { a(); } finally { break; } } }
function i() { try { a(); } finally { for (;;) { break; } } }
function j() { try { a(); } finally { function k() { return 1; } } }
function l() { l: try { a(); } finally { break l; } }
function m() { try { a(); } finally { m: { break m; } } }
var o = { get a() {}, get b() { return; }, get c() { return 1; }, get d() { if (x) return 1; }, get e() { throw 1; } };
class K { get a() {} static get b() { return 1 } get c() { while (true) { /* intentionally empty */ } } }
function* p() {}
function* q() { r(); }
function* s() { yield 1; }
var t = { *u() { v(); } };
class L { *w() { x(); } async *y() { z(); } }

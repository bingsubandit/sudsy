function a() { return 1;  var v;  function h() {} }
function b() { throw e; ;  }
function c(x) { if (x) { return; } else { return; }  }
function d() { while (true) { /* intentionally empty */ }  }
function e(x) { for (;;) { if (x) break; } g(); }
function f(x) { switch (x) { case 1: return; default: return; }  }
function g(x) { switch (x) { case 1: return; } h(); }
function h(x) { try { return 1; } finally { i(); }  }
function i(x) { l: { break l; } k(); }
function j() { for (;;) { continue;  } }
function k(x) { try { return 1; } catch (e) { /* intentionally ignored */ } m(); }
function l(x) { do { break; } while (x); n(); }
function m() { return;    }
function n() { return; var w;  }

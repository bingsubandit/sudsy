if (a) { /* intentionally empty */ } else { /* kept */ }
try { f(); } catch (e) { /* intentionally ignored */ } finally { /* intentionally empty */ }
try { f(); } catch (e) { throw e; }
try { f(); } catch (e) { throw e; } finally { g(); }
try { f(); } catch (e) { throw g; }
switch (a) {}
function f() {}
var g = () => {};
for (;;) { /* intentionally empty */ }
class K { static {} }
var {} = o, [] = p, [,] = q, { a: {} } = r;
({} = o);
var x = [1, undefined, 2, undefined,], y = [[], [undefined,]];
var r = /a[]/, s = /[]]/, t = /[^]/, u = /\[]/, v = /[\]]/, w = new RegExp("[]");
if (a) function g() {}
if (a) f(() => {});
for (;;) cb = class {};

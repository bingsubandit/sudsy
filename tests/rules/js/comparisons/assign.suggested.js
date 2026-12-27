a = a; a.b = a.b; a["b"] = a.b; a[b] = a[b]; this.c = this.c; a = b; a.b = a.c; a &&= a; a += a;
[a, b] = [a, b]; [a, ...b] = [a, ...b]; [a, b] = [b, a]; ({ a } = { a }); ({ a: b } = { a: b });
if ((a = b)) { /* intentionally empty */ } if ((a = b)) { /* intentionally empty */ } while ((a = b)) { /* intentionally empty */ } do { /* intentionally empty */ } while ((a = b)); for (; (a = b); ) { /* intentionally empty */ } for (; (a = b); ) { /* intentionally empty */ }
var x = (a = b) ? 1 : 2, y = a = b ? 1 : 2;
if (a) { /* intentionally empty */ } while (a) { /* intentionally empty */ } do { /* intentionally empty */ } while (a); for (; a; ) { /* intentionally empty */ } var z = a ? 1 : 2, w = !!a;
if (a) { /* intentionally empty */ } if (!Boolean(a)) { /* intentionally empty */ } Boolean(a); !a; if ((a)) { /* intentionally empty */ } if (a && !!b) { /* intentionally empty */ } var u = Boolean(a);

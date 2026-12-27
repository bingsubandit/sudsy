a = a; a.b = a.b; a["b"] = a.b; a[b] = a[b]; this.c = this.c; a = b; a.b = a.c; a &&= a; a += a;
[a, b] = [a, b]; [a, ...b] = [a, ...b]; [a, b] = [b, a]; ({ a } = { a }); ({ a: b } = { a: b });
if ((a = b)) {} if ((a = b)) {} while ((a = b)) {} do {} while ((a = b)); for (; (a = b); ) {} for (; (a = b); ) {}
var x = (a = b) ? 1 : 2, y = a = b ? 1 : 2;
if (a) {} while (a) {} do {} while (a); for (; a; ) {} var z = a ? 1 : 2, w = !!a;
if (a) {} if (!Boolean(a)) {} Boolean(a); !a; if ((a)) {} if (a && !!b) {} var u = Boolean(a);

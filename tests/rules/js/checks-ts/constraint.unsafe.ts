function f<T>(x: T) {}
function g<T extends string>(x: T) {}
let a = b?.c!;
let d = (b?.c)!;
let e = b!.c;
b?.c()!;
b?.c!.d;

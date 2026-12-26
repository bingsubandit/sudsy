import { a, b } from "m";
import c from "c";
export const exported = 1;
const unused = 1, used = 2; let assigned = 1; assigned = 2;
function f(x, y, z) { return y; }
function g(p, q) { return p; }
function h({ d }, e = 1, ...rest) {}
const fn = function self() { self(); };
function recursive() { recursive(); }
let counter = 0; counter++; counter += 1;
let w = 0; w = w + 1; let v; v = () => v;
try { /* intentionally empty */ } catch (err) { /* intentionally ignored */ }
class Cls { static self = Cls; }
const o = { set s(value) {} };
export function loop() { for (const k in o) { return; } }
var dup = 1; var dup = 2;
export const nested = function nested() { var nested = 1; };
console.log(used, b, fn, c);

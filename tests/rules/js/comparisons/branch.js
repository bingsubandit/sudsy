if (true) { a(); } else { b(); }
//  ^^^^ no-constant-condition
if (false) { a(); } else { b(); }
//  ^^^^^ no-constant-condition
if (0) { a(); }
//  ^ no-constant-condition
var x = true ? y + 1 : z, w = false ? 1 : v;
//      ^^^^ no-constant-condition
//                            ^^^^^ no-constant-condition

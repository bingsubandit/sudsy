fun f(a: Int) {
    if (a == a) { }
//      ^^^^^^ no-self-compare
//              ^^^ no-empty-block
    if (true) { g() }
//      ^^^^ no-constant-condition
    when (a) { 1 -> g(); 1 -> g() }
//                       ^^^^^^^^ no-duplicate-case
    when (a) { 2 if a > 1 -> g(); 2 if a > 3 -> g() }
    try { g() } catch (e: Exception) { }
//              ^^^^^^^^^^^^^^^^^^^^^^^^ no-empty-catch
}

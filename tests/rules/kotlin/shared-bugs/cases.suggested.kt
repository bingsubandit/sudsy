fun f(a: Int) {
    if (true) { /* intentionally empty */ }
    if (true) { g() }
    when (a) { 1 -> g(); 1 -> g() }
    when (a) { 2 if a > 1 -> g(); 2 if a > 3 -> g() }
    try { g() } catch (e: Exception) { /* intentionally ignored */ }
}

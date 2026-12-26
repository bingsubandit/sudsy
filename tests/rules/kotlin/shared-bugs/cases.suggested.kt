fun f(a: Int) {
    if (a == a) { /* intentionally empty */ }
    if (true) { g() }
    when (a) { 1 -> g(); 1 -> g() }
    try { g() } catch (e: Exception) { /* intentionally ignored */ }
}

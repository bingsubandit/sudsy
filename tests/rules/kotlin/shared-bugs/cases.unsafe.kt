fun f(a: Int) {
    if (true) { }
    if (true) { g() }
    when (a) { 1 -> g(); 1 -> g() }
    try { g() } catch (e: Exception) { }
}

fun a(x: Int): Int {
    return 1
    
    
}
fun d(x: List<Int>, y: Boolean) {
    for (i in x) { continue;  }
    while (true) { if (y) { break } }
    f()
    if (y) { return } else { throw Exception() }
    
}
fun h(x: Int) {
    try { return } catch (e: Exception) { /* intentionally ignored */ }
    i()
    when (x) {
        1 -> j()
        else -> return
    }
    k()
}
fun w(c: Boolean, x: Int) {
    while (c) {
        when (x) { 1 -> break }
        f()
    }
    g()
}

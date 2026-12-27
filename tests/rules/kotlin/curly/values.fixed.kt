fun f(a: Boolean) {
    val q = if (a) 1 else 2
    if (a) { println(q) }
}
fun g(a: Boolean): Int =
    if (a) { 1 }
    else { 2 }

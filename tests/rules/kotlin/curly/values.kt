fun f(a: Boolean) {
    val q = if (a) 1 else 2
    if (a) println(q)
//  ^^ curly
}
fun g(a: Boolean): Int =
    if (a)
//  ^^ curly
        1
    else
        2

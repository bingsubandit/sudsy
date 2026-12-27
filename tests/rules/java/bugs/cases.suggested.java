class A {
  public boolean equals(Object o) {
    return o == "s" || o.toString() != "t" || o.hashCode() == 1;
  }

  boolean ok(boolean done, String s) {
    long big = 10L;
    long fine = 10L;
    if (done == true || done != false) {
      return s.equals("a");
    }
    while (done){ /* intentionally empty */ }
    return false;
  }

  void f(int x) {
    try {
      g();
    } catch (Exception e) { /* intentionally ignored */ }
    try {
      g();
    } catch (Exception e) {
      // ignored
    }
    switch (x) {
      case 1:
        g();
  // falls through
  default:
    break;
}
    switch (x) {
      case 1:
        g();
        break;
      default:
        break;
    }
  }
}

class B {
  public boolean equals(Object o) {
    return true;
  }

  public int hashCode() {
    return 1;
  }
}

using System;
using System.Diagnostics;
namespace A.B {
  using A.C.D;
  struct S { }
  interface I { (int, int) Pair(); }
  class P { public virtual void Run() { } }
  class R : P { public void Go() { base.Run(); } }
  sealed class Q : P, I {
    public (int, int) Pair() => (1, 2);
    public (int, int) Other() => (1, 2);
    public void Go((int, int) t) {
      this.Run();
      var s = default(S);
      var d = default(DateTime);
      var g = (1, 2);
      Debug.Assert(true);
      Debug.Assert(true, "why");
      Debug.Fail("");
    }
    /// <inheritdoc/>
    public void Own() { }
  }
}
namespace C.D { }
namespace A.C.D { }

/// <summary>Documented.</summary>
public class Api
{
    private int x;
    public int count;
//             ^^^^^ missing-doc-comment
    /// <summary>Documented.</summary>
    public void Ok() { }
    [Obsolete]
    public void Run() { }
//              ^^^ missing-doc-comment
    internal int Size { get; }
//               ^^^^ missing-doc-comment
    public Api() { }
//         ^^^ missing-doc-comment
    void IDisposable.Dispose() { }
//                   ^^^^^^^ missing-doc-comment
    private class Hidden { public void F() { } }
    public enum Color { Red }
//              ^^^^^ missing-doc-comment
//                      ^^^ missing-doc-comment
    public partial class Part { }
}
interface IFace { void M(); }
//        ^^^^^ missing-doc-comment
//                     ^ missing-doc-comment
/// <summary>Members the tool reads like this.</summary>
public class Forms
{
    ~Forms() { }
//   ^^^^^ missing-doc-comment
    /// <summary>Documented.</summary>
    public static Forms operator +(Forms a, Forms b) => a;
    public static Forms operator -(Forms a, Forms b) => a;
    public int First, Second;
//             ^^^^^ missing-doc-comment
//                    ^^^^^^ missing-doc-comment
    /// <summary></summary>
    public int Empty;
//             ^^^^^ missing-doc-comment
    ///
    public int Bare;
//             ^^^^ missing-doc-comment
    /// <summary />
    public int SelfClosing;
    /** <summary>Block.</summary> */
    public int Block;
    public partial void Part();
//                      ^^^^ missing-doc-comment
}

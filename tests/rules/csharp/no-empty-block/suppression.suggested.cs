class A { void F() {
 // sudsy-disable-next-line no-empty-block
 if (F()) { }
 // sudsy-disable-next-line no-empty-catch
 try { /* intentionally empty */ } catch { }
 if (F()) { /* intentionally empty */ }
} }

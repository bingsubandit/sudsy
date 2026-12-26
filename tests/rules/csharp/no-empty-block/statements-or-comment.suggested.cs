class A { void F() {
 try { /* intentionally empty */ } catch (Exception) { /* intentionally ignored */ }
 try { /* intentionally empty */ } catch { /* ignored on purpose */ }
 try { /* intentionally empty */ } catch { Log(); }
 try { /* intentionally empty */ } catch { try { /* intentionally empty */ } catch { Log(); } }
} }

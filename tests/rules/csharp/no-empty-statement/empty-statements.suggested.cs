class A { void F(bool x, int y) {
 if (x){ /* intentionally empty */ } else { /* intentionally empty */ }
 while (x) /* c */ { /* intentionally empty */ }
 switch (y) { case 1:  break; default: ; }
 L: ;
 int z = 1;
} }

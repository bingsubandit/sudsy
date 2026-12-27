switch (a) {
  case 1:
    b();
  // falls through
  case 2:
    c();
    // falls through
  case 3:
  case 4:
    break;
  default:
    d();
}

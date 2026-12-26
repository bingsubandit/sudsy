switch (a) { case 1: break; case 1: break; case "x": break; case 'x': break; case b + 1: break; case b+1: break; default: }
if (a) { /* intentionally empty */ } else if (b) { /* intentionally empty */ } else if (a) { /* intentionally empty */ }
if (a || b) { /* intentionally empty */ } else if (a) { /* intentionally empty */ } else if (b && c) { /* intentionally empty */ }
if (a && b) { /* intentionally empty */ } else if (a) { /* intentionally empty */ } else if (b && a) { /* intentionally empty */ }
if (a) { if (a) { /* intentionally empty */ } } else if (c) { /* intentionally empty */ } else { if (c) { /* intentionally empty */ } }

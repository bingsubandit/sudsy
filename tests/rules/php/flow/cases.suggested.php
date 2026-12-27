<?php
function a($x) {
    return 1;
    
    
}
function d($x) {
    foreach ($x as $y) { continue;  }
    while (true) { if ($x) { break; } }
    f();
    for (;;) { /* intentionally empty */ }
    
}
function h($x) {
    try { return 1; } catch (E $e) { /* intentionally ignored */ }
    i();
    switch ($x) {
        case 1:
            j();
        // falls through
        case 2:
            k();
            break;
        case 3:
        case 4:
            l();
            // falls through
        default:
            m();
    }
}
function nested_break() {
    while (true) { while (true) { break; } }
    
}
function outer_break() {
    while (true) { while (true) { break 2; } }
    g();
}
function goto_label() {
    goto a;
    return;
    a:
    g();
}

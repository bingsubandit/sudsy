switch (a) {
  case 1:
    run();
    break;
  case 1:
//^ no-duplicate-case
    stop();
    break;
  default:
    break;
}

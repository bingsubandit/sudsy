function h(a) {
  let x = 1;
//    ^ prefer-const
  eval("x = 2");
  function Boolean(v) {
    return v;
  }
  if (Boolean(a)) {
//    ^^^^^^^^^^ no-extra-boolean-cast
    use(x);
  }
}

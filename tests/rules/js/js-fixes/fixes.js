function f(rows, a, b) {
  let total = rows.length;
//    ^^^^^ prefer-const
  let later;
  later = 2;
//^^^^^ prefer-const
  let x = 1, y = 2;
//    ^ prefer-const
//           ^ prefer-const
  for (let item of rows) {
//         ^^^^ prefer-const
    use(item);
  }
  var count = total + later + x + y;
//^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ no-var
  if (!!a) {
//    ^^^ no-extra-boolean-cast
    use(count);
  }
  while (Boolean(b)) {
//       ^^^^^^^^^^ no-extra-boolean-cast
    use(Boolean(a));
  }
  return !Boolean(a || b);
//        ^^^^^^^^^^^^^^^ no-extra-boolean-cast
}

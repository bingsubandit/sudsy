function f(rows, a, b) {
  const total = rows.length;
  let later;
  later = 2;
  let x = 1, y = 2;
  for (const item of rows) {
    use(item);
  }
  const count = total + later + x + y;
  if (a) {
    use(count);
  }
  while (b) {
    use(Boolean(a));
  }
  return !Boolean(a || b);
}

const { Boolean } = q;
while (Boolean(b)) {
//     ^^^^^^^^^^ no-extra-boolean-cast
  use(b);
}

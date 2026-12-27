import { Boolean } from "x";
if (Boolean(a)) {
//  ^^^^^^^^^^ no-extra-boolean-cast
  use(a);
}

class Defaults {
    int a(int x, int y) {
        switch (x) {
            case 1:
                switch (y) {
                    case 1:
                        return 1;
                    default:
                        throw new IllegalStateException();
                }
            case 2:
                return 2;
        }
        return 0;
    }
    void b(int x) {
        switch (x) {
            case 1:

            // an empty case, then a blank line
            case 2:
                c();
                break;
            default:
                break;
        }
    }
    void c() {}
}

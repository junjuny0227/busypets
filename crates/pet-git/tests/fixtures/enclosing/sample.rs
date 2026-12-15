// expect: 4-4=add 8-8=mul 12-12=none 15-15=Foo::bar 21-21=outer 26-26=none

fn add(a: i32, b: i32) -> i32 {
    a + b
}

fn mul(a: i32, b: i32) -> i32 {
    a * b
}

struct Foo;

impl Foo {
    fn bar(&self, xs: &[i32]) -> i32 {
        xs.iter().map(|x| x + 1).sum()
    }
}

fn outer(xs: &[i32]) -> i32 {
    let f = |x: i32| {
        x * 2
    };
    f(xs[0])
}

const LIMIT: i32 = 10;
